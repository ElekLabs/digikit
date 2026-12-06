import { rms } from './level.ts';
import { FS } from './rate.ts';

/** RMS of each block of `size` samples. */
export function blockRms(x: readonly number[], size = 32): number[] {
  return Array.from({ length: Math.floor(x.length / size) }, (_, b) => rms(x.slice(b * size, (b + 1) * size)));
}

/** Seconds from the loudest block until the block RMS first stays below `peak * 10^(db/20)` for the rest of the signal; null when it never does. */
export function decayTime(x: readonly number[], db: number, size = 32, fs = FS): number | null {
  const env = blockRms(x, size);
  const top = env.reduce((m, v, i) => (v > env[m]! ? i : m), 0);
  const limit = env[top]! * 10 ** (db / 20);
  let last = -1;
  env.forEach((v, i) => {
    if (i >= top && v >= limit) last = i;
  });
  return last + 1 >= env.length ? null : ((last + 1 - top) * size) / fs;
}
