import { FIRST, LAST, small } from './metrics.mjs';
import { shapes } from './small-shapes.mjs';
// The digikit small font: one state per printable ASCII character (0x20 to 0x7e), named by the character. The cell is as wide as the widest
// glyph (5) and as high as the glyph box; the advance of each character is in metrics.mjs.
const W = 5;
const rows = (shape) => Array.from({ length: small.height }, (_, y) => (shape[y] ?? '').padEnd(W, '.')).join('\n');
const codes = Array.from({ length: LAST - FIRST + 1 }, (_, i) => FIRST + i);
/** @type {import('../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Small font',
  size: [W, small.height],
  invertible: false,
  tags: ['font'],
  states: codes.map((c) => String.fromCharCode(c)),
  pixels: codes.map((c) => rows(shapes[String.fromCharCode(c)])),
};
