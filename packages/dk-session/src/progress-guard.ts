// The one rule for a long emulator rpc (`step`, `run_until`): it fails when the emulator makes no progress, never because it took long.
import { emulatedMsOf, type EmuStatus } from './emu-clock.ts';
import { DEFAULT_HANG_MS } from './waits.ts';

/** Wall ms between status readings while `run` is in flight (a reading only observes progress). */
const WATCH_MS = 2000;

/**
 * The default progress measure: epoch, emulated ms and ColdFire instruction count. A guest that resets in a loop moves the epoch and the
 * count, which is progress here on purpose: a `step` of N instructions still ends, because a soft reset drops the stepping job (the request
 * fails with the reply channel closed, `controller/jobs.rs` `drop_job`) and the engine ends the job on its own instruction count.
 */
export function countOf(status: EmuStatus): string {
  const cf = status.cf as { icount?: unknown } | null | undefined;
  return `${status.epoch}|${emulatedMsOf(status)}|${cf?.icount}`;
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
  /** Wall ms without a change of the measure that fails the run (default `DEFAULT_HANG_MS`). */
  hangMs?: number;
  /** What counts as progress, as a string that changes with it (default `countOf`). Use the wait's own target when the run can end only there. */
  measure?: (status: EmuStatus) => string;
  /** Called when the guard fails the run, to end the daemon job (`job.cancel`) so a later rpc sees no BUSY. Its own failure is ignored. */
  cancel?: () => Promise<unknown>;
}

class Stalled extends Error {}

/**
 * Run a `step` / `run_until` rpc and fail it only when the daemon shows no progress. While `run` is
 * in flight, `status` is read every 2 s. The run fails when epoch, emulated ms and ColdFire
 * instruction count stay unchanged for `hangMs` of wall time (default `DEFAULT_HANG_MS`), or when a
 * `status` call stops answering for that long. The message gives the last count; on that failure
 * `cancel` ends the daemon job. A slow host never fails a run that advances.
 *
 * `status` must not share the connection of `run`: the daemon serves a connection's requests one at
 * a time, so on that connection it is answered only when the run ends (control-client
 * `Client.watchStatus` is the second connection). Callers send the rpc without `timeout_wall_s`:
 * the daemon's limit covers the whole job, so it would fail a slow run.
 */
export async function guardProgress<T>(
  status: () => Promise<EmuStatus>,
  run: () => Promise<T>,
  { hangMs = DEFAULT_HANG_MS, measure = countOf, cancel }: GuardOptions = {},
): Promise<T> {
  let done = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let give: ReturnType<typeof setTimeout> | undefined;
  const watch = new Promise<never>((_resolve, reject) => {
    let token: string | undefined;
    let ms = 0;
    let moved = Date.now();
    const fail = () =>
      reject(
        new Stalled(
          `no progress for ${hangMs} ms of wall time (a wedged daemon?): last count ${token ?? 'unread'}, emulated ${ms.toFixed(1)} ms`,
        ),
      );
    const look = () => {
      if (done) return;
      const left = hangMs - (Date.now() - moved);
      if (left <= 0) return fail();
      let answered = false;
      give = setTimeout(() => {
        if (!answered) fail();
      }, left);
      const next = () => {
        answered = true;
        clearTimeout(give);
        if (!done) timer = setTimeout(look, WATCH_MS);
      };
      status().then((reply) => {
        if (!done) {
          const now = measure(reply);
          if (now !== token) moved = Date.now();
          token = now;
          ms = emulatedMsOf(reply);
        }
        next();
      }, next);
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
    clearTimeout(give);
  }
}
