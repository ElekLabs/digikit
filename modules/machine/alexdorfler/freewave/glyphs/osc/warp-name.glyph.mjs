// The warp MODE picks, as a label tile in the knob's cell; "UNI" is the same warp with three voices. The order is that of src/freewave.h.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const WARPS = ['SYNC', 'BEND UP', 'BEND DOWN', 'PWM', 'ASYM', 'QUANT', 'FM', 'RING'];
const NAMES = [...WARPS, ...WARPS.map((w) => `UNI ${w}`)];

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Warp name',
  size: 'cell',
  states: NAMES,
  tags: ['wave', 'label'],
  draw: (p, i) => drawLabel(p, NAMES[i]),
};
