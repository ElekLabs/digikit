// A name as a label tile of the size class `cell`, in place of a parameter's knob: up to three lines of 3x5 letters (M and W are five wide, N four, I one).
const FONT = {
  A: '.#. #.# ### #.# #.#', B: '##. #.# ##. #.# ##.', C: '.## #.. #.. #.. .##', D: '##. #.# #.# #.# ##.', E: '### #.. ##. #.. ###',
  F: '### #.. ##. #.. #..', G: '.## #.. #.# #.# .##', H: '#.# #.# ### #.# #.#', I: '# # # # #', J: '..# ..# ..# #.# .#.',
  K: '#.# #.# ##. #.# #.#', L: '#.. #.. #.. #.. ###', M: '#...# ##.## #.#.# #...# #...#', N: '#..# ##.# #.## #..# #..#', O: '### #.# #.# #.# ###',
  P: '##. #.# ##. #.. #..', Q: '### #.# #.# ### ..#', R: '##. #.# ##. #.# #.#', S: '.## #.. .#. ..# ##.', T: '### .#. .#. .#. .#.',
  U: '#.# #.# #.# #.# ###', V: '#.# #.# #.# #.# .#.', W: '#...# #...# #.#.# ##.## #...#', X: '#.# #.# .#. #.# #.#', Y: '#.# #.# .#. .#. .#.', Z: '### ..# .#. #.. ###',
  5: '### #.. ##. ..# ##.', '+': '... .#. ### .#. ...', '-': '... ... ### ... ...',
};
const H = 17;
/** The widest line, and the column the names are centred on: the stock knob's centre, which lies left of the tile's. */
const ROOM = 25;
const CENTRE = 10;

/** Draw `name` into the raster `p`, one line per word. */
export function drawLabel(p, name) {
  const lines = name.split(' ');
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
}
