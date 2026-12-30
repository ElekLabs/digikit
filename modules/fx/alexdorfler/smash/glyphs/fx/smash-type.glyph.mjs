// The name of the effect a slot's FX knob picks, as a label tile in the knob's cell.
// The order is that of src/smash.h. The type is the knob divided by 6; the last type keeps the rest of the range, as in the DSP.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const NAMES = [
  'OFF', 'GAIN', 'SOFT CLIP', 'HARD CLIP', 'FUZZ', 'HALF WAVE', 'FULL WAVE', 'PHASE DIST', 'FLANG', 'FLANG WET', 'RING', 'RING WET',
  'LPF', 'LPF RES', 'LPF PEAK', 'BPF', 'BPF RES', 'BPF PEAK', 'HPF', 'HPF RES', 'HPF PEAK',
];
// The glyph's samples lie 1/4 knob step apart, so the name changes where the DSP's type does.
const STEPS = 4;
const KNOB = 127;

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').ValueGlyphDef} */
export default {
  title: 'Smash type name',
  size: 'cell',
  range: 'unipolar',
  frames: KNOB * STEPS + 1,
  tags: ['fx', 'label'],
  draw: (p, v) => drawLabel(p, NAMES[Math.min(Math.floor((v * KNOB) / 6 + 1e-6), NAMES.length - 1)]),
};
