import { colPlot, BOX } from '../wave/shape.mjs';
// Phase distortion curve: a saw morphs into a narrow pulse, then into a resonant ramp with a ripple.
const W = BOX.w;
const saw = (i) => (2 * i) / (W - 1) - 1;
const pulse = (i) => (i < 4 ? 1 : -1);
const res = (i) => (1 - i / (W - 1)) * Math.cos((2 * Math.PI * i) / 5) * 1.1 - i / (W - 1) * 0.2;
const shapes = [saw, pulse, res];
export default {
  title: 'PD curve',
  size: 'knob',
  range: 'unipolar',
  frames: 13,
  tags: ['tone', 'value'],
  draw(p, v) {
    const s = Math.min(1.999, v * 2);
    const k = Math.floor(s);
    const f = s - k;
    colPlot(p, (i) => Math.max(-1, Math.min(1, (1 - f) * shapes[k](i) + f * shapes[k + 1](i))));
  },
};
