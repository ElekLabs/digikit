import { FIRST, LAST, large, small, widthOf } from './metrics.mjs';
import { shapes } from './small-shapes.mjs';
// The digikit large font: the small shapes scaled, so there is one drawing. Rows are doubled; columns are doubled too when the doubled
// shape still fits the stock width of the character in the large font, else kept.
const W = 8;
const scale = (ch) => {
  const code = ch.charCodeAt(0);
  const shape = shapes[ch];
  const double = 2 * widthOf(small, code) <= widthOf(large, code);
  const wide = shape.map((r) => (double ? [...r].map((c) => c + c).join('') : r));
  return wide.flatMap((r) => [r, r]);
};
const rows = (shape) => Array.from({ length: large.height }, (_, y) => (shape[y] ?? '').padEnd(W, '.')).join('\n');
const codes = Array.from({ length: LAST - FIRST + 1 }, (_, i) => FIRST + i);
/** @type {import('../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Large font',
  size: [W, large.height],
  invertible: false,
  tags: ['font'],
  states: codes.map((c) => String.fromCharCode(c)),
  pixels: codes.map((c) => rows(scale(String.fromCharCode(c)))),
};
