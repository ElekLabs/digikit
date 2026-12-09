import { BOX, colPlot, tri } from './shape.mjs';
// Oscillator wave: saw, triangle, narrow pulse, then the pulse widens to a square.
const W = BOX.w;
const saw = (i) => (2 * i) / (W - 1) - 1;
const triangle = (i) => tri(i / BOX.period);
export default {
  title: 'Saw to pulse',
  size: 'knob',
  range: 'unipolar',
  frames: 13,
  tags: ['wave', 'value'],
  draw(p, v) {
    const s = v * 3;
    if (s >= 2) {
      const w = 3 + Math.round((s - 2) * 5);
      colPlot(p, (i) => (i < w ? 1 : -1));
      return;
    }
    const a = s < 1 ? saw : triangle;
    const b = s < 1 ? triangle : (i) => (i < 3 ? 1 : -1);
    const f = s % 1;
    colPlot(p, (i) => (1 - f) * a(i) + f * b(i));
  },
};
