import { describe, expect, it } from 'vitest';
import { BLOCK, events, midiBytes, PER_MS, triggerBlocks } from '../stock-reference/timing.ts';
import { atEnds, followers, halfwords, positions } from '../stock-reference/value.ts';

/** One second: 1500 blocks of 2/3 ms. */
const course = { blocks: 1500, turns: [{ ms: 100, detents: 8 }], midi: [] };

describe('the events of a take', () => {
  it('holds one note to after the course and turns in between', () => {
    expect(events({ course, struck: false, trig: 7, encoder: 3 })).toEqual([
      { at_instr: PER_MS, button: 7, down: true },
      { at_instr: 101 * PER_MS, turn: 3, detents: 8 },
      { at_instr: 1020 * PER_MS, button: 7, down: false },
    ]);
    expect(triggerBlocks(course, false)).toEqual([Math.floor(PER_MS / BLOCK)]);
  });

  it('sends a control change where the value changes and idles elsewhere', () => {
    expect(midiBytes({ ...course, midi: [5, null] }, 74)).toEqual([0xb0, 74, 5, 0xfe, 0xfe, 0xfe]);
  });

  it('strikes a note every 250 ms and releases it before the next', () => {
    const keys = events({ course, struck: true, trig: 7 });
    expect(keys.map((e) => e.at_instr / PER_MS)).toEqual([1, 201, 251, 451, 501, 701, 751, 951]);
    expect(triggerBlocks(course, true)).toEqual([1, 376, 751, 1126]);
  });
});

describe('the value of a knob in memory', () => {
  const words = (first: number, second: number) => halfwords(0x100, [(first << 16) | second]);

  it('is a halfword that rose with a turn up and fell with a turn down', () => {
    // 0x102 follows the knob; 0x100 only counts up
    expect(followers(words(1, 50), words(2, 80), words(3, 20))).toEqual([0x102]);
    expect(followers(words(1, 50), words(2, 50), words(3, 50))).toEqual([]);
  });

  it('is the candidate that holds its ends where the knob has them, not a counter', () => {
    // at the top and the bottom of the knob 0x100 has gone on counting and 0x102 holds 127 and 0
    const found = atEnds([0x100, 0x102], words(9, 127), words(12, 0), words(2, 80));
    expect(found).toEqual({ at: 0x102, lo: 0, hi: 127 });
  });

  it('reads as positions over the range of the knob', () => {
    const value = { at: 0x102, lo: 100, hi: 300 };
    expect(
      positions(
        [100, 200, 300, 400, 0].map((v) => 0xffff_0000 + v),
        value,
      ),
    ).toEqual([0, 0.5, 1, 1, 0]);
  });
});
