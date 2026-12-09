import { poly } from '../filter/shape.mjs';
// The excitation pulse: a sharp spike at 0 that widens and rounds into a soft hump.
export default {
  title: 'Softness',
  size: 'knob',
  range: 'unipolar',
  frames: 12,
  tags: ['tone', 'value'],
  draw(p, v) {
    const hw = 1 + Math.round(v * 5);
    const ht = 9 - Math.round(v * 3);
    const pts = [];
    for (let x = 1; x <= 15; x += 1) {
      const d = Math.abs(x - 8);
      const a = d >= hw ? 0 : v === 0 ? 1 - d / hw : (1 + Math.cos((Math.PI * d) / hw)) / 2;
      pts.push([x, 13 - Math.round(a * ht)]);
    }
    poly(p, pts);
  },
};
