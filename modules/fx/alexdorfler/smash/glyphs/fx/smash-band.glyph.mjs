// The band Smash works on, as a label tile in the knob's cell: the knob divided by 32, as in the DSP.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const NAMES = ['ALL', 'LOW', 'MID', 'HIGH'];
const STEPS = 4;
const KNOB = 127;

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').ValueGlyphDef} */
export default {
  title: 'Smash band name',
  size: 'cell',
  range: 'unipolar',
  frames: KNOB * STEPS + 1,
  tags: ['fx', 'label'],
  draw: (p, v) => drawLabel(p, NAMES[Math.min(Math.floor((v * KNOB) / 32 + 1e-6), NAMES.length - 1)]),
};
