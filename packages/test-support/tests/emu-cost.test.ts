import { describe, expect, test } from 'vitest';
import { costBetween, sampleOf } from '../src/test-events/emu-cost.ts';

// fast and block are the share of `instructions` run by the fast tier and by any block (the rest was interpreted).
const status = (audio_s: unknown, instructions: unknown, dsp_core: unknown = 'core-a', fast = 0, block = 0) => ({
  audio: { dsp_tiers: { audio_s, instructions, fast_tier: fast, block_instructions: block }, dsp_core },
});

describe('emulator cost between two reads', () => {
  test('is the difference of the counters', () => {
    const a = sampleOf(status(2, 1000, 'core-a', 100, 600));
    const b = sampleOf(status(3.5, 4000, 'core-a', 400, 3000));
    expect(a && b && costBetween(a, b)).toEqual({
      audioS: 1.5,
      dspInsns: 3000,
      tiers: { fast: 300, aot: 2100, interp: 600 },
      core: 'core-a',
    });
  });

  test('is absent when the worker restarted or the core changed', () => {
    const a = sampleOf(status(5, 9000))!;
    expect(costBetween(a, sampleOf(status(1, 100))!)).toBeUndefined();
    expect(costBetween(a, sampleOf(status(6, 9500, 'core-b'))!)).toBeUndefined();
  });

  test('is absent without a SHARC worker', () => {
    expect(sampleOf({ audio: null })).toBeUndefined();
    expect(sampleOf({ audio: { dsp_tiers: null, dsp_core: null } })).toBeUndefined();
    expect(sampleOf(status(1, 'x'))).toBeUndefined();
  });
});
