import { BOX, wavePlot } from './shape.mjs';
// Two-state oscillator switch: saw, then square.
export default {
  title: 'Saw or square',
  size: 'knob',
  states: ['saw', 'square'],
  tags: ['wave'],
  draw(p, i) {
    const { x0, y0, w, h } = BOX;
    const x1 = x0 + w - 1;
    const bot = y0 + h - 1;
    if (i === 0) {
      wavePlot(p, (t) => 2 * t - 1, { ...BOX, period: w - 1 });
      p.line(x1, y0, x1, bot);
    } else {
      p.line(x0, y0, x0 + 7, y0);
      p.line(x0 + 7, y0, x0 + 7, bot);
      p.line(x0 + 7, bot, x1, bot);
    }
  },
};
