import { poly } from '../filter/shape.mjs';
// Pitch envelope depth: the curve starts high and falls to the dotted target pitch; the start grows with the value.
export default {
  title: 'Bend amount',
  size: 'knob',
  range: 'unipolar',
  frames: 12,
  tags: ['pitch', 'value'],
  draw(p, v) {
    for (let x = 1; x <= 15; x += 2) p.px(x, 13);
    const h = v * 10;
    const pts = [];
    for (let x = 1; x <= 15; x += 1) pts.push([x, 13 - Math.round(h * Math.exp(-(x - 1) / 3.2))]);
    poly(p, pts);
  },
};
