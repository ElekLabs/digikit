// The name of the effect TYPE picks, as a label tile in the knob's cell: up to three lines of 3x5 letters (M and W are five wide, N four, I one).
// The order is that of src/freefx.h. TYPE is the knob divided by 2; the last type keeps the rest of the range, as in the DSP.
const NAMES = [
  'REVERB', 'BPM DELAY', 'SHORT DELAY', 'MOD DELAY', 'GRAIN SHIFT', 'CHOR FLANG', 'PHASER', 'RING MOD',
  'TALK MOD', 'PITCH SHIFT', 'COMP', 'DIST', 'DECI MATOR', 'EQ', 'LPF', 'HPF',
  'TAPE DELAY', 'HIGH PASS DELAY', 'HALL REVERB', 'ROOM REVERB', 'WET REVERB', 'LOOPER', 'PITCH LOOPER', 'STEP SHIFT',
  'SLICER', 'JAG FILTER', 'VINYL BREAK', 'BAND PLUS', 'TOUCH WAH', 'TUBE EQ', 'LIMITER', 'XY FLANG',
  'XY PHASER', 'AUTO PAN', 'LPF MS', 'LPF MG', 'LPF P5', 'LPF OB', 'LPF ACID', 'HPF MS',
  'HPF P5', 'HPF OB', 'HPF ACID', 'BPF', 'BPF MS', 'BPF P5', 'BPF OB', 'BPF ACID',
];
const FONT = {
  A: '.#. #.# ### #.# #.#', B: '##. #.# ##. #.# ##.', C: '.## #.. #.. #.. .##', D: '##. #.# #.# #.# ##.', E: '### #.. ##. #.. ###',
  F: '### #.. ##. #.. #..', G: '.## #.. #.# #.# .##', H: '#.# #.# ### #.# #.#', I: '# # # # #', J: '..# ..# ..# #.# .#.',
  K: '#.# #.# ##. #.# #.#', L: '#.. #.. #.. #.. ###', M: '#...# ##.## #.#.# #...# #...#', N: '#..# ##.# #.## #..# #..#', O: '### #.# #.# #.# ###',
  P: '##. #.# ##. #.. #..', Q: '### #.# #.# ### ..#', R: '##. #.# ##. #.# #.#', S: '.## #.. .#. ..# ##.', T: '### .#. .#. .#. .#.',
  U: '#.# #.# #.# #.# ###', V: '#.# #.# #.# #.# .#.', W: '#...# #...# #.#.# ##.## #...#', X: '#.# #.# .#. #.# #.#', Y: '#.# #.# .#. .#. .#.', 5: '### #.. ##. ..# ##.',
};
const H = 17;
/** The widest line, and the column the names are centred on: the stock knob's centre, which lies left of the tile's. */
const ROOM = 25;
const CENTRE = 10;
// The glyph's samples lie 1/4 knob step apart, so the name changes where the DSP's type does (within 1/8 step).
const STEPS = 4;
const KNOB = 127;

function type(v) {
  return Math.min(Math.floor((v * KNOB) / 2 + 1e-6), NAMES.length - 1);
}

/** @type {import('../../../../../../packages/dkglyph/src/glyph.ts').ValueGlyphDef} */
export default {
  title: 'Effect type name',
  size: 'cell',
  range: 'unipolar',
  frames: KNOB * STEPS + 1,
  tags: ['fx', 'label'],
  draw(p, v) {
    const lines = NAMES[type(v)].split(' ');
    let y = Math.floor((H - (lines.length * 6 - 1)) / 2);
    for (const line of lines) {
      const letters = [...line].map((c) => FONT[c].split(' '));
      const width = letters.reduce((n, l) => n + l[0].length + 1, -1);
      if (width > ROOM) throw new Error(`${line} is ${width} wide`);
      let x = Math.max(0, CENTRE - Math.floor(width / 2));
      for (const l of letters) {
        l.forEach((row, dy) => [...row].forEach((c, dx) => { if (c === '#') p.px(x + dx, y + dy); }));
        x += l[0].length + 1;
      }
      y += 6;
    }
  },
};
