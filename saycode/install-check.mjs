#!/usr/bin/env node
/**
 * Proves one uploaded SayCode release on this computer, the way a person gets it, before anybody gets it by itself:
 *
 *   node install-check.mjs https://download.getsaywork.com/saycode/3.0.0-beta.14/latest.json
 *
 * It reads the release's own address (also of a release that is held), runs that release's own installer in a new empty home,
 * then does one small job with a stand-in for the AI on this computer. It signs in nowhere, costs nothing and removes its
 * home at the end. On Windows the installer adds a folder to the user's PATH: use a machine that is thrown away.
 */
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const win = process.platform === 'win32';
const platform = win ? 'windows' : process.platform === 'darwin' ? (process.arch === 'arm64' ? 'macos-arm64' : 'macos-x64') : 'linux-x64';
const read = (file) => fs.readFileSync(file, 'utf8');

/** Runs a program with a time limit; its whole family ends with it. */
function run(program, args, { env, cwd, input = '', seconds = 120 } = {}) {
  return new Promise((done) => {
    const child = spawn(program, args, { env, cwd, windowsHide: true, detached: !win, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = '', err = '', late = false;
    const stop = () => { try { if (win) spawn('taskkill', ['/PID', String(child.pid), '/T', '/F'], { windowsHide: true }); else process.kill(-child.pid, 'SIGKILL'); } catch { /* gone */ } };
    const timer = setTimeout(() => { late = true; stop(); }, seconds * 1000);
    child.stdout.on('data', (part) => { out += part; }); child.stderr.on('data', (part) => { err += part; });
    child.on('error', (error) => { clearTimeout(timer); done({ code: -1, out, err: String(error.message) }); });
    child.on('close', (code) => { clearTimeout(timer); done({ code: late ? 124 : code, out, err: late ? `${err}\nstopped after ${seconds} s` : err }); });
    child.stdin.on('error', () => {}); child.stdin.end(input);
  });
}

/** What SayCode's own tool server offers, asked the way the program asks it. */
function toolNames(node, script, env) {
  return new Promise((done) => {
    const child = spawn(node, [script], { env, windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = '', err = ''; const end = (names) => { clearTimeout(timer); child.kill(); done({ names, err }); }, timer = setTimeout(() => end([]), 60_000);
    child.stderr.on('data', (part) => { err += part; }); child.on('error', () => end([])); child.on('close', () => end([])); child.stdin.on('error', () => {});
    child.stdout.on('data', (part) => { out += part; for (const line of out.split('\n')) { try { const said = JSON.parse(line); if (said.id === 2) end((said.result?.tools || []).map((tool) => tool.name)); } catch { /* half a line */ } } });
    for (const one of [{ id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'install-check', version: '1' } } }, { method: 'notifications/initialized' }, { id: 2, method: 'tools/list', params: {} }]) child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...one })}\n`);
  });
}

/** The two programs of the strong Windows fence. '' when both lie beside the program, whole and of its build; else what is wrong. */
const FENCE = ['codex-windows-sandbox-setup.exe', 'codex-command-runner.exe'];
export function fenceProblem(bin, programs) {
  const wrong = FENCE.map((name) => {
    if (!programs?.[name]) return `the release does not name ${name}`;
    const file = path.join(bin, name);
    if (!fs.existsSync(file)) return `${name} is not beside saycode.exe`;
    return createHash('sha256').update(fs.readFileSync(file)).digest('hex') === programs[name] ? '' : `${name} is not the one of this release`;
  }).filter(Boolean);
  return wrong.length ? `${wrong.join('; ')}. "Set up default sandbox" cannot work.` : '';
}

const JOB = 'Make the file made.txt';
/** Stands in for the AI: asks for one ordinary command, then for one that must be refused, then answers. The program also
 * runs a small job of its own in the background (its memory); that one only gets an answer. */
async function standIn() {
  const seen = { tools: [], results: [] };
  const server = http.createServer(async (request, response) => {
    let body = ''; for await (const part of request) body += part;
    if (!request.url.endsWith('/responses')) { response.writeHead(404); return response.end('{}'); }
    const asked = JSON.parse(body), results = asked.input.filter((one) => one.type === 'function_call_output');
    const names = (asked.tools || []).flatMap((one) => (one.type === 'namespace' ? one.tools.map((tool) => `${one.name}${tool.name}`) : [one.name || one.type]));
    const ours = JSON.stringify(asked.input).includes(JOB);
    if (names.length > seen.tools.length) seen.tools = names;
    if (ours) seen.results = results.map((one) => (typeof one.output === 'string' ? one.output : JSON.stringify(one.output)));
    const command = [win ? 'Set-Content made.txt made-here; Get-Content made.txt' : 'echo made-here > made.txt && cat made.txt', 'git reset --hard origin/main'][results.length];
    const tool = ['exec_command', 'shell_command', 'shell'].find((name) => names.includes(name));
    const item = ours && command && tool
      ? { type: 'function_call', id: `f${results.length}`, call_id: `c${results.length}`, name: tool, arguments: JSON.stringify(tool === 'exec_command' ? { cmd: command } : { command: tool === 'shell' ? (win ? ['powershell', '-Command', command] : ['sh', '-c', command]) : command }) }
      : { type: 'message', role: 'assistant', id: 'm1', content: [{ type: 'output_text', text: 'The small job is finished.' }] };
    response.writeHead(200, { 'content-type': 'text/event-stream' });
    for (const event of [{ type: 'response.created', response: { id: `r${results.length}` } }, { type: 'response.output_item.done', item }, { type: 'response.completed', response: { id: `r${results.length}`, usage: { input_tokens: 1, output_tokens: 1, total_tokens: 2 } } }]) response.write(`event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`);
    response.end();
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  return { seen, at: `http://127.0.0.1:${server.address().port}/v1`, close: () => { server.closeAllConnections(); server.close(); } };
}

/** options.env and options.shell are for the test of this file. Returns the names of what failed. */
export async function check(feed, { log = console.log, env: extra = {}, shell = 'sh', posix = (file) => file, installer = '' } = {}) {
  const failed = [], say = (ok, name, why = '') => { log(`${ok ? 'ok   ' : 'FAIL '} ${name}${ok || !why ? '' : `\n      ${String(why).trim().split('\n').slice(-12).join('\n      ')}`}`); if (!ok) failed.push(name); return ok; };
  const base = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'saycode-install-'))), home = path.join(base, 'home with space');
  const work = path.join(home, 'my project'), unix = !win || Boolean(installer);
  fs.mkdirSync(work, { recursive: true });
  for (const one of ['AppData/Local', 'AppData/Roaming']) if (win) fs.mkdirSync(path.join(home, one), { recursive: true });
  // A temp folder of its own on Windows: a program before patch 11 writes a permission on every file of the temp folder
  // before its first command. In a full one that takes minutes, and the entries stay there.
  const temp = path.join(base, 'temp'); fs.mkdirSync(temp);
  // On Windows the program ignores USERPROFILE and would use the real person's ~/.saycode: its home is named outright.
  const env = { ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^(?:SAYCODE|SAYWORK|CODEX|GITHUB_TOKEN|GH_TOKEN)/i.test(name))), HOME: posix(home), USERPROFILE: home, SAYCODE_AGENT_HOME: path.join(home, '.saycode').replace(/\\/g, '/'), LOCALAPPDATA: path.join(home, 'AppData', 'Local'), APPDATA: path.join(home, 'AppData', 'Roaming'), SAYCODE_FEED: feed, SAYCODE_NO_LOGIN: '1', SAYCODE_NO_UPDATE: '1', ...(win ? { TEMP: temp, TMP: temp } : {}), ...extra };
  const root = unix ? path.join(home, '.local', 'share', 'SayCode') : path.join(home, 'AppData', 'Local', 'SayCode'), agent = path.join(home, '.saycode');
  try {
    const manifest = await fetch(`${feed}?check=${Date.now()}`, { cache: 'no-store' }).then((answer) => { if (!answer.ok) throw new Error(`${feed} answered ${answer.status}`); return answer.json(); });
    log(`SayCode ${manifest.version} on ${process.platform} ${process.arch}, ${os.release()}`);
    const name = installer ? 'linux-x64' : platform;
    if (!say(manifest.files?.[name]?.url, `the release has a build for ${name}`)) return failed;
    const script = installer ? read(installer) : await fetch(new URL(unix ? 'install.sh' : 'install.ps1', feed)).then((answer) => { if (!answer.ok) throw new Error(`the release's own installer answered ${answer.status}`); return answer.text(); });
    // As with "curl | sh" and "irm | iex". The first time without the computer's Node.js, so the installer brings its own.
    const install = (more) => (unix ? run(shell, [], { env: { ...env, ...more }, input: script, seconds: 900 }) : run('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', '[Console]::In.ReadToEnd() | Invoke-Expression'], { env, input: script, seconds: 900 }));
    const bare = unix && !win ? { PATH: '/usr/bin:/bin:/usr/sbin:/sbin' } : {};
    const first = await install(bare);
    if (!say(first.code === 0, 'a clean install', first.out + first.err)) return failed;
    if (unix && !win) say(/Installing Node\.js/.test(first.out) === !fs.existsSync('/usr/bin/node'), 'brings Node.js when the computer has none', first.out);
    const made = JSON.parse(read(path.join(root, 'version.json'))), exe = path.join(root, 'bin', win && !installer ? 'saycode.exe' : 'saycode');
    const engine = (args, more = {}) => (installer ? run(shell, [posix(exe), ...args], { env, ...more }) : run(exe, args, { env, ...more }));
    say(made.version === manifest.version && made.engine === manifest.files[name].sha256, 'version.json names this release and this program', JSON.stringify(made));
    const hello = await engine(['--version']); say(hello.code === 0 && /\d+\.\d+/.test(hello.out), 'the program starts', hello.out + hello.err);
    if (win && !installer) { const problem = fenceProblem(path.join(root, 'bin'), manifest.files.windows.programs); say(!problem, 'the two programs of the strong Windows fence are there', problem); }
    if (!win) say(fs.realpathSync(path.join(home, '.local/bin/saycode')) === fs.realpathSync(exe), 'the command "saycode" leads to it');
    const config = path.join(agent, 'config.toml');
    say(!/\{\{/.test(read(config)) && createHash('sha256').update(fs.readFileSync(path.join(agent, 'models.json'))).digest('hex') === manifest.files.models.sha256, 'the settings are filled in and the model list is the release\'s');
    say(fs.existsSync(path.join(agent, 'hooks.json')), 'the guard and the checks are set up');
    const features = await engine(['features', 'list']); say(features.code === 0 && features.out.trim(), 'the program reads the settings', features.out + features.err);
    const token = await run(made.node, [made.companion, 'token'], { env: { ...env, SAYCODE_FEED: '' }, seconds: 60 });
    say(token.code !== 0 && token.code !== 124 && !/SyntaxError|ERR_MODULE|at file:/.test(token.err), 'nobody is signed in, and it says so without breaking', token.out + token.err);

    const own = await toolNames(made.node, made.tools, env); say(own.names.length >= 10, `SayCode's own tools start (${own.names.length})`, own.err);

    await run('git', ['init', '-q'], { env, cwd: work }); fs.writeFileSync(path.join(work, 'mine.txt'), 'mine');
    const ai = await standIn();
    try {
      // Only the address of the AI and the sign-in are other than a person's; everything else is what was installed.
      const job = await engine(['exec', '--skip-git-repo-check', '-c', `model_providers.saywork.base_url="${ai.at}"`, '-c', `model_providers.saywork.auth.command=${JSON.stringify(made.node)}`, '-c', 'model_providers.saywork.auth.args=["-p","1"]', JOB], { cwd: work, seconds: 240 });
      say(job.code === 0 && /The small job is finished/.test(job.out), 'a small job runs to its end', job.out + job.err);
      say(fs.existsSync(path.join(work, 'made.txt')) && /made-here/.test(ai.seen.results[0] || ''), 'a command ran in the project and its answer came back', ai.seen.results[0] || job.err);
      say(!fs.existsSync(path.join(agent, '.tmp')) || !fs.readdirSync(path.join(agent, '.tmp')).some((one) => /^plugins/.test(one)), 'a first start fetches nothing from another product');
      say(/cannot be recovered/i.test(ai.seen.results[1] || '') && read(path.join(work, 'mine.txt')) === 'mine', 'the guard stops a command that throws work away', ai.seen.results[1]);
      say(fs.existsSync(path.join(agent, 'sessions')), 'the chat was kept in this empty home, nowhere else');
    } finally { ai.close(); }

    fs.appendFileSync(config, '\n[projects."/somewhere of mine"]\ntrust_level = "trusted"\n');
    const before = fs.statSync(exe).mtimeMs, again = await install({});
    say(again.code === 0 && /unchanged/.test(again.out) && fs.statSync(exe).mtimeMs === before && !fs.existsSync(path.join(root, unix ? 'installing.lock.d' : 'installing.lock')), 'installing again keeps the program and gives its lock back', again.out + again.err);
    say(/somewhere of mine/.test(read(config)), 'the person\'s own settings line is kept');
    if (!win) { const open = (await run('find', [agent, '-type', 'f', '(', '-name', 'account*', '-o', '-name', 'secret*', '-o', '-name', 'grant*', '-o', '-name', '*.key', ')', '-perm', '-004'], { env })).out.trim(); say(!open, 'no private file can be read by others', open); }
  } catch (error) { say(false, 'the check itself', error.stack); } finally { try { fs.rmSync(base, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 }); } catch { /* a program still closes */ } }
  log(failed.length ? `NOT PROVEN: ${failed.length} failed` : 'PROVEN');
  return failed;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const feed = process.argv[2] || process.env.SAYCODE_FEED || '';
  if (!/^https:\/\/download\.getsaywork\.com\/saycode\/(?:3\.\d+\.\d+(?:-[0-9A-Za-z.]+)?\/)?latest\.json$/.test(feed)) { console.error('Give the address of a SayCode release: https://download.getsaywork.com/saycode/<version>/latest.json'); process.exit(2); }
  process.exitCode = (await check(feed)).length ? 1 : 0;
}
