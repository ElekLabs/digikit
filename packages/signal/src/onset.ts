/** The index of the first sample whose magnitude is above `threshold`, or -1. */
export function onset(x: ArrayLike<number>, threshold: number): number {
  for (let i = 0; i < x.length; i++) if (Math.abs(x[i]!) > threshold) return i;
  return -1;
}

/** The first frame at or after `from` where either channel's magnitude exceeds `threshold`, or -1. The channels have the length of `l`. */
export function stereoOnset(l: ArrayLike<number>, r: ArrayLike<number>, threshold: number, from = 0): number {
  for (let i = from; i < l.length; i++) if (Math.abs(l[i]!) > threshold || Math.abs(r[i]!) > threshold) return i;
  return -1;
}
