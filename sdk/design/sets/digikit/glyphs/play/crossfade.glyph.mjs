// Loop crossfade, as the Tonverk shows it: a hatched triangle that falls (solid left edge) and one that rises (solid right
// edge). Fixed: triangles that widen with the value read as flags below the middle; the knob shows the number.
const TOP = 3;
const BOTTOM = 13;
const WIDTH = 7;

/** @type {import('../../../../packages/dkglyph/src/glyph.ts').StaticGlyphDef} */
export default {
  title: 'Crossfade',
  size: 'knob',
  tags: ['play'],
  draw(p) {
    for (let y = TOP; y <= BOTTOM; y += 1) {
      const left = 1 + Math.round(((WIDTH - 1) * (BOTTOM - y)) / (BOTTOM - TOP));
      const right = 1 + Math.round(((WIDTH - 1) * (y - TOP)) / (BOTTOM - TOP));
      for (let i = 0; i < left; i += 1) if (i === 0 || (1 + i + y) % 2 === 0) p.px(1 + i, y);
      for (let i = 0; i < right; i += 1) if (i === 0 || (15 - i + y) % 2 === 0) p.px(15 - i, y);
    }
  },
};
