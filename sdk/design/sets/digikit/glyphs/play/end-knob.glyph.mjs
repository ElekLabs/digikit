import { region } from './region.mjs';
// Sample end: the marker moves right; the part before it (the part that plays) is solid.
export default {
  title: 'End position',
  size: 'knob',
  range: 'unipolar',
  frames: 15,
  tags: ['play', 'value'],
  draw: (p, v) => region(p, Math.round(v * 14), false),
};
