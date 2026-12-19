// The host contract of the panel wait helpers (`tests/regression/runtime/panel-waits.ts`): the frame that holds still, over a fake session, a
// fake panel and a stepped clock. The reasons and the view-change wait are plain data. The real screens are left to the basic device check (the file is a hub, docs/TESTING.md "Hub files").
import { expect, test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import { stableFrameHash, type Rt } from './panel-waits.ts';

/** A clock that moves 100 ms on every pause and counts the readings. */
const steppedClock = (): Clock => {
  let at = 0;
  return {
    now: async () => at,
    pause: async (ms) => {
      at += ms;
    },
    pauseEmulated: async (ms) => {
      at += ms;
    },
    pollMs: 100,
  };
};

const hashes = (...list: string[]) => {
  let n = 0;
  return { frameHash: async () => list[Math.min(n++, list.length - 1)] ?? '' };
};

test('the frame hash is the one read twice in a row, 100 ms of emulated time apart', async () => {
  const rt = { session: hashes('a', 'b', 'b', 'c'), clock: steppedClock() } as unknown as Rt;
  expect(await stableFrameHash(rt)).toBe('b');
});

test('a screen that never holds still fails with the reason of the wait', async () => {
  let n = 0;
  const rt = { session: { frameHash: async () => `h${n++}` }, clock: steppedClock() } as unknown as Rt;
  await expect(stableFrameHash(rt)).rejects.toThrow(/the frame holds still for 100 ms of emulated time/);
});

test('a loaded host that moved the emulator less than 100 ms between two equal reads does not show a still screen', async () => {
  // a free-running emulator: each wall pause of the poll moves emulated time by only 30 ms
  let at = 0;
  const slow: Clock = { ...steppedClock(), now: async () => at, pause: async () => void (at += 30) };
  const reads: number[] = [];
  const rt = {
    session: {
      frameHash: async () => {
        reads.push(at);
        return reads.length === 1 ? 'redrawing' : 'drawn';
      },
    },
    clock: slow,
  } as unknown as Rt;
  expect(await stableFrameHash(rt)).toBe('drawn');
  // 'drawn' was first read at 30 ms; it holds still once 100 ms of emulated time have passed since then (read at 150 ms)
  expect(reads).toEqual([0, 30, 60, 90, 120, 150]);
});
