// Where the shared Nx cache server runs from. It serves every worktree of the clone, so it runs from the main worktree: a lane it
// ran from would take the server down when the lane is removed (or ran stale code after the lane moved on).
import { basename, dirname } from 'node:path';
import { realpathSync } from 'node:fs';

const SERVER_TAIL = '/tools/nx/cache-server/server.mjs';

// The main worktree of the clone: the parent of its `.git` (the common git dir of every worktree). Null for a bare clone.
export const mainWorktree = (commonDir) => (basename(commonDir) === '.git' ? dirname(commonDir) : null);

// The server script in a `ps` command line, or null when the process is not our server.
export const serverScript = (command) => command.match(/(\S+\/cache-server\/server\.mjs)(?:\s|$)/)?.[1] ?? null;

const real = (path) => {
  try {
    return realpathSync(path);
  } catch {
    return path;
  }
};

// The checkout a running server's script lives in, and whether it is the main worktree. `resolve` is injectable for tests.
export const placement = (script, main, resolve = real) => {
  const checkout = script.endsWith(SERVER_TAIL) ? script.slice(0, -SERVER_TAIL.length) : dirname(script);
  return { script, checkout, main, ok: resolve(checkout) === resolve(main) };
};

// The lines `status` prints about the running server's origin.
export const placementLines = (p) =>
  p.ok
    ? [`server script: ${p.script}`]
    : [
        `server script: ${p.script}`,
        `WARNING: the server runs from ${p.checkout}, not the main worktree ${p.main}: removing that checkout stops it.`,
        'One-time fix when no gate or test run is using it: node tools/nx/remote-cache.mjs stop && node tools/nx/remote-cache.mjs start',
      ];

// The pid of the running cache server, or null. The pid file is only a hint (a restart outside `start`, or a reused pid, leaves it
// stale): it counts when its pid is alive and its command line is our server; otherwise the server is the process listening on the
// port. `commandOf(pid)` is a `ps` command line ('' for no such process); `listeners(port)` the pids listening there (both injectable).
export const findServer = ({ pidText, port, commandOf, listeners }) => {
  const hint = (pidText ?? '').trim();
  if (/^\d+$/.test(hint) && serverScript(commandOf(hint))) return { pid: hint, source: 'pid file' };
  for (const pid of listeners(port)) if (serverScript(commandOf(pid))) return { pid, source: `port ${port}` };
  return null;
};
