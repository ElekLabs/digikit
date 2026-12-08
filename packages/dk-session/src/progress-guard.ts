// The one rule for a long emulator rpc (`step`, `run_until`): it fails when the emulator makes no progress, never because it took long.
import { emulatedMsOf, type EmuStatus } from './emu-clock.ts';
import { DEFAULT_HANG_MS } from './waits.ts';

/** Wall ms between status readings while `run` is in flight (a reading only observes progress). */
const WATCH_MS = 2000;

function countOf(status: EmuStatus): string {
  const cf = status.cf as { icount?: unknown } | null | undefined;
  return `${status.epoch}|${emulatedMsOf(status)}|${cf?.icount}`;
}

/**
 * Run a `step` / `run_until` rpc and fail it only when the daemon shows no progress: while `run` is in flight, `status` is read every 2 s, and
 * the run fails when epoch, emulated ms and ColdFire instruction count stay unchanged for `hangMs` of wall time (default `DEFAULT_HANG_MS`), or a
 * `status` call stops answering for that long. The message gives the last count. A slow host never fails a run that advances. Callers send the
 * rpc without `timeout_wall_s` (the daemon's limit is on the whole job, so it would fail a slow run).
 */
export async function guardProgress<T>(
  status: () => Promise<EmuStatus>,
  run: () => Promise<T>,
  hangMs: number = DEFAULT_HANG_MS,
): Promise<T> {
  let done = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const watch = new Promise<never>((_resolve, reject) => {
    let token: string | undefined;
    let ms = 0;
    let moved = Date.now();
    const fail = () =>
      reject(
        new Error(
          `no progress for ${hangMs} ms of wall time (a wedged daemon?): last count ${token ?? 'unread'}, emulated ${ms.toFixed(1)} ms`,
        ),
      );
    const look = () => {
      if (done) return;
      const left = hangMs - (Date.now() - moved);
      if (left <= 0) return fail();
      let answered = false;
      const give = setTimeout(() => {
        if (!answered) fail();
      }, left);
      const next = () => {
        answered = true;
        clearTimeout(give);
        if (!done) timer = setTimeout(look, WATCH_MS);
      };
      status().then((reply) => {
        if (!done) {
          const now = countOf(reply);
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
  } finally {
    done = true;
    clearTimeout(timer);
  }
}
