import { expect, test } from 'vitest';
import { compareToGolden, mismatchesOf } from '../runtime/golden-screen.ts';

/** The letter P of the two fonts: the firmware's has two corner pixels more. */
const OURS = ['##.', '#.#', '##.', '#..', '#..'];
const FIRMWARE = ['###', '#.#', '###', '#..', '#..'];
const AREA = { x: 0, y: 0, w: 3, h: 8 };

/** The letter one row below the top of the box, or `down` rows lower, dark on a lit ground when `inverted`. */
const lit = (letter: string[], inverted: boolean, down = 0) =>
  [...Array(AREA.h).keys()].map((y) =>
    [...Array(AREA.w).keys()].map((x) => (letter[y - 1 - down]?.[x] === '#') !== inverted),
  );

function frameOf(rows: boolean[][]): Uint8Array {
  const frame = new Uint8Array(1024);
  rows.forEach((row, y) => row.forEach((on, x) => on && (frame[7 - (y >> 3) + 8 * x]! |= 1 << (y & 7))));
  return frame;
}

const mismatches = (golden: boolean[][], device: boolean[][]) =>
  mismatchesOf(
    compareToGolden(
      { width: AREA.w, height: AREA.h, pixels: Uint8Array.from(golden.flat(), (on) => (on ? 255 : 0)) },
      frameOf(device),
      AREA,
      [[AREA]],
    ),
  );

test.each([false, true])(
  'one letter whose corner pixels differ between the fonts is the same text (inverted: %s)',
  (inverted) => {
    expect(mismatches(lit(OURS, inverted), lit(FIRMWARE, inverted))).toEqual([]);
  },
);

test.each([false, true])('a narrower text is not (inverted: %s)', (inverted) => {
  const narrow = OURS.map((row) => `${row.slice(0, 1)}..`);
  expect(mismatches(lit(OURS, inverted), lit(narrow, inverted))).toHaveLength(1);
});

test('a filled row of a letter counts, a filled row beside the highlight does not', () => {
  const slanted = ['###', '..#', '.#.', '.#.', '.#.'];
  const straight = ['###', '..#', '..#', '..#', '..#'];
  expect(mismatches(lit(slanted, true), lit(straight, true))).toEqual([]);
  const beside = (letter: string[]) => lit(letter, true).with(AREA.h - 1, [false, false, false]);
  expect(mismatches(beside(OURS), beside(OURS.map((row) => `${row.slice(0, 1)}..`)))).toHaveLength(1);
});

test('a letter a row lower, or on the other ground, is not', () => {
  expect(mismatches(lit(OURS, false), lit(FIRMWARE, false, 1))).toHaveLength(1);
  expect(mismatches(lit(OURS, false), lit(FIRMWARE, true))).toHaveLength(1);
});

/** "NO" in a key cap, in the two fonts: dense letters over the two lit rows of the cap's lower edge, on a dark ground that shows in the columns beside the box. */
const CAP_OURS = ['##...#.', '#.#.#.#', '#.#.#.#', '#.#.#.#', '#.#..#.'];
const CAP_FIRMWARE = ['##..###', '#.#.#.#', '#.#.#.#', '#.#.#.#', '#.#.###'];

test('dense letters over a line are lit letters on a dark ground', () => {
  const cap = (letters: string[]) =>
    ['.......', ...letters, '#######', '#######'].map((row) => [false, ...[...row].map((p) => p === '#'), false]);
  const box = { x: 1, y: 0, w: 7, h: 8 };
  const area = { x: 0, y: 0, w: 9, h: 8 };
  const of = (golden: string[], device: string[]) =>
    mismatchesOf(
      compareToGolden(
        { width: area.w, height: area.h, pixels: Uint8Array.from(cap(golden).flat(), (on) => (on ? 255 : 0)) },
        frameOf(cap(device)),
        area,
        [[box]],
      ),
    );
  expect(of(CAP_OURS, CAP_FIRMWARE)).toEqual([]);
  // the line does not hide a text of another width
  expect(
    of(
      CAP_OURS,
      CAP_OURS.map((row) => `${row.slice(0, 6)}.`),
    ),
  ).toHaveLength(1);
});
