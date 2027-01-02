import { expect, test } from 'vitest';
import { buildProfile, sharcPart } from '../src/profile/profile-artifact.ts';
import { createTargetCaptures } from '../src/profile/target-captures.ts';

/** A profile as the recorder and `wb profile record` build it. */
const profile = (blocks: number) =>
  buildProfile({
    run: { id: 'emu-1' },
    sharc: sharcPart({
      clock: {},
      raw: [],
      blocks,
      icount: 0,
      idle_skipped: 0,
      counted: { fast: 0, block: 0, interpreted: 0 },
      host: { cpu_ns: 0, cycles: null, insns: null },
    }),
  });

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
