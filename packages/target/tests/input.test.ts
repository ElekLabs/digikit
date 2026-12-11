import assert from 'node:assert/strict';
import { test } from 'vitest';
import type { Clock } from '@digi/dk-session';
import { Input } from '../src/index.ts';

const IPM = 1000;
const keys = {
  button: (key: string | number) => (typeof key === 'number' ? key : key.length),
  encoder: (key: string | number) => (typeof key === 'number' ? key : key.charCodeAt(key.length - 1) - 64),
};

function manualClock(): Clock & { at: number } {
  const clock = {
    at: 0,
    async now() {
      return clock.at;
    },
    async pause(ms: number) {
      clock.at += ms;
    },
  };
  return clock;
}

function fakePanel(clock: { at: number }, failTap = false) {
  const calls: unknown[][] = [];
  const port = {
    inputButton: async (code: number, down: boolean) => void calls.push(['button', code, down]),
    inputTurn: async (enc: number, detents: number) => void calls.push(['turn', enc, detents]),
    inputTap: async (code: number, hold: number) => {
      calls.push(['tap', code, hold]);
      if (failTap) throw new Error('rejected');
      return { release_at: (clock.at + 300) * IPM };
    },
  };
  return { port, calls };
}

test('panel tap returns after the release in emulated time', async () => {
  const clock = manualClock();
  const { port, calls } = fakePanel(clock);
  await Input.panel(port, clock, keys, { instrPerMs: IPM }).tap('YES', 300);
  assert.deepEqual(calls, [['tap', 3, 300 * IPM]]);
  assert.ok(clock.at >= 300, `waited to ${clock.at}`);
});

test('panel tap releases the key when the press fails', async () => {
  const clock = manualClock();
  const { port, calls } = fakePanel(clock, true);
  await assert.rejects(Input.panel(port, clock, keys, { instrPerMs: IPM }).tap('YES', 300), /rejected/);
  assert.deepEqual(calls.at(-1), ['button', 3, false]);
});

test('panel maps button and turn to the daemon', async () => {
  const clock = manualClock();
  const { port, calls } = fakePanel(clock);
  const input = Input.panel(port, clock, keys, { instrPerMs: IPM });
  await input.button('NO', true);
  await input.turn('ENC B', 2);
  assert.deepEqual(calls, [['button', 2, true], ['turn', 2, 2]]);
});

function fakeRemote() {
  const calls: unknown[][] = [];
  const session = {
    remoteKey: async (code: number, down: boolean, quick?: unknown) => void calls.push(['key', code, down, quick]),
    remoteTurnOnce: async (enc: number, delta: number, quick?: unknown) => {
      calls.push(['turn', enc, delta, quick]);
      return delta;
    },
  };
  return { session, calls };
}

test('remote maps tap and turn, and releases after a failed hold', async () => {
  const clock = manualClock();
  const { session, calls } = fakeRemote();
  const input = Input.remote(session, clock, keys);
  await input.tap('NO', 60);
  await input.turn('ENC B', 3);
  assert.deepEqual(calls, [['key', 2, true, undefined], ['key', 2, false, undefined], ['turn', 2, 3, undefined]]);
  clock.pause = async () => {
    throw new Error('stuck');
  };
  calls.length = 0;
  await assert.rejects(input.tap('NO', 60), /stuck/);
  assert.deepEqual(calls.at(-1), ['key', 2, false, undefined]);
});

test('remote forwards signal and ms to the press and sends the release plain, also after an abort', async () => {
  const clock = manualClock();
  const calls: unknown[][] = [];
  const controller = new AbortController();
  const session = {
    remoteKey: async (code: number, down: boolean, quick?: { signal: AbortSignal }) => {
      calls.push(['key', code, down, quick?.signal === controller.signal]);
      if (down) throw new Error('aborted');
    },
    remoteTurnOnce: async () => 0,
  };
  const input = Input.remote(session, clock, keys);
  await assert.rejects(input.tap('NO', 60, { signal: controller.signal, ms: 2000 }), /aborted/);
  assert.deepEqual(calls, [['key', 2, true, true], ['key', 2, false, false]]);
});
