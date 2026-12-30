import {
  describeEmulator,
  emulatedClock,
  steppedClock,
  poll,
  waitClock as waitOnClock,
  type Clock,
  type EmuStatus,
} from '@digi/dk-session';
import { type Session } from './device/session.ts';
import { cancelJob } from './session-policy.ts';

export type { Clock };

const readStatus = (session: Pick<Session, 'status'>) => () => session.status() as unknown as Promise<EmuStatus>;

/** `status` over the watch connection: a stepped clock reads it while its own `step` is in flight. */
const readWatch = (session: Pick<Session, 'watchStatus'>) => () =>
  session.watchStatus() as unknown as Promise<EmuStatus>;

/** A session may declare the waits that need the guest to run (`Session.awaitingGuest`); a stand-in with `status` only declares none. */
type Declaring = Pick<Session, 'status'> & Partial<Pick<Session, 'awaitingGuest'>>;

/** CLOCK whose `pause` is declared to the session's watchdog as a wait for guest progress: on a paused emulator with no job it cannot end. */
const declared = (session: Declaring, clock: Clock): Clock =>
  session.awaitingGuest
    ? { ...clock, pause: (ms) => session.awaitingGuest!('emulated-clock wait', () => clock.pause(ms)) }
    : clock;

/** Free run (a running daemon): dk-session's `emulatedClock` over `session.status()`. */
export function freeClock(session: Declaring): Clock {
  return declared(session, emulatedClock(readStatus(session)));
}

/** dk-session's `poll`: the clock guard counts readings (`DEFAULT_STALLED_POLLS`), the session watchdog judges the daemon. */
export const pollUntil = poll;

/** dk-session's `waitClock`. */
export const waitClock = waitOnClock;

/**
 * The `step` of a stepped clock: advances paused time by `runUntil({ elapsed })` in emulated base-rate instructions (the daemon's `elapsed`),
 * not by raw `step` instructions of the main core.
 */
export function elapsedStep(session: Pick<Session, 'status' | 'client'>) {
  return async (instructions: number): Promise<unknown> => {
    const reported = ((await session.status()) as { elapsed?: unknown }).elapsed;
    if (reported === undefined || reported === null)
      throw new Error('steppedClock.pause: the status reply has no `elapsed`');
    return session.client.runUntil({ elapsed: Number(reported) + instructions });
  };
}

/**
 * The emulator clock for both run modes: each `pause` reads `status.mode` and steps a paused daemon (dk-session's `steppedClock`) or waits on a
 * running one (`freeClock`). A fixture may switch modes inside a case (free while the device boots, paused for protocol reads).
 */
export function emulatorClock(
  session: Pick<Session, 'status' | 'watchStatus' | 'client'> & Partial<Pick<Session, 'awaitingGuest'>>,
): Clock {
  const free = emulatedClock(readStatus(session));
  const stepped = steppedClock(readWatch(session), elapsedStep(session), {
    cancel: cancelJob(session.client),
  });
  return declared(session, {
    now: () => free.now(),
    pause: async (ms) => {
      const status = (await session.status()) as { mode?: string };
      return status.mode === 'paused' ? stepped.pause(ms) : free.pause(ms);
    },
    describe: async () => describeEmulator(await session.status()),
    progress: () => free.progress?.(),
    pollMs: free.pollMs,
  });
}
