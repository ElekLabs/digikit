import digits from '../../fonts/digits.glyph.mjs';
// Sample slot 0..15: a lit box with the slot number cut out of it in the set's 3x5 digits.
const FONT = digits.pixels.map((s) => s.split('\n'));
const cut = (p, d, x, y) => {
  FONT[d].forEach((row, j) => [...row].forEach((c, i) => c === '#' && p.px(x + i, y + j, 0)));
};
export default {
  title: 'Sample slot number',
  size: 'knob',
  range: 'unipolar',
  frames: 16,
  tags: ['play', 'value'],
  draw(p, v) {
    const n = Math.round(v * 15);
    p.rect(1, 3, 15, 11);
    for (const [x, y] of [[1, 3], [15, 3], [1, 13], [15, 13]]) p.px(x, y, 0);
    if (n < 10) cut(p, n, 7, 6);
    else {
      cut(p, 1, 5, 6);
      cut(p, n - 10, 9, 6);
    }
  },
};
