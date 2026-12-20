// The warp MODE picks, as a label tile in the knob's cell; "UNI" is the same warp with three voices. The order is that of src/freewave.h.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const WARPS = ['SYNC', 'BEND -', 'BEND +', 'PWM', 'ASYM -', 'QUANT', 'FM', 'RING'];
const MORE = ['ASYM +', 'FLIP', 'MIRR', 'HARD CLIP', 'SOFT SAT', 'TUBE', 'RECT', 'PD SELF'];
const LAST = ['LPF', 'HPF', 'STOMP', 'TAPE', 'ZERO SQR', 'DIODE', 'LIN FOLD', 'SINE FOLD'];
const uni = (names) => [...names, ...names.map((w) => `UNI ${w}`)];
const NAMES = [...uni(WARPS), ...uni(MORE), ...uni(LAST)];

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Warp name',
  size: 'cell',
  states: NAMES,
  tags: ['wave', 'label'],
  draw: (p, i) => drawLabel(p, NAMES[i]),
};
