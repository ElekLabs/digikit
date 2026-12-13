// Launcher of the shared Nx remote cache: one server for every worktree of the clone.
// The gate and plain launcher runs read and write (rw); ro is for read-only callers. The Nx variables are set only when the server
// answers, because with the server down Nx fails a green run.
// Usage: node tools/nx/remote-cache.mjs exec --access ro|rw [--no-start] -- CMD [ARGS...]
//        --patient: with --no-start, wait up to 5 s for the health answer (the explain on a loaded host).
//        --no-start: use the server only if it already answers; start nothing, say nothing when it is down.
//        node tools/nx/remote-cache.mjs start | status | stop
// The server starts from the main worktree (tools/nx/remote-cache-home.mjs); `status` names the script it runs from and flags a lane.
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import {
  closeSync,
  existsSync,
  linkSync,
  mkdirSync,
  openSync,
  readFileSync,
  statSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { findServer, mainWorktree, placement, placementLines, serverScript } from './remote-cache-home.mjs';
import { walkFiles } from './tree.mjs';

const checkout = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const NX_VARS = ['NX_SELF_HOSTED_REMOTE_CACHE_SERVER', 'NX_SELF_HOSTED_REMOTE_CACHE_ACCESS_TOKEN'];

const cleanEnv = () => {
  const env = { ...process.env };
  for (const k of NX_VARS) delete env[k];
  return env;
};

const git = spawnSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {
  cwd: checkout,
  encoding: 'utf8',
});
if (git.status !== 0) {
  console.error('remote-cache: not a git checkout');
  process.exit(1);
}
// The server always starts from the main worktree and its node_modules, never from the lane that happened to launch it first.
const main = mainWorktree(git.stdout.trim());
const root = main && existsSync(join(main, 'tools/nx/cache-server/server.mjs')) ? main : checkout;
const serverDir = join(root, 'tools/nx/cache-server');
const serverJs = join(serverDir, 'server.mjs');
const state = join(git.stdout.trim(), 'nx-remote-cache');
mkdirSync(state, { recursive: true });
const configPath = join(state, 'config.json');
const pidPath = join(state, 'server.pid');
const logPath = join(state, 'server.log');

const readConfig = () => {
  if (existsSync(configPath)) return JSON.parse(readFileSync(configPath, 'utf8'));
  const config = {
    port: 47311,
    store: join(state, 'store'),
    ttlDays: 14,
    token: randomBytes(32).toString('hex'),
    readOnlyToken: randomBytes(32).toString('hex'),
  };
  const tmp = `${configPath}.${process.pid}.tmp`;
  writeFileSync(tmp, JSON.stringify(config, null, 2), { mode: 0o600 });
  try {
    linkSync(tmp, configPath);
  } catch (e) {
    if (e.code !== 'EEXIST') throw e;
  }
  unlinkSync(tmp);
  return JSON.parse(readFileSync(configPath, 'utf8'));
};

// A refused connection fails at once, so the limit only matters for a server that is up. The default is short (every gate and launcher
// waits on it, and a hung server must not read as up for long); the explain passes a longer one on a loaded host.
const healthy = async (port, ms = 500) => {
  try {
    const res = await fetch(`http://127.0.0.1:${port}/health`, { signal: AbortSignal.timeout(ms) });
    return res.status === 200;
  } catch {
    return false;
  }
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const ensure = async () => {
  const config = readConfig();
  if (await healthy(config.port)) return config;
  if (!existsSync(join(serverDir, 'node_modules'))) {
    const npm = spawnSync(
      'npm',
      ['ci', '--ignore-scripts', '--no-audit', '--no-fund', '--prefix', 'tools/nx/cache-server'],
      { cwd: root, stdio: 'ignore' },
    );
    if (npm.status !== 0) return null;
  }
  const log = openSync(logPath, 'a');
  const child = spawn(process.execPath, [serverJs, '--config', configPath], {
    cwd: root,
    detached: true,
    stdio: ['ignore', log, log],
    env: cleanEnv(),
  });
  child.unref();
  closeSync(log);
  writeFileSync(pidPath, String(child.pid));
  for (let i = 0; i < 75; i++) {
    if (await healthy(config.port)) return config;
    await sleep(200);
  }
  return null;
};

const commandOf = (pid) => spawnSync('ps', ['-p', String(pid), '-o', 'command='], { encoding: 'utf8' }).stdout ?? '';
const listeners = (port) =>
  (spawnSync('lsof', ['-t', `-iTCP:${port}`, '-sTCP:LISTEN'], { encoding: 'utf8' }).stdout ?? '')
    .split('\n')
    .filter(Boolean);
const runningServer = (port) =>
  findServer({ pidText: existsSync(pidPath) ? readFileSync(pidPath, 'utf8') : null, port, commandOf, listeners });

const dirStats = (dir) => {
  const files = existsSync(dir) ? walkFiles(dir, { strict: true }) : [];
  return { count: files.length, bytes: files.reduce((sum, file) => sum + statSync(file).size, 0) };
};

const [cmd, ...rest] = process.argv.slice(2);

if (cmd === 'exec') {
  const sep = rest.indexOf('--');
  const opts = sep >= 0 ? rest.slice(0, sep) : rest;
  const argv = sep >= 0 ? rest.slice(sep + 1) : [];
  const access = opts[opts.indexOf('--access') + 1];
  if (!['ro', 'rw'].includes(access) || !argv.length) {
    console.error('usage: remote-cache.mjs exec --access ro|rw -- CMD [ARGS...]');
    process.exit(2);
  }
  const env = cleanEnv();
  const noStart = opts.includes('--no-start');
  let config = null;
  if (noStart) {
    const known = readConfig();
    config = (await healthy(known.port, noStart && opts.includes('--patient') ? 5000 : 500)) ? known : null;
  } else config = await ensure();
  if (config) {
    env.NX_SELF_HOSTED_REMOTE_CACHE_SERVER = `http://127.0.0.1:${config.port}`;
    env.NX_SELF_HOSTED_REMOTE_CACHE_ACCESS_TOKEN = access === 'rw' ? config.token : config.readOnlyToken;
  } else if (!noStart) {
    console.error(`nx remote cache unavailable (log: ${logPath}); running without it`);
  }
  const child = spawn(argv[0], argv.slice(1), { stdio: 'inherit', env, shell: false });
  child.on('error', (e) => {
    console.error(`remote-cache: ${e.message}`);
    process.exit(127);
  });
  child.on('exit', (code, signal) => process.exit(signal ? 1 : (code ?? 1)));
} else if (cmd === 'start') {
  const config = await ensure();
  if (!config) {
    console.error(`nx remote cache did not start (log: ${logPath})`);
    process.exit(1);
  }
  console.log(`http://127.0.0.1:${config.port}`);
} else if (cmd === 'status') {
  const config = readConfig();
  const up = await healthy(config.port);
  const { count, bytes } = dirStats(config.store);
  console.log(`healthy: ${up ? 'yes' : 'no'}`);
  console.log(`url: http://127.0.0.1:${config.port}`);
  console.log(`store: ${config.store}`);
  console.log(`entries: ${count}, bytes: ${bytes}`);
  const server = up ? runningServer(config.port) : null;
  if (server) {
    const script = serverScript(commandOf(server.pid));
    for (const line of placementLines(placement(script, root))) console.log(line);
    if (server.source !== 'pid file')
      console.log(`pid: ${server.pid} (found by ${server.source}; the pid file is stale)`);
  } else if (up) console.log('server script: unknown (no process of ours listens on the port)');
} else if (cmd === 'stop') {
  const server = runningServer(readConfig().port);
  if (!server) console.log('no server of ours runs (no live pid file entry, and nothing of ours listens on the port)');
  else {
    process.kill(Number(server.pid), 'SIGTERM');
    console.log(`stopped server ${server.pid} (found by ${server.source})`);
  }
  if (existsSync(pidPath)) unlinkSync(pidPath);
} else {
  console.error('usage: remote-cache.mjs exec|start|status|stop');
  process.exit(2);
}
