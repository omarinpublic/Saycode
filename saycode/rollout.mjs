#!/usr/bin/env node
/**
 * How far a SayCode release may go, and the stop switch. It only writes a file. To put it live in one step, use
 * publish-saycode3.mjs --version V --switch --percent N (or --stop) --yes, which uses the two functions below.
 *
 *   node rollout.mjs                    show where the live release stands
 *   node rollout.mjs 10                 10% of installs may take it
 *   node rollout.mjs all                everyone
 *   node rollout.mjs stop               no install takes it from now on (those that have it keep it)
 *   Options: --in <latest.json>         start from a file, not from the live one
 *            --out <file>               default ./latest.json
 *
 * The companion (saycode-cli/lib/autoupdate.mjs) reads "rollout" in latest.json once an hour and again just before it
 * installs. A release published without it goes to everyone. Companions from before 2.17 do not know it.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const FEED = 'https://download.getsaywork.com/saycode/latest.json';

export function withRollout(manifest, word) {
  if (!manifest?.version || !manifest?.files) throw new Error('That is not a SayCode release file.');
  const now = manifest.rollout || {};
  if (word === 'stop') return { ...manifest, rollout: { percent: Number(now.percent ?? 100), stopped: true } };
  const percent = word === 'all' ? 100 : Number(word);
  if (!Number.isInteger(percent) || percent < 0 || percent > 100) throw new Error('Say a whole number from 0 to 100, all, or stop.');
  return { ...manifest, rollout: { percent, stopped: false } };
}
export const says = ({ version, rollout }) => `SayCode ${version}: ${!rollout ? 'everyone (no rollout set)' : rollout.stopped ? `stopped (it had reached ${rollout.percent}%)` : `${rollout.percent}% of installs`}`;

async function main(args) {
  const option = (name) => { const at = args.indexOf(name); return at >= 0 ? args.splice(at, 2)[1] : null; };
  const from = option('--in'), out = option('--out') || 'latest.json';
  const manifest = from ? JSON.parse(fs.readFileSync(from, 'utf8')) : await fetch(`${FEED}?t=${Date.now()}`, { cache: 'no-store' }).then((r) => { if (!r.ok) throw new Error(`The feed answered ${r.status}.`); return r.json(); });
  console.log(`Now:  ${says(manifest)}`);
  if (!args[0]) return;
  const next = withRollout(manifest, args[0]);
  fs.writeFileSync(out, `${JSON.stringify(next, null, 2)}\n`);
  console.log(`Next: ${says(next)}\nWritten to ${path.resolve(out)}. Nothing is live yet. To put it live, upload it as saycode/latest.json with "cache-control: no-cache", the way publish-saycode3.mjs does.`);
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main(process.argv.slice(2)).catch((error) => { console.error(error.message); process.exitCode = 1; });
