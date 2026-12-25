#!/bin/sh
# SayCode installer for macOS and Linux.
#
#   curl -fsSL https://download.getsaywork.com/saycode/install.sh | sh
#
# Installs into ~/.local/share/SayCode (bin/saycode and the companion: Saywork
# sign-in and SayCode's own tools), links ~/.local/bin/saycode, and writes
# ~/.saycode/config.toml if it does not exist. Every file comes from the release
# manifest and is checked against its SHA-256. Needs Node.js 22+ (put in for you when missing), curl and tar.
#
# Everything is inside main, which is called on the last line: a download that was cut off runs nothing.
set -eu

main() {

FEED="${SAYCODE_FEED:-https://download.getsaywork.com/saycode/latest.json}"
ROOT="${HOME}/.local/share/SayCode"
BIN="${ROOT}/bin"
COMPANION="${ROOT}/companion"
SAYHOME="${SAYCODE_AGENT_HOME:-${HOME}/.saycode}"
say() { printf '  %s\n' "$1"; }
fail() { printf '  %s\n' "$1" >&2; exit 1; }

for need in curl tar; do command -v "$need" >/dev/null 2>&1 || fail "SayCode needs $need. Install it and run this again."; done
sha() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi; }

# Said before anything is downloaded, Node.js included.
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) PLATFORM=macos-arm64 ;;
  Darwin-x86_64) PLATFORM=macos-x64; [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ] && PLATFORM=macos-arm64 ;; # a terminal under Rosetta on Apple silicon
  Linux-x86_64) PLATFORM=linux-x64 ;;
  *) fail "SayCode does not have a build for $(uname -s) $(uname -m) yet." ;;
esac
# The Linux build uses glibc; Alpine and others have musl and could not start it.
if [ "$PLATFORM" = linux-x64 ] && ldd --version 2>&1 | grep -qi musl; then fail "SayCode does not have a build for Alpine or other musl systems yet."; fi

node_major() { command -v node >/dev/null 2>&1 && node -p 'process.versions.node.split(".")[0]' || echo 0; }
# Node.js that an earlier install put here is used again.
if [ "$(node_major)" -lt 22 ] && [ -x "${ROOT}/node/bin/node" ]; then PATH="${ROOT}/node/bin:${PATH}"; export PATH; fi
if [ "$(node_major)" -lt 22 ] || ! command -v npm >/dev/null 2>&1; then
  # Installed for this user only (no sudo), from nodejs.org, into ~/.local/share/SayCode/node.
  say "Installing Node.js (SayCode needs it)..."
  case "$PLATFORM" in macos-arm64) NODE_PKG=darwin-arm64 ;; macos-x64) NODE_PKG=darwin-x64 ;; *) NODE_PKG=linux-x64 ;; esac
  NODE_SITE="${SAYCODE_NODE_SITE:-https://nodejs.org/dist}"
  NODE_VERSION=$(curl -fsSL "${NODE_SITE}/index.json" | grep -o '"version":"v22[^"]*"' | head -1 | cut -d'"' -f4)
  [ -n "$NODE_VERSION" ] || fail "Could not find Node.js 22 on nodejs.org. Install it yourself and run this again."
  mkdir -p "${ROOT}/node"
  NODE_FILE="node-${NODE_VERSION}-${NODE_PKG}.tar.gz"
  curl -fsSL "${NODE_SITE}/${NODE_VERSION}/${NODE_FILE}" -o "${ROOT}/node.tar.gz"
  NODE_SHA=$(curl -fsSL "${NODE_SITE}/${NODE_VERSION}/SHASUMS256.txt" | grep " ${NODE_FILE}\$" | cut -d' ' -f1)
  [ -n "$NODE_SHA" ] && [ "$(sha "${ROOT}/node.tar.gz")" = "$NODE_SHA" ] || { rm -f "${ROOT}/node.tar.gz"; fail "The download of Node.js did not match its checksum. Nothing was changed."; }
  tar -xzf "${ROOT}/node.tar.gz" -C "${ROOT}/node" --strip-components=1
  rm -f "${ROOT}/node.tar.gz"
  PATH="${ROOT}/node/bin:${PATH}"; export PATH
  [ "$(node_major)" -ge 22 ] || fail "Node.js could not be installed automatically. Install it from https://nodejs.org and run this again."
fi
NODE=$(command -v node)

say "Checking the latest SayCode..."
MANIFEST=$(curl -fsSL "$FEED")
# Field reader: node is already required, and it parses JSON properly.
field() { printf '%s' "$MANIFEST" | "$NODE" -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>{const v=process.argv[1].split(".").reduce((o,k)=>o&&o[k],JSON.parse(s));process.stdout.write(v==null?"":String(v))})' "$1"; }
VERSION=$(field version)
[ -n "$(field "files.${PLATFORM}.url")" ] || fail "SayCode ${VERSION} has no ${PLATFORM} build yet."
mkdir -p "$BIN" "$SAYHOME" "${HOME}/.local/bin"

# One install at a time: the editor and a terminal's own updater can each start one. mkdir is the lock, because only one
# of two can make a folder. While the install that made it still runs it counts, however slow the line is; one that was
# cut off gives it up at once. Without a number in it, it is from an older installer and counts for 15 minutes.
LOCK="${ROOT}/installing.lock.d"
if ! mkdir "$LOCK" 2>/dev/null; then
  HOLDER=$(cat "${LOCK}/pid" 2>/dev/null || true)
  # A number can belong to another program after a restart, so half a day is the most it counts for.
  if [ -n "$HOLDER" ]; then
    if kill -0 "$HOLDER" 2>/dev/null && [ -z "$(find "$LOCK" -prune -mmin +720 2>/dev/null)" ]; then BUSY=1; else BUSY=; fi
  elif [ -n "$(find "$LOCK" -prune -mmin +15 2>/dev/null)" ]; then BUSY=; else BUSY=1; fi
  # Taken over by renaming it: of two that try, one gets it.
  [ -z "$BUSY" ] && mv "$LOCK" "${LOCK}.$$" 2>/dev/null && rm -rf "${LOCK}.$$" && mkdir "$LOCK" 2>/dev/null || fail "SayCode is already being updated. It will be ready in a few minutes."
fi
trap 'rm -rf "$LOCK" "${ROOT}/unpacked" "${ROOT}/saycode.tar.gz" "${ROOT}/companion.tgz" "${ROOT}/models.json.new" "${COMPANION}.new"; rm -f "${ROOT}"/*.download' EXIT
printf '%s\n' "$$" > "${LOCK}/pid"
trap 'exit 130' INT
trap 'exit 143' TERM
get() { # get <files.key> <target>
  url=$(field "files.$1.url"); want=$(field "files.$1.sha256")
  curl -fsSL "$url" -o "$2.download"
  [ "$(sha "$2.download")" = "$want" ] || { rm -f "$2.download"; fail "The download of $url did not match its checksum. Nothing was changed."; }
  mv -f "$2.download" "$2"
}
# "|", "&" and "\" mean something to sed: a folder may have them in its name.
safe() { printf '%s' "$1" | sed -e 's/[\\&|]/\\&/g'; }

say "Installing SayCode ${VERSION}..."
# Everything is fetched and checked first, and only then changed over, all of it together: when one part cannot come, the
# person keeps the SayCode that worked.
# A release that changes only the companion has the same engine file: it is not downloaded again, unless the one here
# does not start (damaged by a power cut).
ENGINE_SHA=$(field "files.${PLATFORM}.sha256")
HAVE_SHA=$("$NODE" -e 'try{process.stdout.write(String(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).engine||""))}catch{}' "${ROOT}/version.json")
if [ -n "$ENGINE_SHA" ] && [ "$ENGINE_SHA" = "$HAVE_SHA" ] && [ -x "${BIN}/saycode" ] && "${BIN}/saycode" --version >/dev/null 2>&1 </dev/null; then
  NEW_ENGINE=
  say "The agent itself is unchanged; updating the rest."
else
  NEW_ENGINE=1
  get "$PLATFORM" "${ROOT}/saycode.tar.gz"
  rm -rf "${ROOT}/unpacked" && mkdir -p "${ROOT}/unpacked"
  tar -xzf "${ROOT}/saycode.tar.gz" -C "${ROOT}/unpacked"
  [ -f "${ROOT}/unpacked/saycode" ] || fail "The download holds no saycode program. Nothing was changed."
  chmod +x "${ROOT}/unpacked/saycode"
  # macOS: a downloaded binary carries the quarantine flag; this one was checked above.
  if [ "$(uname -s)" = Darwin ]; then xattr -d com.apple.quarantine "${ROOT}/unpacked/saycode" 2>/dev/null || true; fi
  # Started once before it replaces anything: a system too old for it keeps the SayCode it has.
  "${ROOT}/unpacked/saycode" --version >/dev/null 2>&1 </dev/null || { fail "This SayCode does not start on this system (it needs macOS 12 or newer, or a Linux with glibc 2.35 or newer, such as Ubuntu 22.04). Nothing was changed."; }
fi

get companion "${ROOT}/companion.tgz"
get models "${ROOT}/models.json.new"
# Made whole in a folder of its own and then changed over by name. A SayCode that is working never meets half a file: an
# empty guard says nothing, and saying nothing means yes.
if [ ! -d "$COMPANION" ] && [ -d "${COMPANION}.old" ]; then mv "${COMPANION}.old" "$COMPANION"; fi # an install that was cut off in between
rm -rf "${COMPANION}.new" "${COMPANION}.old" && mkdir -p "${COMPANION}.new"
npm install --prefix "${COMPANION}.new" --omit=dev --no-audit --no-fund "${ROOT}/companion.tgz" >/dev/null </dev/null || fail "Installing the SayCode companion with npm failed. Nothing was changed. Run this again."
rm -f "${ROOT}/companion.tgz"
CLI="${COMPANION}/node_modules/@saywork/saycode/bin/saycode.mjs"
TOOLS="${COMPANION}/node_modules/@saywork/saycode/mcp/saycode-tools.mjs"
for part in bin/saycode.mjs mcp/saycode-tools.mjs lib/guard.mjs lib/guardcore.mjs lib/verify.mjs; do
  [ -s "${COMPANION}.new/node_modules/@saywork/saycode/${part}" ] || fail "The SayCode companion is missing files. Nothing was changed."
done
# On the disk for real before the names change, or a power cut can leave empty files under the new names.
sync || true
if [ -d "$COMPANION" ]; then mv "$COMPANION" "${COMPANION}.old"; fi
mv "${COMPANION}.new" "$COMPANION" || { [ ! -d "${COMPANION}.old" ] || mv "${COMPANION}.old" "$COMPANION"; fail "SayCode could not be updated. You still have the one from before."; }
# Moved into place whole: a running SayCode keeps the old file, and writing into a running program is refused on Linux.
if [ -n "$NEW_ENGINE" ]; then mv -f "${ROOT}/unpacked/saycode" "${BIN}/saycode" || { rm -rf "$COMPANION"; [ ! -d "${COMPANION}.old" ] || mv "${COMPANION}.old" "$COMPANION"; fail "SayCode could not be updated. You still have the one from before."; }; fi
mv -f "${ROOT}/models.json.new" "${SAYHOME}/models.json"
rm -rf "${COMPANION}.old" "${ROOT}/unpacked" "${ROOT}/saycode.tar.gz" || true

write_config() { # write_config <files.key> <name>
  [ -f "${SAYHOME}/$2" ] && { say "Kept your $2."; return; }
  get "$1" "${ROOT}/$2.template"
  sed -e "s|{{SAYCODE_NODE}}|$(safe "$NODE")|g" -e "s|{{SAYCODE_CLI}}|$(safe "$CLI")|g" -e "s|{{SAYCODE_TOOLS}}|$(safe "$TOOLS")|g" -e "s|{{SAYCODE_HOME}}|$(safe "$SAYHOME")|g" "${ROOT}/$2.template" > "${SAYHOME}/$2.new"
  mv -f "${SAYHOME}/$2.new" "${SAYHOME}/$2"
  rm -f "${ROOT}/$2.template"
}
write_config config config.toml
write_config pro pro.config.toml
# SayCode's own engine files: done-gate, guard and helper roles (a person's own hooks are kept).
SAYCODE_AGENT_HOME="$SAYHOME" "$NODE" "$CLI" engine-setup >/dev/null 2>&1 </dev/null || true
# Outside Windows the sandbox is the system's own; the [windows] table is ignored there.

ln -sf "${BIN}/saycode" "${HOME}/.local/bin/saycode"
"$NODE" -e 'const [file, version, engine, node, companion, tools] = process.argv.slice(1); const fs = require("fs"); fs.writeFileSync(file + ".new", JSON.stringify({ version, installed: new Date().toISOString(), engine, node, companion, tools }), { flush: true }); fs.renameSync(file + ".new", file);' "${ROOT}/version.json" "$VERSION" "$ENGINE_SHA" "$NODE" "$CLI" "$TOOLS"
rm -rf "$LOCK"

if [ -z "${SAYCODE_NO_LOGIN:-}" ] && ! "$NODE" "$CLI" token >/dev/null 2>&1 </dev/null; then
  say "Sign in to Saywork to finish:"
  # Not signed in yet is not a failed install: SayCode asks again when it starts.
  "$NODE" "$CLI" login </dev/null || say "You can sign in later: run saycode login."
fi

say ""
case ":${PATH}:" in
  *":${HOME}/.local/bin:"*) say "SayCode ${VERSION} is installed. Open your project and run: saycode" ;;
  *) case "${SHELL:-}" in */zsh) RC='~/.zshrc' ;; */fish) RC='' ;; *) RC='~/.bashrc' ;; esac
     say "SayCode ${VERSION} is installed. One step is left, so that your terminal finds it. Run:"
     if [ -n "$RC" ]; then say "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ${RC} && . ${RC}"; else say '  fish_add_path ~/.local/bin'; fi
     say "Then open your project and run: saycode" ;;
esac
}

main "$@"
