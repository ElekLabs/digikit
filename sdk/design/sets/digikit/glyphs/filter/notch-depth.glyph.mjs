import { baseline, poly } from './shape.mjs';
// A flat response with a notch whose dip deepens with the value (45 degree flanks).
export default {
  title: 'Notch depth',
  size: 'knob',
  range: 'unipolar',
  frames: 7,
  tags: ['filter', 'value'],
  draw(p, v) {
    baseline(p);
    const d = Math.round(v * 6);
    poly(p, [[1, 6], [7 - d, 6], [7, 6 + d], [9, 6 + d], [9 + d, 6], [15, 6]]);
  },
};
