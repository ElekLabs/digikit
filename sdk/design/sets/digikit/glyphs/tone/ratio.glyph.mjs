import { BOX } from '../wave/shape.mjs';
// Carrier (solid) over modulator (dotted): the modulator runs from a quarter to four times the carrier rate.
export default {
  title: 'Modulator ratio',
  size: 'knob',
  range: 'unipolar',
  frames: 12,
  tags: ['tone', 'value'],
  draw(p, v) {
    const sine = (t) => Math.sin(2 * Math.PI * t);
    p.plot(sine, { x0: 1, y0: 1, w: 15, h: 5, period: 16 });
    const cycles = 0.25 * 16 ** v;
    p.plot(sine, { x0: 1, y0: 10, w: 15, h: 5, period: BOX.w / cycles, dotted: true });
  },
};
