// Shared by play/start-knob and play/end-knob. Not a glyph: a decaying sample waveform, solid where it plays and
// dotted where it does not, with a full-height marker at column `at` (0..14).
const level = (i) => Math.exp(-i / 12) * Math.cos((2 * Math.PI * i) / 7);
export function region(p, at, playsRight) {
  const ys = Array.from({ length: 15 }, (_, i) => 8 - Math.round(level(i) * 4));
  for (let i = 0; i < 15; i += 1) {
    const on = playsRight ? i >= at : i <= at;
    const onNext = playsRight ? i + 1 >= at : i + 1 <= at;
    if (on && onNext && i < 14) p.line(1 + i, ys[i], 2 + i, ys[i + 1]);
    else if (on || i % 2 === 0) p.px(1 + i, ys[i]);
  }
  p.line(1 + at, 2, 1 + at, 14);
}
