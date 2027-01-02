/** One DSP block in a capture: 32 stereo frames, interleaved. */
export const BLOCK_SAMPLES = 64;

/**
 * Refuses a capture that starts in sound, such as the release of the note before: a compare from the onsets on takes that tail for
 * the onset. No new note reaches the output within the first block.
 */
export function assertSilentStart(samples: ArrayLike<number>, tag: string): void {
  const sounding: number[] = [];
  let peak = 0;
  for (let i = 0; i < Math.min(BLOCK_SAMPLES, samples.length); i++) {
    if (samples[i] === 0) continue;
    sounding.push(i);
    peak = Math.max(peak, Math.abs(samples[i]!));
  }
  if (!sounding.length) return;
  throw new Error(
    `${tag} capture starts in sound: ${sounding.length} nonzero samples of its first ${BLOCK_SAMPLES} (${sounding[0]} to ${sounding.at(-1)}), ` +
      `peak ${peak.toExponential(3)} (${(20 * Math.log10(peak)).toFixed(1)} dBFS): a note still sounds, or something hums`,
  );
}
