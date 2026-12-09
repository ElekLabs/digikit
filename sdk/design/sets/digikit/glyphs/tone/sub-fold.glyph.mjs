import { sine } from '../wave/shape.mjs';
// Sub level then fold: a dotted sub wave grows under the main wave over the first three quarters, then the main wave folds.
const fold = (x) => {
  const m = (((x + 1) % 4) + 4) % 4;
  return m < 2 ? m - 1 : 3 - m;
};
export default {
  title: 'Sub and fold',
  size: 'knob',
  range: 'unipolar',
  frames: 13,
  tags: ['tone', 'value'],
  draw(p, v) {
    const sub = Math.min(1, v / 0.75);
    const drive = Math.max(0, (v - 0.75) / 0.25);
    p.plot((t) => fold((1 + drive * 1.6) * sine(t)), { x0: 1, y0: 1, w: 15, h: 7, period: 8 });
    const h = 1 + 2 * Math.round(sub * 3);
    p.plot(sine, { x0: 1, y0: 12 - (h - 1) / 2, w: 15, h, period: 16, dotted: true });
  },
};
