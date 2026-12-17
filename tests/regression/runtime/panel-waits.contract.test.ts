// The host contract of the panel wait helpers (`tests/regression/runtime/panel-waits.ts`): the frame that holds still and the SRC list pick, over a fake session, a
// fake panel and a stepped clock. The reasons and the view-change wait are plain data. The real screens are left to the basic device check (the file is a hub, docs/TESTING.md "Hub files").
import { expect, test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import { machineChooserFacts, type Device } from '@digi/test-support';
import { pickSine, stableFrameHash, type Rt } from './panel-waits.ts';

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

/** A machine chooser the keys move: the view object at `VIEW`, its cursor and confirm words where the device file says, a list that opens on row `open` and skips no row. */
const VIEW = 0x1000;
const MAIN = 0x2000;
const panel = (device: Device, open = 0) => {
  const facts = machineChooserFacts(device)!;
  const events: string[] = [];
  let cursor = open;
  let confirm = 0;
  let shown = true;
  const rt = {
    session: {
      options: { device },
      client: {
        memPeek: async (at: number) =>
          at === VIEW + facts.cursorOff ? cursor : at === VIEW + facts.confirmOff ? confirm : 0,
      },
    },
    ui: {
      // the fake takes the key at once: the waits of the real `tap` end on the states these words give
      tap: async (key: string, o: { held?: string }) => {
        events.push(o.held ? `tap ${key} held ${o.held}` : `tap ${key}`);
        if (key === 'DOWN') cursor++;
        else if (key === 'UP') cursor = Math.max(0, cursor - 1);
        else if (key === 'YES') {
          if (cursor !== open && confirm === 0) confirm = 1;
          else shown = false;
        }
      },
      stack: async () => [{ view: shown ? VIEW : MAIN, vptr: 0, opaque: 0 }],
    },
  } as unknown as Rt;
  return { rt, events, cursor: () => cursor, shown: () => shown };
};

test('the SRC list pick opens the list with FUNC held, steps DOWN to the position of the device and takes it with two YES', async () => {
  const dn2 = panel('dn2');
  await pickSine(dn2.rt);
  expect(dn2.events[0]).toBe('tap SRC held FUNC');
  expect(dn2.events.filter((e) => e === 'tap DOWN')).toHaveLength(5);
  expect(dn2.events.filter((e) => e === 'tap UP')).toHaveLength(0);
  expect(dn2.events.slice(-2)).toEqual(['tap YES', 'tap YES']);
  expect(dn2.shown(), 'the second YES closed the list').toBe(false);
  const dt2 = panel('dt2');
  await pickSine(dt2.rt);
  expect(dt2.events.filter((e) => e === 'tap DOWN')).toHaveLength(7);
});

test('the list pick starts from the top when `ups` is given and takes a numeric override', async () => {
  const p = panel('dn2', 3);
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
  expect(p.cursor()).toBe(2);
});

test('the list pick refuses a hint that is no list position', async () => {
  await expect(pickSine(panel('dn2').rt, -1)).rejects.toThrow(/nonnegative list position/);
  await expect(pickSine(panel('dn2').rt, 1.5)).rejects.toThrow(/nonnegative list position/);
});
