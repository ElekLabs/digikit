import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { peakBetween, stereoOnset, toneAmplitude } from '@digi/signal';
import { encoder, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import type { PatchedSession } from '@digi/regression/test-runtime.ts';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';

// DT2 1.17: freesample plays the sample its track's own sample slot selects (knob D of the stock SRC page), from the project's pool
// (docs/plans/stock-slot-tracks.md). The samples service publishes each track's slot into the stock-slot table of core/dsp-voice; the machine
// reads its track's entry.
//
// 1. A 440 Hz file is loaded into the slot track 1 points at (a bank A slot), track 1 plays freesample: a note sounds at 440 Hz.
// 2. A 660 Hz file is loaded into B001 (slot id 0x81); knob D turns to A127, RIGHT moves to bank B, knob D turns back to B001: the word reads 0x81 and the note sounds at 660 Hz, no 440 Hz.
//
// Slot loads use the fixture module test/stock-pool (the stock loader on the sample loader worker), as stock-pool-borrow.test.ts does.

const RATE = 48000;
const FOLDER = 'stockslot';
const AUDIBLE = 0.006; // a 14000/32768 sine after the stock one-shot gain (0.4045) is about 0.031
/** The live kit's pointer and the Sound layout ([fx] of devices/digitakt-ii.toml), and Sound word 28, the sample slot. */
const KIT_PTR = 0x80004704;
const SOUND_OFF = 0x34;
const SOUND_STRIDE = 0x450;
const SLOT_WORD_AT = 0x14 + 2 * 28;
/** Row of the first run-time machine in the machine list, after the stock rows (finding 33). */
const DYNAMIC_ROW = 7;
const B001 = 0x81;

function wav(seconds: number, hz: number): Uint8Array {
  const frames = Math.round(seconds * RATE);
  const pcm = Buffer.alloc(frames * 2);
  for (let n = 0; n < frames; n++) pcm.writeInt16LE(Math.round(14000 * Math.sin((2 * Math.PI * hz * n) / RATE)), n * 2);
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

interface Capture {
  l: Float32Array;
  r: Float32Array;
  pressedAt: number;
}

function readCapture(file: string): Omit<Capture, 'pressedAt'> {
  const w = readFileSync(file);
  expect(w.readUInt16LE(20), 'IEEE float').toBe(3);
  const frames = Math.floor((w.length - 44) / 8);
  const l = new Float32Array(frames);
  const r = new Float32Array(frames);
  for (let i = 0; i < frames; i++) {
    l[i] = w.readFloatLE(44 + i * 8);
    r[i] = w.readFloatLE(44 + i * 8 + 4);
  }
  return { l, r };
}

/** A note on TRIG 1 held for `seconds` of PCM, after 0.3 s of silence. */
async function captureNote({ session }: Pick<PatchedSession, 'session'>, file: string, seconds: number): Promise<Capture> {
  const report = async () => (await session.client.call('pcm.tap', { action: 'report' })) as { samples: number; window_rms: number[] };
  await session.client.call('pcm.tap', { action: 'start' });
  await session.client.call('pcm.tap', { action: 'capture', path: file });
  const base = (await report()).samples;
  const clock = async () => Math.floor(((await report()).samples - base) / 2);
  let pressedAt = 0;
  try {
    await expectPollEmulated(
      session,
      async () => {
        const w = (await report()).window_rms;
        return w.length >= 3 && w.slice(-3).every((v) => v < 1e-4);
      },
      (value) => expect(value).toBe(true),
      { emulatedMs: 180000, intervalMs: 200 },
    );
    pressedAt = await clock();
    await session.client.inputButton(session.key('TRIG 1'), true);
    try {
      await expectPollEmulated(session, clock, (value) => expect(value).toBeGreaterThanOrEqual(pressedAt + seconds * RATE), {
        emulatedMs: 120000,
        intervalMs: 100,
      });
    } finally {
      await session.client.inputButton(session.key('TRIG 1'), false);
    }
  } finally {
    await session.client.call('pcm.tap', { action: 'capture_stop' });
  }
  return { ...readCapture(file), pressedAt };
}

/** The amplitude of `hz` in the louder channel, over 0.1 .. 0.6 s after the onset. */
function toneAfterOnset(c: Capture, hz: number): { onset: number; amp: number; peak: number } {
  const onset = stereoOnset(c.l, c.r, 0.01, c.pressedAt);
  if (onset < 0) return { onset, amp: 0, peak: Math.max(peakBetween(c.l, c.pressedAt, c.l.length), peakBetween(c.r, c.pressedAt, c.r.length)) };
  const [from, to] = [onset + RATE / 10, onset + (6 * RATE) / 10];
  return {
    onset,
    amp: Math.max(toneAmplitude(c.l, hz, from, to, RATE), toneAmplitude(c.r, hz, from, to, RATE)),
    peak: Math.max(peakBetween(c.l, from, to), peakBetween(c.r, from, to)),
  };
}

runtimeTests(
  'freesample plays the sample of its track’s sample slot (knob D), in bank A and bank B',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'freesample-stock-slot');
    const mem = memory(session);
    const ui = panelKeys(runtime);
    await installWithDebug(runtime, 'alexdorfler/freesample', 'test/stock-pool');
    const events = await runtime.listen({ fromBoot: true });
    // the samples service names the stock-slot table once it is bound (POOL_STOCK, track 0xff: why 1, the DSP byte addresses of `_dv_strk_rec` and `_dv_strk_ctl`)
    const bound = await events.until('POOL_STOCK', (e) => e.args[0] === 0xff, { withinMs: 60_000 });
    expect(bound.args[1], `the stock-slot table is bound (${events.seen()})`).toBe(1);
    const strkRec = bound.args[2]! >>> 0;
    /** Track `track`'s entry of the table in the DSP: ready, token, frames, rate, channels, fmt, base_l, base_r. */
    async function entry(track: number): Promise<number[]> {
      const r = (await session.client.call('dsp.peek', { addr: strkRec + 32 * track, len: 32 })) as { hex: string };
      const b = Buffer.from(r.hex, 'hex');
      return Array.from({ length: 8 }, (_, i) => b.readUInt32LE(4 * i));
    }
    /** The service has published track `track`'s entry for a sample of `frames` frames (the DSP shows ready 1 and the length). */
    async function published(track: number, frames: number): Promise<void> {
      let last: number[] = [];
      try {
        await expectPollEmulated(
          session,
          async () => {
            last = await entry(track);
            return last[0] === 1 && last[2] === frames;
          },
          (value) => expect(value, `track ${track + 1}'s stock entry`).toBe(true),
          { emulatedMs: 20_000, intervalMs: 200 },
        );
      } finally {
        record(artifacts, `stock-entry-${track}-${frames}`, { rec: strkRec, entry: last.map((w) => `0x${(w >>> 0).toString(16)}`) });
      }
    }

    // two files on the card
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    for (const [name, hz] of [['a.wav', 440], ['b.wav', 660]] as const) {
      const file = prepareUpload(sample, name, wav(2, hz));
      await backend.put(FOLDER, file);
      expect((await backend.verify(FOLDER, file)).ok, `${name} verifies on the card`).toBe(true);
    }

    // the stock loader through test/stock-pool: mode 1 queues it on the sample loader worker
    async function loadSlot(slot: number, name: string): Promise<string> {
      const tried: { path: string; state: Buffer }[] = [];
      for (const candidate of [`/${FOLDER}/${name}`, `${FOLDER}/${name}`, `/${FOLDER}/${name}.wav`, `/+Drive/${FOLDER}/${name}`]) {
        const body = Buffer.alloc(5);
        body[0] = 1;
        body.writeUInt32BE(slot, 1);
        const req = await dk.request(0x38, Buffer.concat([body, Buffer.from([0]), Buffer.from(`${candidate}\0`)]));
        expect(req.status, 'stock-pool load request').toBe(0);
        let status = Buffer.alloc(0);
        await expectPollEmulated(
          session,
          async () => {
            status = Buffer.from((await dk.request(0x39, Buffer.alloc(0))).body);
            return status.readUInt32BE(0);
          },
          (value) => expect(value).toBe(2),
          { emulatedMs: 30000, intervalMs: 50 },
        );
        tried.push({ path: candidate, state: status });
        if (status.readInt32BE(8) === 0) {
          expect(status.readInt32BE(4), `the loader takes ${candidate} into slot 0x${slot.toString(16)}`).toBe(0);
          return candidate;
        }
      }
      throw new Error(`no path opened: ${JSON.stringify(tried.map((t) => t.path))}`);
    }

    async function slotWord(track: number): Promise<number> {
      const kit = (await mem.cf(KIT_PTR)) >>> 0;
      const at = kit + SOUND_OFF + SOUND_STRIDE * track + SLOT_WORD_AT;
      const w = (await mem.cf(at & ~3)) >>> 0;
      return (at & 3) === 0 ? w >>> 16 : w & 0xffff;
    }

    // track 1 plays freesample: FUNC + SRC, the first run-time machine
    await ui.tap('NO');
    await session.client.inputButton(session.key('FUNC'), true);
    try {
      await ui.settle(5);
      await ui.tap('SRC');
    } finally {
      await session.client.inputButton(session.key('FUNC'), false);
    }
    await ui.settle(205);
    for (let i = 0; i < 16; i++) await ui.tap('UP');
    for (let i = 0; i < DYNAMIC_ROW; i++) await ui.tap('DOWN');
    await ui.tap('YES', 300);
    await ui.tap('YES', 300);
    record(artifacts, 'machine-page', await session.client.framebufferGet({ hash: true, data: true }));

    // 1: bank A
    let slotA = await slotWord(0);
    if ((slotA & 0x7f) === 0) {
      await bounded(() => session.client.inputTurn(encoder('ENC D'), 1));
      await ui.settle(300);
      slotA = await slotWord(0);
    }
    expect(slotA & 0x7f, `track 1 points at a slot (word 28 = 0x${slotA.toString(16)})`).not.toBe(0);
    await loadSlot(slotA, 'a');
    await published(0, 2 * RATE);
    const a = toneAfterOnset(await captureNote(runtime, path.join(artifacts, 'bank-a.wav'), 1), 440);
    record(artifacts, 'bank-a', { slot: slotA, ...a, entry: await entry(0) });
    expect(a.onset, `a note sounds from slot 0x${slotA.toString(16)} (${JSON.stringify(a)})`).toBeGreaterThanOrEqual(0);
    expect(a.amp, `440 Hz plays (${JSON.stringify(a)})`).toBeGreaterThan(AUDIBLE);
    await session.expectNoFault('bank A note');

    // 2: bank B, B001
    await loadSlot(B001, 'b');
    let word = await slotWord(0);
    // bank B as on the instrument: knob D turns to the end of bank A (A127), the RIGHT key moves to bank B,
    // then knob D picks B001. The stock knob accelerates: coarse turns far away, small ones near the target.
    const walk: number[] = [word];
    const turnTo = async (target: number) => {
      for (let guard = 0; word !== target && guard < 120; guard++) {
        const left = target - word;
        const n = Math.sign(left) * (Math.abs(left) > 8 ? 64 : Math.abs(left) > 2 ? 12 : 4);
        await bounded(() => session.client.inputTurn(encoder('ENC D'), n));
        await ui.settle(100);
        word = await slotWord(0);
        walk.push(word);
      }
    };
    await turnTo(0x7f);
    await session.client.inputButton(session.key('RIGHT'), true);
    await ui.settle(50);
    await session.client.inputButton(session.key('RIGHT'), false);
    await ui.settle(200);
    word = await slotWord(0);
    walk.push(-1, word);
    await turnTo(B001);
    record(artifacts, 'knob-d-walk', { walk });
    record(artifacts, 'slot-page', await session.client.framebufferGet({ hash: true, data: true }));
    expect(word, `knob D reaches B001: word 28 = 0x${word.toString(16)}`).toBe(B001);
    await published(0, 2 * RATE);
    const c = await captureNote(runtime, path.join(artifacts, 'bank-b.wav'), 1);
    const b = toneAfterOnset(c, 660);
    const stale = toneAfterOnset(c, 440);
    record(artifacts, 'bank-b', { slot: word, b, stale });
    expect(b.amp, `660 Hz plays from B001 (${JSON.stringify(b)})`).toBeGreaterThan(AUDIBLE);
    expect(stale.amp, `the bank A sample does not play any more (${JSON.stringify(stale)})`).toBeLessThan(b.amp * 0.1);
    await session.expectNoFault('bank B note');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
