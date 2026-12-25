#!/usr/bin/env node
/**
 * Fills the winget and Homebrew files for one release from its own manifest. Writes files only; sends nothing.
 *
 *   node packaging/fill.mjs --manifest latest.json --out <folder> [--setup saycode-setup-<version>.exe]
 *
 * winget needs the signed setup program (packaging/windows/saycode-setup.nsi); Homebrew needs the Mac and Linux builds
 * in the manifest. What is missing is said, and that part is left out.
 */
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const read = (name) => fs.readFileSync(path.join(here, name), 'utf8');
const put = (text, values) => {
  const done = Object.entries(values).reduce((sum, [key, value]) => sum.split(`@${key}@`).join(value), text);
  const left = /@[A-Z0-9_]+@/.exec(done); if (left) throw new Error(`${left[0]} was not filled.`);
  return done;
};

export function fill(manifest, { setupSha = '' } = {}) {
  const files = {}, missing = [], { version } = manifest;
  if (setupSha) for (const name of ['Saywork.SayCode.yaml', 'Saywork.SayCode.installer.yaml', 'Saywork.SayCode.locale.en-US.yaml']) files[`winget/${name}`] = put(read(`winget/${name}`), { VERSION: version, SETUP_SHA: setupSha.toUpperCase() });
  else missing.push('winget: the setup program (--setup)');
  const needs = { MACOS_ARM64: 'macos-arm64', MACOS_X64: 'macos-x64', LINUX_X64: 'linux-x64', COMPANION: 'companion', CONFIG: 'config', PRO: 'pro', MODELS: 'models' };
  const lacks = Object.values(needs).filter((key) => !manifest.files?.[key]?.url || !manifest.files[key].sha256);
  if (lacks.length) missing.push(`Homebrew: ${lacks.join(', ')} in the manifest`);
  else {
    const wrapper = read('homebrew/wrapper.sh').trimEnd().replace(/\\/g, '\\\\').split('@KEG@').join('#{libexec}').split('@NODE@').join('#{Formula["node"].opt_bin}/node').split('\n').map((row) => (row ? `      ${row}` : '')).join('\n');
    files['homebrew/saycode.rb'] = put(read('homebrew/saycode.rb').split('@WRAPPER@').join(wrapper), Object.fromEntries([['VERSION', version], ...Object.entries(needs).flatMap(([name, key]) => [[`${name}_URL`, manifest.files[key].url], [`${name}_SHA`, manifest.files[key].sha256]])]));
  }
  return { files, missing };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const option = (name) => { const at = process.argv.indexOf(name); return at >= 0 ? process.argv[at + 1] : ''; };
  const setup = option('--setup'), out = option('--out');
  if (!option('--manifest') || !out) { console.error('Give --manifest latest.json and --out <folder>.'); process.exit(1); }
  const { files, missing } = fill(JSON.parse(fs.readFileSync(option('--manifest'), 'utf8')), { setupSha: setup ? createHash('sha256').update(fs.readFileSync(setup)).digest('hex') : '' });
  for (const [name, text] of Object.entries(files)) { const file = path.join(out, name); fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text); console.log(file); }
  for (const one of missing) console.log(`Not made. Missing for ${one}`);
}
