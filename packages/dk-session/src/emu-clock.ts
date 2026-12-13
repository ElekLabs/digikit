// The emulator's clock and probe, from a `status()` function (the daemon's `status` reply), so dk-session needs no control-client.
// Emulated ms come from the ColdFire instruction count (`elapsed`, 132 M a second, counted from the last reset or restore in every mode); a
// reply without `elapsed` falls back to the DSP frame counter (1500 frames a second). The ColdFire runs whenever the daemon runs, so the clock
// still rises after a deliberate DSP stop and a wait ends by emulated time instead of hanging.
import type { EmulatedProbe } from './dkupload-core.ts';
import { guardProgress, type GuardOptions } from './progress-guard.ts';
import { StallCounter, unansweredLimit } from './stall-counter.ts';
import { DEFAULT_STALLED_POLLS, EMULATED_POLL_MS, forwardMeter, type Clock } from './waits.ts';

/** Base-rate instructions per emulated ms (132 M a second): the unit of the daemon's `elapsed` on every device. */
export const INSNS_PER_MS = 132_000;
/** DSP frames per emulated ms (1500 a second): the fallback of a status reply without `elapsed`. */
export const FRAMES_PER_MS = 1.5;
/** Emulated ms one probe may take. A probe lost while the device restarts ends after this much emulated time (a slow host slows the clock too). */
export const PROBE_EMULATED_MS = 2000;
/** The longest wait of one receive of a probe (the largest timer delay): the probe's own end is its emulated bound or a stalled clock, never this. */
const PROBE_RECV_MS = 2 ** 31 - 1;
/** Clock readings (one every `PROBE_READ_MS`) a probe may see with no movement of the emulated clock, or unanswered, before it fails: a probe on a stopped emulator or a dead link. */
const PROBE_STALLED_READINGS = 1800;
/** Wall ms between clock readings while a probe waits. */
const PROBE_READ_MS = 100;
/** Wall ms between status readings while `pauseEmulated` waits for emulated time (a reading only observes progress). */
const PAUSE_READ_MS = 25;
/** Readings (one every `PAUSE_READ_MS`) a `pauseEmulated` of `ms` emulated ms may see no movement of the emulated clock (and no job progress): `PAUSE_STALLED_BASE` plus `PAUSE_STALLED_PER_MS` a ms. */
const PAUSE_STALLED_BASE = 2400;
const PAUSE_STALLED_PER_MS = 1;

/** The status fields that show a restart or load making progress (the daemon's `status` reply has more). */
export interface ProgressStatus {
  job?: {
    kind?: string;
    wall_seconds?: number;
    phase?: string | null;
    progress?: number | null;
    icount?: number;
  } | null;
  epoch?: unknown;
  cf?: object | null;
}

export type EmuStatus = ProgressStatus & { audio?: unknown; elapsed?: unknown; mode?: string; dsp_frames?: unknown };

/** A job (cold boot, card load, stepping or `firmware.load`) is running: the emulated clock may stand still while it does. */
export function isLoading(status: ProgressStatus | undefined): boolean {
  return Boolean(status?.job);
}

function icount(counts: object | null | undefined): unknown {
  return (counts as { icount?: unknown } | null | undefined)?.icount;
}

/**
 * Movement other than the emulated clock, as a string that changes with it: the epoch and, only while a job runs, the ColdFire and job
 * instruction counts (a cold boot moves only these). Outside a job only the epoch counts, so a halted DSP with a running ColdFire is still stuck.
 */
export function restartProgress(status: ProgressStatus | undefined): string {
  const loading = isLoading(status);
  return [status?.epoch, loading ? icount(status?.cf) : undefined, loading ? icount(status?.job) : undefined].join('|');
}

/** The counts for a stuck message, empty when no job runs. */
export function describeRestart(status: ProgressStatus | undefined): string {
  if (!isLoading(status)) return '';
  return ` (job active: icount ${icount(status?.cf)}, job ${JSON.stringify(status?.job)})`;
}

/**
 * Is the emulator booting and moving? A reader of the daemon's `status`: each call is a look. The emulated CPU advances when the main clock
 * rises or the running job's counts change (a cold boot holds the main clock at 0 and moves only the job's count; the count restarts at 0 when a soft
 * reset reboots it, so any change counts). That counts as boot progress while a job runs and for the one look where it ended: the main clock then
 * jumps by the whole boot, which is a finished boot, not a stall. After that only a new job counts. The first look only sets the baseline.
 */
export function bootProgress(read: () => Promise<EmuStatus>): () => Promise<boolean> {
  let lastMs: number | undefined;
  let lastToken: string | undefined;
  let wasLoading = false;
  return async () => {
    const status = await read();
    const ms = emulatedMsOf(status);
    const token = restartProgress(status);
    const advanced = lastMs !== undefined && (ms > lastMs || token !== lastToken);
    const booting = isLoading(status) || wasLoading;
    lastMs = ms;
    lastToken = token;
    wasLoading = isLoading(status);
    return advanced && booting;
  };
}

/** Emulated milliseconds of a status reply. */
export function emulatedMsOf(status: { audio?: unknown; elapsed?: unknown }): number {
  if (status.elapsed !== undefined && status.elapsed !== null) return Number(status.elapsed) / INSNS_PER_MS;
  return Number((status.audio as { frames?: number } | null | undefined)?.frames ?? 0) / FRAMES_PER_MS;
}

/** What the emulator reports (mode, CPU state, phase, error, PC), for the message of a stuck clock. */
export function describeEmulator(status: object): string {
  const st = status as { mode?: string; epoch?: number; cf?: Record<string, unknown> };
  const cf = st.cf ?? {};
  const hex = (v: unknown) => (typeof v === 'number' ? `0x${v.toString(16)}` : String(v));
  return `[mode ${st.mode}, epoch ${st.epoch}, cpu_state ${cf.cpu_state}, phase ${cf.phase}, error ${JSON.stringify(cf.error)}, pc ${hex(cf.pc)}, icount ${cf.icount}, guard_hits ${cf.guard_hits}]`;
}

/**
 * Free run: `now` is the emulated ms of `status()`. `pause(ms)` waits `ms` of wall time through the global timer (vitest fake timers replace it) and reads nothing:
 * every wait calls `now()` after `pause`, and `now()` updates `progress()`. A clock that drops (reboot, restore) is handled by the waits: they count only forward movement.
 * No stuck guard in `pause`: `poll`, `waitClock` and the boot wait own one per wait (`stuckGuard`).
 *
 * `pauseEmulated(ms, stalledPolls?)` is the explicit emulated-time wait, for a capture window that must hold the same emulated time on any host speed: it returns when the emulated clock has advanced by `ms` (the same ms as `now`), so a
 * wait or a capture window holds the same emulated time on any host speed; it reads `status()` every few wall ms only to see the progress.
 * A clock that drops (reboot, restore) adds nothing: only forward movement counts. While a job (boot, load) holds the clock still, `pauseEmulated` returns after a wall interval, so the wait reads the state itself. When the clock stands still (and no job moves) for
 * `stalledPolls` of the caller or, without one, `PAUSE_STALLED_BASE + PAUSE_STALLED_PER_MS * ms` readings in a row (a paused or halted emulator), `pauseEmulated` throws with the emulator state.
 * The waits (`poll`, `waitClock`, the boot wait) keep their own stuck guards.
 */
export function emulatedClock(status: () => Promise<EmuStatus>): Clock {
  let progress: string | undefined;
  let lastReply: EmuStatus | undefined;
  const read = async () => {
    const reply = await status();
    lastReply = reply;
    progress = restartProgress(reply);
    return reply;
  };
  return {
    now: async () => emulatedMsOf(await read()),
    pause: async (ms) => {
      await new Promise<void>((r) => setTimeout(r, ms));
    },
    pauseEmulated: async (ms, stalledPolls) => {
      if (!(ms > 0)) return;
      const forward = forwardMeter();
      let last = emulatedMsOf(await read());
      let waited = forward(last);
      const looks = new StallCounter();
      const limit = stalledPolls ?? PAUSE_STALLED_BASE + PAUSE_STALLED_PER_MS * ms;
      while (waited < ms) {
        await new Promise<void>((r) => setTimeout(r, PAUSE_READ_MS));
        const now = emulatedMsOf(await read());
        waited = forward(now);
        const stalled = looks.look(`${now}|${progress}`);
        const advanced = now > last;
        last = now;
        // a job (cold boot, load) may hold the emulated clock still: return after a wall interval so the wait reads its state
        if (!advanced && lastReply && isLoading(lastReply)) return;
        if (waited < ms && stalled >= limit) {
          const detail = await status().then(
            (r) => `${describeEmulator(r)}${describeRestart(r)}`,
            (e: unknown) => `status failed: ${String(e)}`,
          );
          throw new Error(
            `pauseEmulated(${ms} ms): emulated clock stuck at ${last.toFixed(1)} ms for ${stalled} readings in a row after ${waited.toFixed(1)} ms (a paused or halted emulator?) ${detail}`,
          );
        }
      }
    },
    describe: async () => {
      const reply = await status();
      return `${describeEmulator(reply)}${describeRestart(reply)}`;
    },
    progress: () => progress,
    pollMs: EMULATED_POLL_MS,
  };
}

/** Emulated ms one `step` rpc of a stepped clock covers: a long window stays several short rpcs, none near the control client's timeout. */
const STEP_CHUNK_MS = 250;

/** `stalledPolls`: status readings in a row that may show no progress (emulated ms, instruction count, epoch all unchanged) before a step fails. */
export interface SteppedClockOptions {
  stalledPolls?: number;
  /** Ends the daemon job (`job.cancel`) when a step fails for no progress, so the caller sees the stall and no BUSY after it. */
  cancel?: () => Promise<unknown>;
}

async function stepEmulated(
  status: () => Promise<EmuStatus>,
  step: (instructions: number) => Promise<unknown>,
  ms: number,
  guard: GuardOptions,
): Promise<void> {
  for (let left = ms; left > 0; left -= STEP_CHUNK_MS) {
    const instructions = Math.ceil(Math.min(left, STEP_CHUNK_MS) * INSNS_PER_MS);
    await guardProgress(status, () => step(instructions), guard);
  }
}

/**
 * A paused daemon: time passes only when stepped. `now` is the emulated ms of `status()`; `pause(ms)` steps the daemon by `ms` emulated ms
 * (`step(instructions)`, the daemon's `step`, no wall limit) instead of waiting wall time, so a wait bounded by N ms of emulated time ends when the
 * emulated clock has moved N ms, on any host speed and however many reads that takes. A chunk fails the pause only when the emulator shows no progress (emulated ms,
 * instruction count) for `stalledPolls` readings (default `DEFAULT_STALLED_POLLS`), however long the step takes while it advances.
 */
export function steppedClock(
  status: () => Promise<EmuStatus>,
  step: (instructions: number) => Promise<unknown>,
  { stalledPolls = DEFAULT_STALLED_POLLS, cancel }: SteppedClockOptions = {},
): Clock {
  const base = emulatedClock(status);
  return {
    ...base,
    pause: (ms) => stepEmulated(status, step, ms, { stalledPolls, cancel }),
    pauseEmulated: (ms) => stepEmulated(status, step, ms, { stalledPolls, cancel }),
  };
}

/**
 * Bound one probe (`dk.info`, `dk.logPage`, ...) in emulated time: `run` gets `{ signal, ms }`; the signal fires `emulatedMs` of clock time after the
 * probe started (the clock only counts forward; a restart that lowers it starts the count again) and the probe then fails like a lost request.
 * A probe also ends when `closedReason` reports a closed connection, or after `unansweredLimit` readings in a row that got no answer or were rejected.
 * Give the result to `DkSessionOptions.emulatedProbe`.
 */
export function emulatedProbe(
  clock: Pick<Clock, 'now'>,
  defaultMs = PROBE_EMULATED_MS,
  { closedReason }: Pick<GuardOptions, 'closedReason'> = {},
): EmulatedProbe {
  return async <T>(
    run: (limit: { signal: AbortSignal; ms: number }) => Promise<T>,
    emulatedMs: number = defaultMs,
  ): Promise<T> => {
    const ctl = new AbortController();
    let live = true;
    const watch = (async () => {
      const moved = forwardMeter();
      const looks = new StallCounter();
      const missedLimit = unansweredLimit(PROBE_STALLED_READINGS);
      let outstanding = false;
      while (live) {
        await new Promise<void>((r) => setTimeout(r, PROBE_READ_MS));
        if (!live) break;
        // the same rule as `guardProgress`: a closed status connection ends the probe at once
        if (closedReason?.()) return ctl.abort();
        if (outstanding) {
          // the last reading has no reply at the next one's due time: a dead link ends the probe like a lost request
          if (looks.miss() >= missedLimit) return ctl.abort();
          continue;
        }
        outstanding = true;
        clock.now().then(
          (now) => {
            outstanding = false;
            looks.reply();
            if (!live) return;
            if (moved(now) >= emulatedMs || looks.look(String(now)) >= PROBE_STALLED_READINGS) ctl.abort();
          },
          () => {
            // a rejected reading is no answer: it counts towards the unanswered limit like a reading that never returns
            outstanding = false;
            if (live && looks.miss() >= missedLimit) ctl.abort();
          },
        );
      }
    })().catch(() => {});
    try {
      return await run({ signal: ctl.signal, ms: PROBE_RECV_MS });
    } finally {
      live = false;
      await watch;
    }
  };
}
