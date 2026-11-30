import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/install.ts';
import { runtimeTests } from '@digi/regression/runtime/ready.ts';
import { RATE, type Capture, captureNote, peak, selectDynamicMachine, trackApi, until, sampOff } from './xfade-support.ts';

// jrs/xfade on the DT2 1.17 emulator: a pool entry plays from its first sample. A mono and a stereo file hold a loud 3 kHz burst in their
// first 2048 frames, then a quiet 500 Hz tone; XFADE plays each once (FWD). What only the firmware shows: the stock block the pool entry lands
// in and the plane base the runtime's record gives for it (core/sample-pool, finding 81: the stock packet pointers lie 0x400 before; without
// that lead mono and stereo entries played 512 frames late, docs/plans/machine-page-words.md section 6).
const FOLDER = 'xfadebase';
const BURST = 2048;

/** The file's frame n (the same on both channels). */
const frameValue = (n: number): number =>
  Math.round(n < BURST ? 14000 * Math.sin((2 * Math.PI * 3000 * n) / RATE) : 3000 * Math.sin((2 * Math.PI * 500 * n) / RATE));

function file(channels: number): Uint8Array {
  const frames = Math.round(0.4 * RATE);
  const pcm = Buffer.alloc(frames * channels * 2);
  for (let n = 0; n < frames; n++) {
    for (let c = 0; c < channels; c++) pcm.writeInt16LE(c ? -frameValue(n) : frameValue(n), (n * channels + c) * 2); // right: the left inverted
  }
  const h = Buffer.alloc(44);
  h.write('RIFF', 0);
  h.writeUInt32LE(36 + pcm.length, 4);
  h.write('WAVEfmt ', 8);
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(channels, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * channels * 2, 28);
  h.writeUInt16LE(channels * 2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36);
  h.writeUInt32LE(pcm.length, 40);
  return Uint8Array.from(Buffer.concat([h, pcm]));
}

/** The note's start: its onset after the press and how many of the burst's frames it plays (the frames it skips: BURST minus that). */
function start(c: Capture, x: Float32Array): { onset: number; burstFrames: number; skipped: number } {
  let onset = c.pressedAt!;
  while (onset < x.length && Math.abs(x[onset]!) < 0.0005) onset++;
  // 32-frame windows from the onset while the peak is above twice the quiet tone's (the burst is 4.7 times louder)
  const quiet = peak(x, onset + 2 * BURST + 4800, onset + 2 * BURST + 9600);
  let n = 0;
  while (n < 2 * BURST && peak(x, onset + n, onset + n + 32) > 2 * quiet) n += 32;
  return { onset: onset - c.pressedAt!, burstFrames: n, skipped: BURST - n };
}

runtimeTests(
  'XFADE plays a pool entry from its first sample, mono and stereo',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'xfade-mono-base');
    const api = trackApi(runtime);
    await installWithDebug(runtime, 'jrs/xfade', 'test/track-select', 'test/stock-pool');
    await selectDynamicMachine(runtime, artifacts);
    await sampOff(runtime); // XFADE plays its pool entry 0 with the stock SAMP OFF
    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const report: Record<string, unknown> = {};
    for (const [name, channels] of [['mono', 1], ['stereo', 2]] as const) {
      await backend.put(FOLDER, prepareUpload(sample, `${name}.wav`, file(channels)));
      expect(await api.select(`/${FOLDER}/${name}`, 0), `${name} takes pool entry 0`).toBe(0);
      const s = await api.settle(0);
      expect([s.state, s.channels], `${name} is ready`).toEqual([3, channels]);
      const cap = await captureNote(runtime, path.join(artifacts, `${name}.wav`), async (clock) => until(clock, (await clock()) + RATE / 4));
      report[name] = { ...start(cap, cap.l), status: s }; // XFADE plays the left plane on both outputs
    }
    record(artifacts, 'mono-base', report);
    const why = JSON.stringify(report);
    for (const name of ['mono', 'stereo'] as const) {
      const r = report[name] as ReturnType<typeof start>;
      expect(r.burstFrames, `${name}: the whole burst plays: ${why}`).toBeGreaterThanOrEqual(BURST - 32);
      expect(Math.abs(r.skipped), `${name}: the note starts with the first frame of the entry: ${why}`).toBeLessThanOrEqual(32);
    }
    await session.expectNoFault('xfade mono base');
  },
  { dsp: 'sharc', devices: ['dt2'], patchSet: 'devtest' },
);
