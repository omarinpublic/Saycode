#!/bin/sh
# Starts SayCode installed by Homebrew. The first start writes the settings; Homebrew does the updates.
set -eu
KEG="@KEG@"
HOME_DIR="${SAYCODE_AGENT_HOME:-${HOME}/.saycode}"
CLI=$(find "${KEG}/companion" -path '*/@saywork/saycode/bin/saycode.mjs' | head -1)
TOOLS="${CLI%/bin/saycode.mjs}/mcp/saycode-tools.mjs"
NODE="@NODE@"
export SAYCODE_NO_UPDATE=1
safe() { printf '%s' "$1" | sed -e 's/[\\&|]/\\&/g'; }
mkdir -p "$HOME_DIR"
for name in config.toml pro.config.toml; do
  [ -f "${HOME_DIR}/${name}" ] && continue
  sed -e "s|{{SAYCODE_NODE}}|$(safe "$NODE")|g" -e "s|{{SAYCODE_CLI}}|$(safe "$CLI")|g" -e "s|{{SAYCODE_TOOLS}}|$(safe "$TOOLS")|g" -e "s|{{SAYCODE_HOME}}|$(safe "$HOME_DIR")|g" "${KEG}/release/${name}" > "${HOME_DIR}/${name}"
done
if ! cmp -s "${KEG}/release/models.json" "${HOME_DIR}/models.json"; then
  cp "${KEG}/release/models.json" "${HOME_DIR}/models.json"
  SAYCODE_AGENT_HOME="$HOME_DIR" "$NODE" "$CLI" engine-setup >/dev/null 2>&1 </dev/null || true
fi
exec "${KEG}/saycode" "$@"
