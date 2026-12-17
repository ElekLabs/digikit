// The one rule for a long emulator rpc (`step`, `run_until`): it fails when the emulator makes no progress, never because it took long.
import { emulatedMsOf } from './emulated-ms.ts';
import type { EmuStatus } from './emu-clock.ts';
import { StallCounter, unansweredLimit } from './stall-counter.ts';

/** Wall ms between status readings while `run` is in flight (pacing of a reading that only observes progress, not a limit). */
const WATCH_MS = 2000;

/**
 * The default progress measure: epoch, emulated ms and ColdFire instruction count. A guest that resets in a loop moves the epoch and the
 * count, which is progress here on purpose: a `step` of N instructions still ends, because a soft reset drops the stepping job (the request
 * fails with the reply channel closed, `controller/jobs.rs` `drop_job`) and the engine ends the job on its own instruction count.
 */
export function countOf(status: EmuStatus): string {
  const cf = status.cf;
  const icount = cf && 'icount' in cf ? cf.icount : undefined;
  return `${status.epoch}|${emulatedMsOf(status)}|${icount}`;
}

/**
 * The progress measure of a wait for DSP frames: the frame count alone. The ColdFire keeps running
 * with a halted DSP, so `countOf` would show progress while the frames never arrive.
 */
export function framesOf(status: EmuStatus): string {
  return `${status.dsp_frames}`;
}

/** Options of `guardProgress`. */
export interface GuardOptions {
  /** Answered status readings in a row without a change of the measure that fail the run (default `DEFAULT_STALLED_POLLS_STEP`). */
  stalledPolls?: number;
  /** What counts as progress, as a string that changes with it (default `countOf`). Use the wait's own target when the run can end only there. */
  measure?: (status: EmuStatus) => string;
  /** Called when the guard fails the run, to end the daemon job (`job.cancel`) so a later rpc sees no BUSY. Its own failure is ignored. */
  cancel?: () => Promise<unknown>;
  /** Why the status connection ended, null while it is open: a closed or failed one fails the run at the next reading, whatever it answered. */
  closedReason?: () => Error | null;
}

/** The default count of stalled readings of a step: with the 2 s pacing about the 48 s the wall guard allowed, but a slow host does not shorten it. */
export const DEFAULT_STALLED_POLLS_STEP = 24;

class Stalled extends Error {}

/**
 * Run a `step` / `run_until` rpc and fail it only when the daemon shows no progress. While `run` is
 * in flight, `status` is read every 2 s. The run fails when the measure (epoch, emulated ms and ColdFire
 * instruction count by default) stays unchanged for `stalledPolls` answered readings in a row (`StallCounter`, the rule of the session
 * watchdog). A slow reply that arrives is no stall, and a reply that is an error counts for nothing; a daemon that never answers
 * fails it after `unansweredLimit(stalledPolls)` readings in a row, a closed connection (`closedReason`) at once. The message gives the last count; on that failure
 * `cancel` ends the daemon job.
 *
 * `status` must not share the connection of `run`: the daemon serves a connection's requests one at
 * a time, so on that connection it is answered only when the run ends (control-client
 * `Client.watchStatus` is the second connection). Callers send the rpc without `timeout_wall_s`:
 * the daemon's limit covers the whole job, so it would fail a slow run.
 */
export async function guardProgress<T>(
  status: () => Promise<EmuStatus>,
  run: () => Promise<T>,
  { stalledPolls = DEFAULT_STALLED_POLLS_STEP, measure = countOf, cancel, closedReason }: GuardOptions = {},
): Promise<T> {
  let done = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const watch = new Promise<never>((_resolve, reject) => {
    const looks = new StallCounter();
    const missedLimit = unansweredLimit(stalledPolls);
    let outstanding = false;
    let token: string | undefined;
    let ms = 0;
    const look = () => {
      if (done) return;
      const next = () => {
        if (!done) timer = setTimeout(look, WATCH_MS);
      };
      const ended = closedReason?.();
      if (ended) return reject(new Stalled(`the status connection closed: ${ended.message}`));
      if (outstanding) {
        // the last reading has no reply at the next one's due time
        const missed = looks.miss();
        if (missed >= missedLimit)
          return reject(
            new Stalled(`no reply to ${missed} status readings in a row (a deadlocked or stopped daemon?)`),
          );
        return next();
      }
      outstanding = true;
      status().then(
        (reply) => {
          outstanding = false;
          looks.reply();
          if (!done) {
            token = measure(reply);
            ms = emulatedMsOf(reply);
            if (looks.look(token) >= stalledPolls)
              reject(
                new Stalled(
                  `no progress in ${stalledPolls} status readings in a row (a wedged daemon?): last count ${token}, emulated ${ms.toFixed(1)} ms`,
                ),
              );
          }
        },
        () => {
          // An error reply shows the daemon is alive: neither a stall nor progress; a closed connection ends the run at the next reading.
          outstanding = false;
          looks.reply();
        },
      );
      next();
    };
    timer = setTimeout(look, WATCH_MS);
  });
  try {
    return await Promise.race([run(), watch]);
  } catch (error) {
    if (error instanceof Stalled && cancel) await cancel().catch(() => undefined);
    throw error;
  } finally {
    done = true;
    clearTimeout(timer);
  }
}
