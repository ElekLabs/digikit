import { baseline, poly } from './shape.mjs';
// The low-pass curve with its corner sliding from low to high frequency as the value rises.
export default {
  title: 'Cutoff',
  size: 'knob',
  range: 'unipolar',
  frames: 10,
  tags: ['filter', 'value'],
  draw(p, v) {
    baseline(p);
    const c = 2 + Math.round(v * 9);
    const x2 = Math.min(15, c + 7);
    poly(p, [[1, 6], [c, 6], [c + 2, 4], [c + 3, 4], [x2, 4 + 2 * (x2 - (c + 3))]]);
  },
};
