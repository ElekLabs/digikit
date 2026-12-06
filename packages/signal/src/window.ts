/** numpy's Hann window. */
export const hanning = (n: number): number[] =>
  n === 1 ? [1] : Array.from({ length: n }, (_, i) => 0.5 - 0.5 * Math.cos((2 * Math.PI * i) / (n - 1)));
