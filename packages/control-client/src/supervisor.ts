import type { ChildProcess } from 'node:child_process';

/**
 * The host-process supervisor: the one owner of start, ready and exit for the processes a harness runs (the daemon, Chromium, Vite, dk:dev's
 * helpers). A wait here ends on the event (exit, ready line, socket, pid gone); the only clock is one generous backstop per wait kind, for
 * a process that neither answers nor exits, and the TERM-then-KILL escalation. No other file of a device harness sets a timer
 * (`tools/nx/fixed-waits.mjs` fails one); what an emulator does is judged by its session watchdog, not by seconds.
 *
 * A wait that has a process to watch ends the moment the process exits, so the `ready` backstop only covers a process that is alive and
 * silent. The same backstop bounds the work before a daemon has a socket (`step('ready', ...)`: preparing an environment or an image), where no
 * watchdog exists yet.
 */
export const BACKSTOP_MS = {
  /** A process that was asked to stop (or a step of stopping it) still has not finished. */
  exit: 600_000,
  /** A process that was started has not shown its ready line or opened its socket (a daemon loads a firmware first). */
  ready: 600_000,
  /** Another process holds a lock or a job that this call waits behind (`BUSY`, the run-directory lock). */
  held: 600_000,
} as const;
export type BackstopKind = keyof typeof BACKSTOP_MS;

/** After a stop was asked for politely (or SIGTERM was sent) the process has this long to exit before SIGKILL. */
export const KILL_GRACE_MS = 10_000;

/** How often a wait with no event source (a socket file, a pid, a lock) looks again. */
const POLL_MS = 100;

/** A wait ran into its kind's backstop. */
export class BackstopError extends Error {
  readonly kind: BackstopKind;
  readonly ms: number;
  constructor(kind: BackstopKind, what: string, ms: number) {
    super(`${what}: no answer within the ${ms} ms ${kind} backstop`);
    this.name = 'BackstopError';
    this.kind = kind;
    this.ms = ms;
  }
}

/** The backstops of a supervisor (tests give small ones). */
export interface SupervisorOptions {
  backstopMs?: Partial<Record<BackstopKind, number>>;
  killGraceMs?: number;
}

/** How a process ended. */
export interface ExitInfo {
  code: number | null;
  signal: NodeJS.Signals | null;
  /** The spawn error, when the process never started. */
  error?: Error;
}

export interface Supervisor {
  /** Resolves when CHILD has exited (at once when it already has); never rejects. */
  exited(child: ChildProcess): Promise<ExitInfo>;
  /** Whether CHILD is still running. */
  running(child: ChildProcess): boolean;
  /**
   * Stop CHILD and resolve on its exit. With `request` (a polite quit RPC) the process gets it first and, once it has answered or failed, the
   * grace to exit; without, it gets SIGTERM. Then SIGKILL. `onKill` runs just before the SIGKILL (drop a connection). A request that never answers
   * ends at the `exit` backstop with the same SIGKILL. With `immediate` (a throwaway process with nothing to save) there is no grace: SIGKILL at once.
   */
  terminate(
    child: ChildProcess,
    o?: { request?: () => Promise<unknown>; onKill?: () => void; immediate?: boolean },
  ): Promise<ExitInfo>;
  /**
   * Poll PROBE until it returns a value (not null or undefined), ending when CHILD exits (`onExit` names the failure) or `signal` aborts; the
   * wait of KIND's backstop is the only clock.
   */
  waitFor<T>(
    kind: BackstopKind,
    what: string,
    probe: () => T | null | undefined | Promise<T | null | undefined>,
    o?: { child?: ChildProcess; onExit?: (info: ExitInfo) => Error; signal?: AbortSignal },
  ): Promise<T>;
  /** Resolves with the first line of CHILD's stream that matches READY (its ready line); ends with CHILD's exit. */
  waitLine(child: ChildProcess, stream: NodeJS.ReadableStream, ready: RegExp, what: string): Promise<string>;
  /** Let MS of wall time pass between two looks at something that has no event (a daemon's job, a write burst): pacing, never a deadline. */
  quiet(ms: number): Promise<void>;
  /** Await WORK (a step of stopping or starting: a server close) under KIND's backstop, naming WHAT when it hangs. */
  step<T>(kind: BackstopKind, what: string, work: () => Promise<T>): Promise<T>;
}

/** The one supervisor of the process (`supervisor`), or one with other backstops. */
export function createSupervisor(options: SupervisorOptions = {}): Supervisor {
  const limit = (kind: BackstopKind): number => options.backstopMs?.[kind] ?? BACKSTOP_MS[kind];
  const grace = options.killGraceMs ?? KILL_GRACE_MS;
  const ends = new WeakMap<ChildProcess, { end: Promise<ExitInfo>; done: boolean }>();

  const track = (child: ChildProcess) => {
    let entry = ends.get(child);
    if (!entry) {
      const own = { done: false } as { end: Promise<ExitInfo>; done: boolean };
      own.end = new Promise<ExitInfo>((resolve) => {
        const finish = (info: ExitInfo) => {
          own.done = true;
          resolve(info);
        };
        if (child.exitCode != null || child.signalCode != null) {
          finish({ code: child.exitCode, signal: child.signalCode });
          return;
        }
        child.once('exit', (code, signal) => finish({ code, signal }));
        child.once('error', (error) => finish({ code: null, signal: null, error }));
      });
      ends.set(child, (entry = own));
    }
    return entry;
  };

  const exited = (child: ChildProcess): Promise<ExitInfo> => track(child).end;

  const running = (child: ChildProcess): boolean => !track(child).done;

  /** WAIT against KIND's backstop. */
  const within = async <T>(kind: BackstopKind, what: string, wait: Promise<T>): Promise<T> => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    try {
      return await Promise.race([
        wait,
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => reject(new BackstopError(kind, what, limit(kind))), limit(kind));
        }),
      ]);
    } finally {
      clearTimeout(timer);
    }
  };

  const terminate: Supervisor['terminate'] = async (child, o = {}) => {
    const end = exited(child);
    if (!running(child)) return end;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const killIn = (ms: number) => {
      clearTimeout(timer);
      timer = setTimeout(() => {
        o.onKill?.();
        child.kill('SIGKILL');
      }, ms);
    };
    if (o.immediate) {
      o.onKill?.();
      child.kill('SIGKILL');
    } else if (o.request) {
      // the request is answered after the daemon has dropped what it holds; an acknowledged quit leaves only the exit to wait for
      killIn(limit('exit'));
      const answered = () => killIn(grace);
      // a request that throws before it returns a promise is an answer too: the grace follows, the kill is never left unarmed
      try {
        void o.request().then(answered, answered);
      } catch {
        answered();
      }
    } else {
      child.kill('SIGTERM');
      killIn(grace);
    }
    try {
      return await end;
    } finally {
      clearTimeout(timer);
    }
  };

  const waitFor: Supervisor['waitFor'] = (kind, what, probe, o = {}) => {
    let stopped = false;
    let wake: (() => void) | undefined;
    const loop = (async () => {
      for (;;) {
        o.signal?.throwIfAborted();
        if (o.child) {
          if (!running(o.child)) {
            const info = await exited(o.child);
            throw o.onExit?.(info) ?? new Error(`${what}: the process exited (${info.code ?? info.signal})`);
          }
        }
        const found = await probe();
        if (found !== null && found !== undefined) return found;
        if (stopped) throw new Error(`${what}: stopped`);
        // the pause between two looks ends at once when the process exits
        await new Promise<void>((resolve) => {
          const tick = setTimeout(resolve, POLL_MS);
          wake = () => {
            clearTimeout(tick);
            resolve();
          };
          if (o.child) void exited(o.child).then(wake);
        });
      }
    })();
    return within(kind, what, loop).finally(() => {
      stopped = true;
      wake?.();
    });
  };

  const waitLine: Supervisor['waitLine'] = (child, stream, ready, what) =>
    within(
      'ready',
      what,
      new Promise<string>((resolve, reject) => {
        let pending = '';
        const onData = (chunk: Buffer | string) => {
          pending += String(chunk);
          const lines = pending.split('\n');
          pending = lines.pop() ?? '';
          const hit = lines.find((line) => ready.test(line));
          if (hit !== undefined) {
            stream.off('data', onData);
            resolve(hit);
          }
        };
        stream.on('data', onData);
        void exited(child).then((info) => {
          stream.off('data', onData);
          reject(new Error(`${what}: the process exited (${info.code ?? info.signal}) before its ready line`));
        });
      }),
    );

  return {
    exited,
    running,
    terminate,
    waitFor,
    waitLine,
    quiet: (ms) => new Promise<void>((resolve) => setTimeout(resolve, ms)),
    step: (kind, what, work) => within(kind, what, work()),
  };
}

export const supervisor: Supervisor = createSupervisor();
