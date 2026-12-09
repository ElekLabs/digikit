// A string between nut and bridge with a pick marker moving from the end to the middle and on to the far end.
export default {
  title: 'Pick position',
  size: 'knob',
  range: 'unipolar',
  frames: 13,
  tags: ['voice', 'value'],
  draw(p, v) {
    p.line(1, 7, 1, 13);
    p.line(15, 7, 15, 13);
    p.line(1, 10, 15, 10);
    const x = 2 + Math.round(v * 12);
    p.rect(x - 1, 7, 3, 1);
    p.px(x, 8);
  },
};
