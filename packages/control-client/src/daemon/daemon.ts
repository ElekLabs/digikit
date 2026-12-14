import { spawn, type ChildProcess } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { connect, type Client, type ConnectOptions } from '../client.ts';
import { supervisor } from '../supervisor.ts';

export interface SpawnOptions {
  /** Path to digi-emud; default: env DIGI_EMUD. */
  binary?: string;
  /** Extra daemon arguments (after `--run-dir`). */
  args?: string[];
  /** Run directory (socket, current.json, daemon.stderr); created, stale sockets removed. */
  runDir: string;
  env?: Record<string, string>;
  cwd?: string;
  connect?: ConnectOptions;
  /**
   * Whether the daemon ends with this process (default true): it gets a stdin pipe and `--exit-with-stdin`, and quits when the
   * pipe closes, which includes this process being killed. False for a daemon that outlives its starter (`dk:dev`, which gives
   * it `--idle-exit` instead): stdin is ignored.
   */
  exitWithParent?: boolean;
  /** Abort startup, closing the connection and awaiting this child's exit. */
  signal?: AbortSignal;
}

export interface Daemon {
  client: Client;
  process: ChildProcess;
  runDir: string;
  /** Send quit, wait for its exit (the supervisor's grace after the answer), then kill only this child. */
  close(): Promise<void>;
}

export const BUILD_HINT = '`mise run emu:serve -- --build-only` builds it';

export function resolveBinary(binary?: string): string {
  const exe = binary ?? process.env.DIGI_EMUD ?? '';
  if (!exe) throw new Error(`set DIGI_EMUD to the digi-emud binary (${BUILD_HINT})`);
  if (!fs.existsSync(exe)) throw new Error(`DIGI_EMUD ${exe} does not exist (${BUILD_HINT})`);
  return exe;
}

/** The control socket that RUNDIR's `current.json` names, or null while there is none. */
export function readSocket(runDir: string): string | null {
  try {
    const info = JSON.parse(fs.readFileSync(path.join(runDir, 'current.json'), 'utf8'));
    const sock = String(info.socket);
    return fs.existsSync(sock) ? sock : null;
  } catch {
    return null;
  }
}

/** Start digi-emud in RUNDIR, wait for its socket, connect. */
export async function spawnDaemon(opts: SpawnOptions): Promise<Daemon> {
  const exe = resolveBinary(opts.binary);
  const runDir = path.resolve(opts.runDir);
  fs.mkdirSync(runDir, { recursive: true });
  for (const f of fs.readdirSync(runDir)) {
    if (f.endsWith('.sock') || f === 'current.json') fs.rmSync(path.join(runDir, f), { force: true });
  }
  const errPath = path.join(runDir, 'daemon.stderr');
  const errFd = fs.openSync(errPath, 'w');
  const exitWithParent = opts.exitWithParent ?? true;
  const child = spawn(
    exe,
    ['--run-dir', runDir, ...(exitWithParent ? ['--exit-with-stdin'] : []), ...(opts.args ?? [])],
    {
      stdio: [exitWithParent ? 'pipe' : 'ignore', 'ignore', errFd],
      cwd: opts.cwd,
      env: { ...process.env, ...opts.env },
    },
  );
  // The pipe is only held open; a daemon that already exited must not turn a write-side error into a crash here.
  child.stdin?.on('error', () => {});
  fs.closeSync(errFd);
  const done = supervisor.exited(child).then((info) => {
    if (info.error) fs.appendFileSync(errPath, String(info.error));
  });
  let killRequested = false;
  const cancel = () => {
    if (supervisor.running(child) && !killRequested) {
      killRequested = true;
      child.kill('SIGKILL');
    }
  };
  opts.signal?.addEventListener('abort', cancel, { once: true });
  let client: Client;
  try {
    opts.signal?.throwIfAborted();
    // a daemon that loads a firmware first opens its socket late: the wait ends on the socket or the exit
    const sock = await supervisor.waitFor(
      'ready',
      `digi-emud in ${runDir} opening its socket`,
      () => readSocket(runDir),
      {
        child,
        signal: opts.signal,
        onExit: (info) => {
          const err = fs.readFileSync(errPath, 'utf8').trim().slice(-400);
          return new Error(`digi-emud exited ${info.code ?? -1}: ${err}`);
        },
      },
    );
    opts.signal?.throwIfAborted();
    client = await connect(sock, { ...opts.connect, signal: opts.signal ?? opts.connect?.signal });
    if (opts.signal?.aborted) {
      client.close();
      opts.signal.throwIfAborted();
    }
  } catch (err) {
    cancel();
    await done;
    throw err;
  } finally {
    opts.signal?.removeEventListener('abort', cancel);
  }
  let closing: Promise<void> | undefined;
  return {
    client,
    process: child,
    runDir,
    close() {
      return (closing ??= (async () => {
        // `quit` is answered after the daemon has dropped its runtime (which writes the write-watch summaries), so an acknowledged quit means the
        // evidence is on disk: the supervisor waits for that answer (a SIGKILL during the drop lost the summaries), then gives the exit its grace.
        await supervisor.terminate(child, { request: () => client.quit(), onKill: () => client.close() });
        client.close();
      })());
    },
  };
}
