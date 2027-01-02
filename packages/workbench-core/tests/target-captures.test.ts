import { expect, test } from 'vitest';
import { createTargetCaptures } from '../src/profile/target-captures.ts';

const profile = (blocks: number) => ({ sharc: { metrics: [{ name: 'sharc.blocks', value: blocks }] } });

test('the last capture of the sound chip is kept for each target', () => {
  let time = 0;
  const captures = createTargetCaptures(() => (time += 1));
  const emulator = { kind: 'emulator' } as const;
  captures.keep(emulator, profile(10));
  captures.keep(emulator, profile(20));
  // a recording without DSP blocks does not replace it
  captures.keep(emulator, profile(0));
  captures.keep(emulator, {});
  expect(captures.last(emulator)).toEqual({ profile: profile(20), takenAt: 2 });
  expect(captures.last({ kind: 'midi', port: 'one' })).toBeUndefined();
});
