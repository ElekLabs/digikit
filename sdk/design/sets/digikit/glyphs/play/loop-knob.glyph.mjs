import { region } from './region.mjs';

// Loop start: as the sample start, the marker moves right; the marker has a triangle at its foot that points into the loop,
// as on the waveform page.
export default {
  title: 'Loop start position',
  size: 'knob',
  range: 'unipolar',
  frames: 15,
  tags: ['play', 'value'],
  draw: (p, v) => {
    const at = Math.round(v * 14);
    region(p, at, true);
    const x = 1 + at;
    const side = x <= 12 ? 1 : -1;
    for (let i = 1; i <= 3; i += 1) p.line(x + side * i, 11 + i - 1, x + side * i, 15 - i + 1);
  },
};
