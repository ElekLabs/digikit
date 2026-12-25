import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload, type Prepared } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { pollUntil, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { serviceSymbol } from '@digi/regression/runtime/service-symbols.ts';
import { RATE, captureNote, selectDynamicMachine, trackApi, trackRecord, until } from './shot-support.ts';
import { clickFrames, clicks, pcmWav, pulseWidth, ramp } from './shot-signals.ts';

// DT2 1.17: where our sample pool adapter (core/sample-pool, DT2) puts the PCM of a borrowed stock slot, against the stock DSP slot table.
// The firmware is the reference: for every file, the start of each plane, the frame count and the stereo flag of our handle are the entry
// the stock loader wrote for the slot (`dsp.voice.value.sample.slot_table`, 0x257810 + slot * 0x14: startL, startR, bytes per channel, rate,
// stereo). The bytes at our addresses are the file's first and last samples, and the voice that plays the file starts on its first frame.
// A sine cannot see a shift of the start: the signals here are a counter (every sample unique), click trains (known frames) and a stereo pair with
// different planes. Measured before the fix (finding 109, probe 10053bcd22): our start was 1024 bytes (512 frames) after the stock entry.

const POOL = { slotKey: 0x405b1368 };
const DSP_SLOTS = 0x257810;
const PCM_BASE = 0x8422b9c8;
const SLOT_TOP = 0x3ff;
const SLOT_LOW = 0x3c0;
const FOLDER = 'poolgeo';
const EDGE = 32; // samples compared at each end of each plane
const CLICK_GAP = 4800;
/** Click start frames of the left plane of the stereo file: one at the first frame, one at 100 (in block 3 of the voice), then spaced. */
const LEFT_CLICKS = [0, 100, 200, 400, 800, 1600, 4800, 9600, 14400, 19200];
/** The right plane of a stereo file clicks at its first frame too. */
const RIGHT_CLICKS = [0, 2400, 7200, 12000];
/** Frames of one block of the voice. */
const BLOCK = 32;
const MIN_APART = 64;
/** Frames from the key press to the first output frame of a note, with margin (the press goes through the sequencer; measured well below this). */
const OUTPUT_LATENCY_MAX = 9600;

interface Fixture {
  name: string;
  channels: 1 | 2;
  wav: Uint8Array;
  /** Click start frames per channel, when the file is a click train. */
  clicks?: number[][];
  /** Width in frames of each click of the train. */
  width?: number;
}

const at = (gap: number, n: number, first = 0) => Array.from({ length: n }, (_, i) => first + i * gap);
const MONO_CLICKS = [0, 100, ...at(CLICK_GAP, 4, CLICK_GAP)];
/** Each click file has its own frame count, so no two files have the same size and the slot lookup by file size is unique. */
function stereoClicks(name: string, width: number, frames: number): Fixture {
  return {
    name,
    channels: 2,
    wav: pcmWav(RATE, [clicks(frames, LEFT_CLICKS, width), clicks(frames, RIGHT_CLICKS, width)]),
    clicks: [LEFT_CLICKS, RIGHT_CLICKS],
    width,
  };
}
function monoClicks(name: string, width: number, frames: number): Fixture {
  return { name, channels: 1, wav: pcmWav(RATE, [clicks(frames, MONO_CLICKS, width)]), clicks: [MONO_CLICKS], width };
}

/** Click files in the order that matters: a note starts after another of the same or the other channel count (the pair gate of the voice is left by the note before). The first
 * and last files are mono, the middle two stereo; each name is its own file (the width differs) so no upload is shared. */
const CLICK_FIXTURES: Fixture[] = [
  monoClicks('mono-clicks', 16, 24000),
  stereoClicks('stereo-clicks', 16, 24000),
  stereoClicks('stereo-clicks-after-stereo', 15, 24001),
  monoClicks('mono-clicks-after-stereo', 15, 24001),
];

/** Sizes: the stock extent is the file's PCM bytes + 96 rounded up to 8192, so 4048 mono frames and 2022 to 2025 stereo frames sit at that boundary. */
const FIXTURES: Fixture[] = [
  { name: 'mono-ramp-4048', channels: 1, wav: pcmWav(RATE, [ramp(4048)]) },
  { name: 'mono-ramp-4049', channels: 1, wav: pcmWav(RATE, [ramp(4049)]) },
  { name: 'mono-short-37', channels: 1, wav: pcmWav(RATE, [ramp(37, 1000, 3)]) },
  { name: 'mono-44k1', channels: 1, wav: pcmWav(44100, [ramp(5000, -20000, 5)]) },
  { name: 'stereo-ramp-2023', channels: 2, wav: pcmWav(RATE, [ramp(2023), ramp(2023, 20000, -3)]) },
  { name: 'stereo-ramp-2025', channels: 2, wav: pcmWav(RATE, [ramp(2025), ramp(2025, 20000, -3)]) },
  { name: 'stereo-odd-1001', channels: 2, wav: pcmWav(RATE, [ramp(1001, 5, 11), ramp(1001, -5, -13)]) },
  ...CLICK_FIXTURES,
];

/** The samples of channel `c` of a native file (64-byte header, then big-endian interleaved PCM16). */
function filePlane(stored: Uint8Array, channels: number, c: number): Int16Array {
  const b = Buffer.from(stored.buffer, stored.byteOffset, stored.byteLength);
  const frames = Math.floor((b.readUInt32BE(4)) / (2 * channels));
  return Int16Array.from({ length: frames }, (_, n) => b.readInt16BE(64 + (n * channels + c) * 2));
}

runtimeTests(
  'borrowed DT2 slots start at their first frame: our geometry equals the stock slot table, and the voice plays from frame 0',
  async (runtime) => {
    const { session, dk } = runtime;
    const art = liveArtifacts(session, 'shot-pool-geometry');
    const api = trackApi(runtime);
    const mem = memory(session);
    await installWithDebug(runtime, 'digikit/shot', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, art);
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const prepared = new Map<string, Prepared>();
    for (const f of FIXTURES) {
      const p = prepareUpload(sample, `${f.name}.wav`, f.wav);
      await backend.put(FOLDER, p);
      expect((await backend.verify(FOLDER, p)).ok, `${f.name} verifies`).toBe(true);
      prepared.set(f.name, p);
    }
    const plan = await prepareRuntimePlan(session, art, ['_dv_params']);
    const recAt = await serviceSymbol({ session }, plan, 'samples', 'DKRT_SMP_RECORDS');

    /** The stock slot table entry of the one slot of ours that holds `fileBytes` bytes (key word 2 is the file size; a free slot's key word 0 is -1).
     * Every fixture has its own size: two matching slots are an error, not a pick. */
    async function stockEntry(fileBytes: number) {
      const found: number[] = [];
      for (let slot = SLOT_TOP; slot >= SLOT_LOW; slot--) {
        const key = await mem.words(POOL.slotKey + slot * 16, 4);
        if (key[0] !== 0xffffffff && key[2] === fileBytes) found.push(slot);
      }
      if (found.length !== 1) throw new Error(`${found.length} slots of ours hold a file of ${fileBytes} bytes: ${JSON.stringify(found)}`);
      const slot = found[0]!;
      const entry = await mem.dsp(DSP_SLOTS + slot * 0x14, 20);
      expect(entry.unknown, 'slot table bytes are known').toBe(0);
      const b = Buffer.from(entry.hex, 'hex');
      const w = Array.from({ length: 5 }, (_, i) => b.readUInt32LE(i * 4));
      return { slot, startL: w[0]!, startR: w[1]!, bytes: w[2]!, rate: w[3]!, stereo: w[4]! };
    }
    /** `count` PCM16 samples at a physical address, as the file's values (the DSP reads each halfword byte-swapped). */
    async function samplesAt(phys: number, count: number): Promise<number[]> {
      const raw = Buffer.from((await mem.dsp(phys >>> 0, count * 2)).hex, 'hex').swap16();
      expect(raw.length, `peek at 0x${phys.toString(16)}`).toBe(count * 2);
      return Array.from({ length: count }, (_, i) => raw.readInt16BE(i * 2));
    }
    const physOf = (nw32: number) => (0x80000000 + 4 * (nw32 - 0x10000000)) >>> 0;
    const log: Record<string, unknown> = {};

    for (const f of FIXTURES) {
      const p = prepared.get(f.name)!;
      expect(await api.select(`/${FOLDER}/${f.name}`, 0), `${f.name}: select`).toBe(0);
      // the track is ready (state 3) or has failed
      const ready = await pollUntil(runtime.clock, () => api.status(0), (st) => st.state === 3 || st.state < 0, {
        withinMs: 120_000,
        intervalMs: 20,
        message: () => `${f.name}: track 0 did not become ready`,
      });
      expect(ready.state, `${f.name}: ready`).toBe(3);
      const handle = await trackRecord(session, recAt, 0);
      const stock = await stockEntry(p.stored.length);
      const planes = Array.from({ length: f.channels }, (_, c) => filePlane(p.stored, f.channels, c));
      const frames = planes[0]!.length;
      const ours = { l: physOf(handle.baseL!), r: physOf(handle.baseR!), frames: handle.frames, channels: handle.channels };
      log[f.name] = { stock, ours: { ...ours, l: ours.l.toString(16), r: ours.r.toString(16) }, frames };
      record(art, 'geometry', log);

      // our geometry is the stock entry
      expect(handle.unknown, `${f.name}: record bytes are known`).toBe(0);
      expect(ours.l, `${f.name}: left start`).toBe(PCM_BASE + stock.startL);
      expect(ours.r, `${f.name}: right start`).toBe(PCM_BASE + stock.startR);
      expect(ours.frames, `${f.name}: frames`).toBe(stock.bytes / 2);
      expect(ours.frames, `${f.name}: frames of the file`).toBe(frames);
      expect(ours.channels, `${f.name}: channels`).toBe(stock.stereo ? 2 : 1);
      expect(ours.channels).toBe(f.channels);
      expect(stock.rate, `${f.name}: the stock rate`).toBe(RATE);
      if (f.channels === 1) expect(ours.r, `${f.name}: mono planes are one`).toBe(ours.l);

      // the first and last samples at our addresses are the file's
      const n = Math.min(EDGE, frames);
      for (const [c, base] of (f.channels === 2 ? [[0, ours.l], [1, ours.r]] : [[0, ours.l]]) as [number, number][]) {
        const plane = planes[c]!;
        expect(await samplesAt(base, n), `${f.name}: first ${n} samples of plane ${c}`).toEqual(Array.from(plane.subarray(0, n)));
        expect(await samplesAt(base + (frames - n) * 2, n), `${f.name}: last ${n} samples of plane ${c}`).toEqual(
          Array.from(plane.subarray(frames - n)),
        );
      }

      // the voice starts on the first frame: the clicks come out at the file's spacing, none lost at the start.
      // Open, not asserted: on main the left output loses the first 32-frame block of a note when the pair gate of the voice is already 1 (a fault of the DT2 dispatch, separate from
      // this fix), so a click in file frames 0 to 31 is not required on the left output. The right output is not affected: it must click at frame 0 and keep the spacing.
      if (f.clicks) {
        const clickFile = f.clicks;
        // end the capture once the frames of the last click have played: the press, the output latency, the last click and its width
        const lastFrame = Math.max(...clickFile.flat()) + f.width!;
        const clip = await captureNote(runtime, path.join(art, `${f.name}.wav`), async (clock) => {
          await until(clock, (await clock()) + OUTPUT_LATENCY_MAX + lastFrame);
        });
        const out = [clip.l, clip.r];
        const from = clip.pressedAt ?? 0;
        const seen = [0, 1].map((c) => {
          const x = out[c]!;
          let peak = 0;
          for (let i = from; i < x.length; i++) peak = Math.max(peak, Math.abs(x[i]!));
          return { peak, frames: clickFrames(x, peak / 2, MIN_APART, from) };
        });
        log[`${f.name}.clicks`] = seen.map((s) => ({ peak: s.peak, frames: s.frames.map((v) => v - from) }));
        record(art, 'geometry', log);
        // a mono file plays on both outputs
        const wantFor = (c: number) => clickFile[Math.min(c, clickFile.length - 1)]!;
        const tails: number[][] = [];
        [0, 1].forEach((c) => {
          const want = wantFor(c);
          // right: every click, the first at frame 0; left: the clicks from block 1 on
          const kept = c === 1 ? want : want.filter((v) => v >= BLOCK);
          const got = seen[c]!.frames.slice(seen[c]!.frames.length - kept.length);
          expect(seen[c]!.frames.length, `${f.name}: channel ${c} has no extra clicks ${JSON.stringify(log[`${f.name}.clicks`])}`).toBeLessThanOrEqual(want.length);
          expect(got.length, `${f.name}: channel ${c} has its clicks ${JSON.stringify(log[`${f.name}.clicks`])}`).toBe(kept.length);
          expect(
            got.map((v) => v - got[0]!),
            `${f.name}: channel ${c} clicks at the file's spacing ${JSON.stringify(log[`${f.name}.clicks`])}`,
          ).toEqual(kept.map((v) => v - kept[0]!));
          tails.push(got);
        });
        // The start is absolute: the right output's first click begins at file frame 0 and is `width` frames wide. A start k frames late cuts k frames off it. The reference is
        // the same capture: the later clicks of the file, which a late start does not touch. (The press time is not a reference: it only bounds the output latency.)
        const r = out[1]!;
        const rPeak = seen[1]!.peak;
        const widths = seen[1]!.frames.map((v) => pulseWidth(r, v, rPeak / 2));
        expect(widths[0], `${f.name}: the first right click is whole, ${f.width} frames (widths ${JSON.stringify(widths)})`).toBe(f.width);
        expect(new Set(widths.slice(1)), `${f.name}: the later right clicks are ${f.width} frames wide`).toEqual(new Set([f.width]));
        // both outputs click at the same frame (file frame 100 on both: the left click at frame 0 may be missing, so compare the one at 100)
        const at100 = (c: number) => tails[c]![tails[c]!.length - clickFile[Math.min(c, clickFile.length - 1)]!.filter((v) => v >= BLOCK).length]!;
        if (f.channels === 1) expect(at100(0) - at100(1), `${f.name}: both outputs click at file frame 100 together`).toBe(0);
        if (f.channels === 2) {
          // the planes stay in step: R's click at file frame 2400 comes 2400 - 100 frames after L's click at file frame 100
          const rAt = seen[1]!.frames[1]!;
          expect(rAt - at100(0), `${f.name}: the right clicks sit 2300 frames after the left`).toBe(2400 - 100);
        }
      }
    }
    await session.expectNoFault('geometry proof');
  },
  { dsp: 'sharc', devices: ['dt2'] },
);
