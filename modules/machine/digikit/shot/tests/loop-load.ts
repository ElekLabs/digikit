import fs from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { peakBetween } from '@digi/signal';
import { knobIndex, soundObjectAddress } from '@digi/regression/runtime/machine-list.ts';
import { repoRoot } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { expect } from 'vitest';
import { AUDIBLE, RATE, allFinite, captureNote, trackApi, until } from './shot-support.ts';

/** PLAY FWD.L with LOOP, then the raw PLAY, LOOP (the middle) and XFD (all of it): after the first pass every block of a note is in the fade. */
export const LOOP_WORDS = { play: 0x0700, loop: 0x4000, xfd: 0x7f00 } as const;

/** Writes a loop in the fade into the sound of `track`, at the given sound words. */
export async function writeLoop(rt: TestRuntime, device: Parameters<typeof knobIndex>[0], track: number, at: { play: number; loop: number; xfd: number }) {
  const object = await soundObjectAddress(rt, device, track);
  for (const name of ['play', 'loop', 'xfd'] as const)
    await rt.session.client.call('mem.cf.write', { addr: object + 0x14 + 2 * at[name], hex: LOOP_WORDS[name].toString(16).padStart(4, '0') });
}

/** Captures the SHOT and stock notes of a run of this test, and checks the health of the session after each. The sample of the card is one second long. */
export async function loopLoad(rt: TestRuntime, device: string) {
  const { session } = rt;
  const artifacts = path.join(repoRoot(), 'out/shot-loop/load', device);
  fs.mkdirSync(artifacts, { recursive: true });
  const health = async () => (await session.client.status()) as unknown as { heartbeat: { stall_count: number }; cf: { error?: unknown }; audio?: { halted?: unknown } };
  const faults = (await session.faults()).length;
  const stalls = (await health()).heartbeat.stall_count;
  return {
    /** The level (RMS of its first 0.6 s) of the track `track` alone on its own key: a free running oscillator moves the peak with the time of the press. */
    async alone(name: string, track: number) {
      const cap = await captureNote(rt, path.join(artifacts, `${name}.wav`), async (clock) => until(clock, (await clock()) + 0.8 * RATE), `TRIG ${track}`);
      const from = cap.pressedAt!;
      const rms = (x: Float32Array) => Math.sqrt(x.subarray(from, from + 0.6 * RATE).reduce((sum, v) => sum + v * v, 0) / (0.6 * RATE));
      const level = Math.max(rms(cap.l), rms(cap.r));
      console.info(`${name}: level ${level}`);
      return level;
    },
    /** Holds the keys of tracks 1 to `count` past the end of the sample, so what sounds then is the loop; `during` runs while all are in it. */
    async together(name: string, count: number, during: () => Promise<void> = async () => {}) {
      const others = Array.from({ length: count - 1 }, (_, i) => `TRIG ${i + 2}`);
      const cap = await captureNote(rt, path.join(artifacts, `${name}.wav`), async (clock) => {
        for (const key of others) await session.client.inputButton(session.key(key), true);
        try {
          await until(clock, (await clock()) + 1.6 * RATE);
          await during();
          await until(clock, (await clock()) + 0.2 * RATE);
        } finally {
          for (const key of others) await session.client.inputButton(session.key(key), false);
        }
      });
      const from = cap.pressedAt!;
      expect(allFinite(cap.l) && allFinite(cap.r), `${name}: finite`).toBe(true);
      expect(peakBetween(cap.l, from + 1.4 * RATE, from + 1.7 * RATE), `${name}: the loop sounds`).toBeGreaterThan(AUDIBLE);
      expect((await session.faults()).slice(faults), `${name}: no fault`).toEqual([]);
      const st = await health();
      expect([st.heartbeat.stall_count, st.cf.error ?? null, st.audio?.halted ?? null], `${name}: no stall, error or halt`).toEqual([stalls, null, null]);
    },
  };
}

/** The stock track is heard, and at the same level beside the SHOT tracks as before them. */
export function expectSameStock(before: number, beside: number) {
  expect(before, 'the stock track is audible').toBeGreaterThan(AUDIBLE);
  expect(Math.abs(beside / before - 1), 'the stock track sounds as before beside the SHOT tracks').toBeLessThan(0.02);
}

/** On a device whose samples are the stock +Drive: puts `wav` there and into entry 0 of the stock pool, which SHOT's SMP plays. */
export async function loadStockSample(rt: TestRuntime, wav: Uint8Array) {
  const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
  const backend = openSamples('stock-rpc', { session: rt.dk, hashOf: (data) => sample.hash(data) });
  await backend.mkdir('loopload');
  const { select, settle } = trackApi(rt);
  await backend.put('loopload', prepareUpload(sample, 'a.wav', wav));
  expect(await select('/loopload/a', 0)).toBe(0);
  expect((await settle(0)).state).toBe(3);
}
