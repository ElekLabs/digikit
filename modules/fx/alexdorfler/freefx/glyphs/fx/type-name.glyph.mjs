// The name of the effect TYPE picks, as a label tile in the knob's cell.
// The order is that of src/freefx.h. TYPE is the knob divided by 2; the last type keeps the rest of the range, as in the DSP.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const NAMES = [
  'REVERB', 'BPM DELAY', 'SHORT DELAY', 'MOD DELAY', 'GRAIN SHIFT', 'CHOR FLANG', 'PHASER', 'RING MOD',
  'TALK MOD', 'PITCH SHIFT', 'COMP', 'DIST', 'DECI MATOR', 'EQ', 'LPF', 'HPF',
  'TAPE DELAY', 'HIGH PASS DELAY', 'HALL REVERB', 'ROOM REVERB', 'WET REVERB', 'LOOPER', 'PITCH LOOPER', 'STEP SHIFT',
  'SLICER', 'JAG FILTER', 'VINYL BREAK', 'BAND PLUS', 'TOUCH WAH', 'TUBE EQ', 'LIMITER', 'XY FLANG',
  'XY PHASER', 'AUTO PAN', 'LPF MS', 'LPF MG', 'LPF P5', 'LPF OB', 'LPF ACID', 'HPF MS',
  'HPF P5', 'HPF OB', 'HPF ACID', 'BPF', 'BPF MS', 'BPF P5', 'BPF OB', 'BPF ACID',
];
// The glyph's samples lie 1/4 knob step apart, so the name changes where the DSP's type does (within 1/8 step).
const STEPS = 4;
const KNOB = 127;

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').ValueGlyphDef} */
export default {
  title: 'Effect type name',
  size: 'cell',
  range: 'unipolar',
  frames: KNOB * STEPS + 1,
  tags: ['fx', 'label'],
  draw: (p, v) => drawLabel(p, NAMES[Math.min(Math.floor((v * KNOB) / 2 + 1e-6), NAMES.length - 1)]),
};
