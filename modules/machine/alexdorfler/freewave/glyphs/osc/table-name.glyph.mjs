// The tables of oscillator A (first line) and B (second line), as a label tile in the knob's cell. The order is that of gen/gen.py.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const TABLES = ['BASIC', 'RESO', 'VOX', 'ORGAN', 'FM', 'HOLLOW', 'METAL', 'FOLD'];
const NAMES = TABLES.flatMap((a) => TABLES.map((b) => `${a} ${b}`));

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Wavetable names',
  size: 'cell',
  states: NAMES,
  tags: ['wave', 'label'],
  draw: (p, i) => drawLabel(p, NAMES[i]),
};
