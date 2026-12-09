// A dotted sweep line with an arrow along it: up-right for positive, down-left for negative, none at 0.
export default {
  title: 'Sweep direction',
  size: 'knob',
  range: 'bipolar',
  frames: 13,
  tags: ['fx', 'value'],
  draw(p, v) {
    for (let i = 0; i <= 12; i += 2) p.px(2 + i, 14 - i);
    const s = Math.sign(v);
    if (s === 0) {
      p.frame(7, 7, 3, 3);
      p.px(8, 8, 0);
      return;
    }
    const l = 1 + Math.round(Math.abs(v) * 5);
    const tx = 8 + s * l;
    const ty = 8 - s * l;
    p.line(8, 8, tx, ty);
    if (l >= 3) {
      p.line(tx, ty, tx - s * 2, ty);
      p.line(tx, ty, tx, ty + s * 2);
    }
  },
};
