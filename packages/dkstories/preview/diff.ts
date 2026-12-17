/** One pixel of a 1-bit story image is lit when its red channel is above half. */
const lit = (rgba: Uint8ClampedArray, i: number) => (rgba[i * 4] ?? 0) > 127;

export interface Difference {
  /** RGBA of the overlay: agreed lit pixels grey, only in the golden blue, only in the current image red, dark where both are dark */
  pixels: Uint8ClampedArray<ArrayBuffer>;
  /** the number of pixels that differ */
  count: number;
}

/** The difference overlay of two images of the same size (RGBA, as a canvas gives them). */
export function difference(golden: Uint8ClampedArray, current: Uint8ClampedArray): Difference {
  const n = Math.min(golden.length, current.length) / 4;
  const pixels = new Uint8ClampedArray(new ArrayBuffer(n * 4));
  let count = 0;
  for (let i = 0; i < n; i += 1) {
    const g = lit(golden, i);
    const c = lit(current, i);
    const [r, gr, b] = g && c ? [90, 90, 90] : g ? [60, 120, 255] : c ? [255, 70, 70] : [8, 9, 12];
    if (g !== c) count += 1;
    pixels.set([r, gr, b, 255], i * 4);
  }
  return { pixels, count };
}
