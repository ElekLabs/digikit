// The host contract of the panel wait helpers (`tests/regression/runtime/panel-waits.ts`): the frame that holds still and the SRC list pick, over a fake session, a
// fake panel and a stepped clock. The reasons and the view-change wait are plain data. The real screens are left to the device check of the
// `panel-waits` group (docs/TESTING.md "Helper contracts").
import { expect, test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import { pickSine, stableFrameHash, type Rt } from '../runtime/panel-waits.ts';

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

const panel = (device: string) => {
  const events: string[] = [];
  const rt = {
    session: { options: { device } },
    ui: {
      tap: async (key: string, o: { held?: string }) =>
        void events.push(o.held ? `tap ${key} held ${o.held}` : `tap ${key}`),
      wait: async (o: { ms: number }) => void events.push(`wait ${o.ms}`),
    },
  } as unknown as Rt;
  return { rt, events };
};

test('the SRC list pick opens the list with FUNC held, steps DOWN to the position of the device and takes it with two YES', async () => {
  const dn2 = panel('dn2');
  await pickSine(dn2.rt);
  expect(dn2.events.slice(0, 2)).toEqual(['tap SRC held FUNC', 'wait 200']);
  expect(dn2.events.filter((e) => e === 'tap DOWN')).toHaveLength(5);
  expect(dn2.events.filter((e) => e === 'tap UP')).toHaveLength(0);
  expect(dn2.events.slice(-4)).toEqual(['tap YES', 'wait 300', 'tap YES', 'wait 300']);
  const dt2 = panel('dt2');
  await pickSine(dt2.rt);
  expect(dt2.events.filter((e) => e === 'tap DOWN')).toHaveLength(7);
});

test('the list pick starts from the top after `ups` UP presses and takes a numeric override', async () => {
  const p = panel('dn2');
  await pickSine(p.rt, 2, 3);
  const taps = p.events.filter((e) => e.startsWith('tap'));
  expect(taps).toEqual([
    'tap SRC held FUNC',
    'tap UP',
    'tap UP',
    'tap UP',
    'tap DOWN',
    'tap DOWN',
    'tap YES',
    'tap YES',
  ]);
});

test('the list pick refuses a hint that is no list position', async () => {
  await expect(pickSine(panel('dn2').rt, -1)).rejects.toThrow(/nonnegative list position/);
  await expect(pickSine(panel('dn2').rt, 1.5)).rejects.toThrow(/nonnegative list position/);
});
