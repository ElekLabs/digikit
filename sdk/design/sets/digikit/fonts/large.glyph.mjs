import { FIRST, LAST, large, small, widthOf } from './metrics.mjs';
import { shapes } from './small-shapes.mjs';
import { shapes as drawn } from './large-shapes.mjs';
// The digikit large font: our own 9 row shapes (large-shapes.mjs) on rows 4 to 12 of the 15 row box, as the stock large font sits; a character without one takes the small shape scaled (rows
// doubled; columns doubled too when the doubled shape still fits the stock width), so every character of 0x20 to 0x7e has a shape.
const W = 8;
const scale = (ch) => {
  const code = ch.charCodeAt(0);
  const shape = shapes[ch];
  const double = 2 * widthOf(small, code) <= widthOf(large, code);
  const wide = shape.map((r) => (double ? [...r].map((c) => c + c).join('') : r));
  return wide.flatMap((r) => [r, r]);
};
const TOP = 4;
const fits = (shape, code) => shape.every((r) => r.length <= widthOf(large, code));
// the drawn 9 row shape of a character: its own, or its capital (lower case) when that fits the stock width
const own = (ch) => {
  const code = ch.charCodeAt(0);
  for (const c of [ch, ch.toUpperCase()]) if (drawn[c] && fits(drawn[c], code)) return [...Array(TOP).fill(''), ...drawn[c]];
  return null;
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
  pixels: codes.map((c) => rows(own(String.fromCharCode(c)) ?? scale(String.fromCharCode(c)))),
};
