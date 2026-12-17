// The name of the oscillator type TYPE picks, as a label tile in the knob's cell. The order is that of src/freesynth.h.
import { drawLabel } from '../../../../../../sdk/design/sets/digikit/fonts/label.mjs';

const NAMES = [
  'WAVE FORM', 'DUAL', 'CHORD', 'UNISON', 'RING MOD', 'OSC SYNC', 'VPM', 'WAVE SHAPE',
  'CROSS MOD', 'ADD', 'FORM ANT', 'COMB', 'NOISE', 'PCM COMB', 'AUDIO IN', 'PCM SHAPE',
];

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').StatesGlyphDef} */
export default {
  title: 'Oscillator type name',
  size: 'cell',
  states: NAMES,
  tags: ['wave', 'label'],
  draw: (p, i) => drawLabel(p, NAMES[i]),
};
