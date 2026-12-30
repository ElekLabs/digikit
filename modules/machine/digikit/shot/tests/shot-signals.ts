// Generated PCM16 fixtures that say where a sample starts and ends. A sine hides a shift of the start (every cycle looks the same); these do not.
// The data is made here, never taken from a real sample.

/** A little-endian PCM16 WAV of `rate` Hz; `planes` holds one array of samples per channel (all of one length). */
export function pcmWav(rate: number, planes: Int16Array[]): Uint8Array {
  const channels = planes.length;
  const frames = planes[0]!.length;
  const wav = Buffer.alloc(44 + frames * channels * 2);
  wav.write('RIFF', 0);
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(channels, 22);
  wav.writeUInt32LE(rate, 24);
  wav.writeUInt32LE(rate * channels * 2, 28);
  wav.writeUInt16LE(channels * 2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(frames * channels * 2, 40);
  for (let n = 0; n < frames; n++)
    for (let c = 0; c < channels; c++) wav.writeInt16LE(planes[c]![n]!, 44 + (n * channels + c) * 2);
  return Uint8Array.from(wav);
}

/** A counter: sample n is `start + step * n`, wrapped into 16 bits, so every sample of up to 65,536 frames is unique (an odd `step` keeps that). */
export function ramp(frames: number, start = -30000, step = 7): Int16Array {
  const out = new Int16Array(frames);
  for (let n = 0; n < frames; n++) out[n] = ((((start + step * n) % 65536) + 98304) % 65536) - 32768;
  return out;
}

/** Zeros with a `width`-frame pulse of `level` starting at each frame of `at`. */
export function clicks(frames: number, at: number[], width = 16, level = 30000): Int16Array {
  const out = new Int16Array(frames);
  for (const start of at) out.fill(level, start, Math.min(frames, start + width));
  return out;
}

/** The start frames of the pulses in `x`: a frame whose magnitude is above `threshold`, at least `gap` frames after the last one found. */
export function clickFrames(x: ArrayLike<number>, threshold: number, gap: number, from = 0): number[] {
  const found: number[] = [];
  for (let i = from; i < x.length; i++)
    if (Math.abs(x[i]!) > threshold && (!found.length || i - found.at(-1)! >= gap)) found.push(i);
  return found;
}

/** The frames of the pulse that starts at `start` in `x`: the run of frames at or above `threshold` in magnitude. */
export function pulseWidth(x: ArrayLike<number>, start: number, threshold: number): number {
  let n = 0;
  while (start + n < x.length && Math.abs(x[start + n]!) > threshold) n++;
  return n;
}
