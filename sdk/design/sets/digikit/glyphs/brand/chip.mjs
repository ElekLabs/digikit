// The digikit chip, shared by the brand glyphs (packages/workbench-core/ui/brand/digikit.svg): a body with
// cut corners, three pins on each side and the "dK" monogram, whose k borrows the stem of the d.
// Pins and body are placed from the cell size, so the large and the small logo are one drawing.

/** Pins: `n` per side, `w` wide, `len` long, `pitch` apart, centred on the cell of `size`. */
function pins(p, size, len, w, pitch) {
  const first = Math.floor((size - (2 * pitch + w)) / 2);
  for (let i = 0; i < 3; i++) {
    const a = first + i * pitch;
    p.rect(a, 0, w, len);
    p.rect(a, size - len, w, len);
    p.rect(0, a, len, w);
    p.rect(size - len, a, len, w);
  }
}

/** The body outline with its four corners cut by `cut` pixels, from `lo` to `hi` inclusive. */
function body(p, lo, hi, cut) {
  p.line(lo + cut, lo, hi - cut, lo);
  p.line(lo + cut, hi, hi - cut, hi);
  p.line(lo, lo + cut, lo, hi - cut);
  p.line(hi, lo + cut, hi, hi - cut);
  p.line(lo, lo + cut, lo + cut, lo);
  p.line(hi - cut, lo, hi, lo + cut);
  p.line(lo, hi - cut, lo + cut, hi);
  p.line(hi - cut, hi, hi, hi - cut);
}

// The monogram outlines of the brand image, in its 512 unit space (the d shifted 7 right, as the svg does):
// the d is a stem with a 45 degree top, joined at the foot to a chamfered bowl with a square counter; the k is
// two heavy diagonals. The large logo samples them, so its letters are the brand's own.
const BRAND_D = [[260, 166], [294, 132], [294, 317], [258, 353], [169, 353], [148, 332], [148, 257], [189, 216],
  [252, 216], [252, 251], [203, 251], [184, 270], [184, 317], [246, 317], [260, 303]];
const BRAND_K = [[294, 249], [338, 205], [377, 205], [319, 263], [375, 319], [333, 319], [294, 280]];
const BRAND_BOX = { x: 148, y: 132, w: 229, h: 221 }; // the monogram's bounding box

/** Even-odd point in polygon. */
function inside(poly, x, y) {
  let on = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [ax, ay] = poly[i];
    const [bx, by] = poly[j];
    if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) on = !on;
  }
  return on;
}

/**
 * The monogram scaled to `w` x `h` pixels at (x, y), sampled at pixel centres. `join` closes the slit the brand
 * leaves between the top of the bowl and the stem.
 */
function monogramLarge(p, x, y, w, h, join) {
  for (let r = 0; r < h; r++)
    for (let c = 0; c < w; c++) {
      const bx = BRAND_BOX.x + ((c + 0.5) * BRAND_BOX.w) / w;
      const by = BRAND_BOX.y + ((r + 0.5) * BRAND_BOX.h) / h;
      if (inside(BRAND_D, bx, by) || inside(BRAND_K, bx, by)) p.px(x + c, y + r);
    }
  if (join) {
    // the slit column: the pixel column between the bowl's top bar and the stem, in the bar's rows
    for (let r = 0; r < h; r++) {
      const by = BRAND_BOX.y + ((r + 0.5) * BRAND_BOX.h) / h;
      if (by < 216 || by > 251) continue;
      for (let c = 0; c < w; c++) {
        const bx = BRAND_BOX.x + ((c + 0.5) * BRAND_BOX.w) / w;
        if (bx > 246 && bx < 266) p.px(x + c, y + r);
      }
    }
  }
}

/** A chip of `size` x `size`: pins (`pinLen` long, `pinW` wide, `pitch` apart), the body from `lo` with cut corners, the monogram box. */
function chip(p, spec, rim, join) {
  const hi = spec.size - 1 - spec.lo;
  pins(p, spec.size, spec.pinLen, spec.pinW, spec.pitch);
  for (let i = 0; i < rim; i++) body(p, spec.lo + i, hi - i, spec.cut - i);
  monogramLarge(p, ...spec.mono, join);
}

/** The large chip, 32x32 (the most a glyph holds): 2 px pins, a 24x24 body, the monogram 20x19 (3 px strokes) with the brand's slit between the bowl and the stem. */
export function chipLarge(p) {
  chip(p, { size: 32, pinLen: 4, pinW: 2, pitch: 6, lo: 4, cut: 3, mono: [6, 6, 20, 19] }, 1, false);
}

/** The medium chip, 27x27: 1 px pins, a 19x19 body, the monogram 14x13 (2 px strokes), the slit closed (a 1 px gap reads as noise at this size). */
export function chipMedium(p) {
  chip(p, { size: 27, pinLen: 4, pinW: 1, pitch: 4, lo: 4, cut: 3, mono: [7, 7, 14, 13] }, 1, true);
}

/** The small chip, 15x15: 1 px pins, an 11x11 body and a 1 px monogram. */
export function chipSmall(p) {
  pins(p, 15, 2, 1, 3);
  body(p, 2, 12, 1);
  p.rect(7, 4, 1, 7); // the stem, shared by d and k
  p.px(6, 5); // its top cut at 45 degrees
  p.rect(5, 7, 2, 1); // the bowl
  p.rect(5, 10, 2, 1);
  p.rect(4, 8, 1, 2);
  p.line(8, 7, 10, 5); // the k
  p.line(8, 8, 10, 10);
}
