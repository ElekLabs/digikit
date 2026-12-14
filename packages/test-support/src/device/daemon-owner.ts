import { Session, type SessionOptions } from './session.ts';
import { keptTestClaim, keptTestOn, keptTestRefusal } from '../dev/kept-test.ts';
import { answers, IDLE_EXIT_SECONDS } from '../dev/kept.ts';
import { resolveDsp } from '../session-policy.ts';
import type { RunDirClaim } from '../emulator/run-claim.ts';
import { inStep, startNoProgressWatchdog, type Watchdog } from '../emulator/watchdog.ts';

/**
 * Who owns the emulator daemon a rig runs against, and how it is let go.
 * - `fresh`: the default and the only path of a gate. The rig starts its own daemon and quits it at the end.
 * - `kept`: chosen only explicitly, by `dk:dev --test` (it sets `DIGI_KEPT_TEST` for its own vitest child). The rig attaches to the kept daemon of its
 *   device and mode (starting it the first time) and detaches at the end. Never a proof.
 * Fresh is the absence of the kept choice, never a flag a gate sets.
 */
export type DaemonPolicy = 'fresh' | 'kept';

/** The policy the environment chooses: kept only when `dk:dev --test` said so. */
export const daemonPolicy = (env: NodeJS.ProcessEnv = process.env): DaemonPolicy =>
  keptTestOn(env) ? 'kept' : 'fresh';

export class DaemonOwner {
  readonly #policy: DaemonPolicy;

  constructor(policy: DaemonPolicy = daemonPolicy()) {
    this.#policy = policy;
  }

  get kept(): boolean {
    return this.#policy === 'kept';
  }

  /** The run directory of the daemon: the kept daemon's own, or what the rig asks for (undefined: a fresh temporary one). */
  claim(
    opts: Pick<SessionOptions, 'device'> & Parameters<typeof resolveDsp>[0],
    fresh: (() => RunDirClaim | undefined) | undefined,
  ): RunDirClaim | undefined {
    return this.kept ? keptTestClaim(opts.device, resolveDsp(opts)) : fresh?.();
  }

  /** Let go of the daemon: a kept one is detached, an owned one is closed. */
  release(session: Session, options?: { preserveDiagnostics?: boolean }): Promise<void> {
    return this.kept ? session.detach() : session.close(options);
  }

  /**
   * Reach a daemon: attach to the kept one when it answers, otherwise start one.
   * `setup` runs the rig's own setup (image, preset cards) in the daemon's directory before an attach.
   */
  async start(args: {
    scope: string;
    options: Omit<SessionOptions, 'runtime'>;
    patchSet?: string;
    claim: RunDirClaim | undefined;
    setup: (dir: string) => Promise<void>;
    watchdog: () => Watchdog | undefined;
    onWatchdog: (watchdog: Watchdog) => void;
  }): Promise<Session> {
    const { options, claim } = args;
    if (this.kept && options.startEmpty) throw new Error(keptTestRefusal(`${args.scope} (it starts an empty daemon)`));
    if (this.kept && claim && (await answers(claim.dir))) {
      // the daemon of an earlier run: the rig's setup runs as for a new one (its image and cards), the daemon and its caches are reused
      await args.setup(claim.dir);
      const session = await Session.attach(
        { ...options, runtime: { patchSet: args.patchSet, reuse: true } },
        claim.dir,
      );
      args.onWatchdog(startNoProgressWatchdog(session));
      await session.client.eventsSubscribe();
      return session;
    }
    return inStep('session.start', args.watchdog, () =>
      Session.start({
        ...options,
        onSession: (started) => args.onWatchdog(startNoProgressWatchdog(started)),
        ...(claim ? { runDir: claim.dir, snapshotDir: claim.snapshotDir } : {}),
        ...(this.kept ? { kept: { idleExitSeconds: IDLE_EXIT_SECONDS } } : {}),
        runtime: { patchSet: args.patchSet, reuse: true },
      }),
    );
  }
}
