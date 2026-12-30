import { describe, expect, it } from 'vitest';
import { MOST_LATE_STEPS, Playback, type Position } from '../workbench/script-editor/playback';
import { FakeClock } from './page-support/fake-device';

/** A playback over passes of the given lengths, the last of which repeats. At 150 BPM a step takes 100 ms. */
function playing(lengths: number[], passes = Infinity) {
  const clock = new FakeClock();
  const taken: number[] = [];
  const seen: (Position | undefined)[] = [];
  let released = 0;
  const playback = new Playback(
    clock,
    {
      tempo: () => 150,
      take: (pass) => {
        if (pass >= passes) return undefined;
        taken.push(pass);
        return lengths[Math.min(pass, lengths.length - 1)];
      },
      release: () => released++,
    },
    (at) => seen.push(at),
  );
  playback.play();
  return { clock, playback, taken, seen, at: () => seen.at(-1), released: () => released };
}

describe('the playback', () => {
  it('moves one step in each step time and goes on to the next pass at the end of the track', async () => {
    const { clock, at, taken } = playing([3]);
    expect(at()).toEqual({ pass: 0, step: 0 });
    await clock.advance(99);
    expect(at()).toEqual({ pass: 0, step: 0 });
    await clock.advance(1);
    expect(at()).toEqual({ pass: 0, step: 1 });
    await clock.advance(200);
    expect(at()).toEqual({ pass: 1, step: 0 });
    expect(taken).toEqual([0, 1]);
  });

  it('gives each pass the length that the pass starts with', async () => {
    const { clock, at } = playing([2, 4]);
    await clock.advance(500);
    expect(at()).toEqual({ pass: 1, step: 3 });
    await clock.advance(100);
    expect(at()).toEqual({ pass: 2, step: 0 });
  });

  it('stops with no timer left, and starts again from the first pass', async () => {
    const { clock, playback, at, released } = playing([2]);
    await clock.advance(300);
    playback.stop();
    expect(at()).toBeUndefined();
    expect(released()).toBe(1);
    expect(clock.waiting).toBe(0);
    playback.play();
    expect(at()).toEqual({ pass: 0, step: 0 });
  });

  it('stops at the end of the last pass that there is', async () => {
    const { clock, at, released } = playing([2], 1);
    await clock.advance(200);
    expect(at()).toBeUndefined();
    expect(released()).toBe(1);
    expect(clock.waiting).toBe(0);
  });

  it('is at the step of the elapsed time after a late timer, with no run of fast timers', () => {
    const { clock, at, seen } = playing([4]);
    clock.sleep(1050);
    clock.next();
    expect(at()).toEqual({ pass: 2, step: 2 });
    expect(seen).toHaveLength(2);
    // the next step keeps the first beat grid
    clock.next();
    expect(clock.now()).toBe(1100);
    expect(at()).toEqual({ pass: 2, step: 3 });
  });

  it('goes on from its place after a long stop', () => {
    const { clock, at } = playing([4]);
    clock.sleep((MOST_LATE_STEPS + 100) * 100);
    clock.next();
    expect(at()).toEqual({ pass: 0, step: 1 });
  });
});
