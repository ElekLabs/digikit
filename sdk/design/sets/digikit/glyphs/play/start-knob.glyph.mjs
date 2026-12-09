import { region } from './region.mjs';
// Sample start: the marker moves right; the part after it (the part that plays) is solid.
export default {
  title: 'Start position',
  size: 'knob',
  range: 'unipolar',
  frames: 15,
  tags: ['play', 'value'],
  draw: (p, v) => region(p, Math.round(v * 14), true),
};
