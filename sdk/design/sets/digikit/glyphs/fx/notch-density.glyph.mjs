import { baseline, poly } from '../filter/shape.mjs';
// A row of narrow notches; their count grows from 1 to 5 with the value.
export default {
  title: 'Notch density',
  size: 'knob',
  range: 'unipolar',
  frames: 5,
  tags: ['fx', 'value'],
  draw(p, v) {
    baseline(p);
    const n = 1 + Math.round(v * 4);
    const pts = [[1, 5]];
    for (let k = 0; k < n; k += 1) {
      const c = Math.round(8 + (k - (n - 1) / 2) * (14 / n));
      pts.push([c - 1, 5], [c, 11], [c + 1, 5]);
    }
    pts.push([15, 5]);
    poly(p, pts);
  },
};
