// The emulator's status reply as emulated time.

/** Base-rate instructions per emulated ms (132 M a second): the unit of the daemon's `elapsed` on every device. */
export const INSNS_PER_MS = 132_000;
/** DSP frames per emulated ms (1500 a second): the fallback of a status reply without `elapsed`. */
export const FRAMES_PER_MS = 1.5;

/** Emulated milliseconds of a status reply. */
export function emulatedMsOf(status: { audio?: unknown; elapsed?: unknown }): number {
  if (status.elapsed !== undefined && status.elapsed !== null) return Number(status.elapsed) / INSNS_PER_MS;
  return Number((status.audio as { frames?: number } | null | undefined)?.frames ?? 0) / FRAMES_PER_MS;
}
