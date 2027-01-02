import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { type Device, repoRoot } from '@digi/test-support';
import { stepWithProgress } from '@digi/test-support/device';
import { emulatorRead } from '@digi/test-support/device/boot-window-emulator';
import { startEmulator } from '@digi/test-support/device/start-emulator';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { peak } from '@digi/signal';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { expectNoGuardHits } from '@digi/regression/free-region-guard.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { deviceProfile, portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { daemonBinary, DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { dspWords, runToFrame } from '@digi/regression/runtime/dsp-state.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { highlightReplaceSlotOne } from '@digi/regression/runtime/flows/stock-sampler.ts';
import { stockPages } from '@digi/regression/runtime/fx-pages-ui.ts';
import { shot } from '@digi/regression/runtime/fx-shot.ts';
import { drainInputs } from '@digi/regression/runtime/input-drain.ts';
import { captureNote, pausedTrigger } from '@digi/regression/runtime/note-capture.ts';
import { armTrace, readTrace } from '@digi/regression/runtime/pc-trace.ts';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { alignedCompare, readPcm } from '@digi/regression/runtime/pcm-files.ts';
import { uiPasses } from '@digi/regression/runtime/ui-passes.ts';
import { emulatorDk, pollEmulated } from '@digi/regression/runtime/waits.ts';
import { withWaitApi } from '@digi/regression/wait-api.ts';

// The image a user flashes (patch set `device`) with no content module on its card plays and draws as the untouched firmware does. Both sides
// are the same card and the same key script: the stock FX pages, a stock sound of the default project on track 1 (the firmware image alone
// cannot load a test machine) compared sample for sample from the onset on, and the onsets of notes at a list of moments. The onset of the
// untouched firmware itself moves by whole DSP blocks with the moment, and its rare late notes move with each build, so only the medians are
// compared. What can make our notes late is the runtime's work in each UI pass, so that is held to a budget on the image itself. Nothing
// below the device can show this: it is a statement about the two firmware images and about the firmware's UI loop.

// The DSP's record of project sample slot 1 (DT2 1.17, finding 81): the sample's length in bytes is its third word.
const SLOT_ONE = 0x257810 + 0x14;
const TONE_FRAMES = 12_000;
// The moments of the onset notes: DSP frames a prime apart (longer than the note and its release) and a part of a block in instructions, so
// that they fall on many phases of what runs periodically. A block of 32 samples is 88 000 instructions of the emulator's clock.
const BLOCK_INSNS = 88_000;
// Odd, so that the median is one of the onsets. A late note is one in four at most, so the median is the onset of the notes on time.
const NOTES = 15;
const momentOf = (first: number, k: number) => ({ frame: first + k * 1613, offset: (k * 13_007) % BLOCK_INSNS });

// An idle UI pass of the runtime with no module loaded: about 15 800 instructions on DN2 and 15 100 on DT2 at the median. A pass that works
// with nothing waiting (more than twice this before #1593) delays the notes, and so do passes that come more often than the firmware's own.
const IDLE_PASS_INSNS = 20_000;
const IDLE_PASSES = 30;
// The firmware's and ours come at the same rhythm (one in 50 DSP blocks); the margin is for where the counted passes start and end.
const IDLE_GAP_OF_STOCK = 0.9;

/** The address of the `rte` of the handler that starts at `entry`: its first, and the only one. */
async function handlerReturn(runtime: TestRuntime, entry: number): Promise<number> {
  const code = await emulatorRead(runtime.session)(entry, 0x2000);
  for (let at = 0; at < code.length; at += 2) if (code[at] === 0x4e && code[at + 1] === 0x73) return entry + at;
  throw new Error('no rte in the DSP block handler');
}

/**
 * The UI passes at rest, counted by the daemon outside the guest. A pass runs from the UI loop's hook site to the stock queue pop that it ends
 * with: on our image that is the runtime's call, on the untouched firmware next to nothing. The handler of a DSP block interrupt is the
 * firmware's and runs for about three times as long as a pass, and the passes come in step with the blocks, so that more than half of them can
 * meet one: its instructions are taken out. Other interrupts count, and the median has none.
 */
async function idlePasses(device: Device, runtime: TestRuntime) {
  const { session } = runtime;
  const anchor = (name: string) => portAnchorAddress(device, FIRMWARE[device], name);
  const entry = anchor('cf.link.fn.block_isr');
  await armTrace(session, {
    taskPtr: anchor('cf.rtos.value.current_tcb'),
    keep: 20_000,
    probes: [
      { pc: entry, label: 'block' },
      { pc: await handlerReturn(runtime, entry), label: 'end' },
      { pc: anchor('cf.view.site.ui_loop'), label: 'pass' },
      { pc: anchor('cf.rtos.fn.queue_pop'), label: 'pop' },
    ],
  });
  const passes = async () => uiPasses((await readTrace(session, { allowTruncated: true })).hits);
  const counted = await pollEmulated(session, passes, (found) => found.instructions.length >= IDLE_PASSES, {
    emulatedMs: 30_000,
    message: 'the UI passes are not in the trace',
    retry: true,
  });
  await session.client.pcProbeClear();
  return counted;
}

/** A quarter second 330 Hz mono 16-bit tone. */
function toneWav(): Uint8Array {
  const wav = Buffer.alloc(44 + TONE_FRAMES * 2);
  wav.write('RIFF');
  wav.writeUInt32LE(wav.length - 8, 4);
  wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(48000, 24);
  wav.writeUInt32LE(96000, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36);
  wav.writeUInt32LE(TONE_FRAMES * 2, 40);
  for (let n = 0; n < TONE_FRAMES; n++)
    wav.writeInt16LE(Math.round(12000 * Math.sin((2 * Math.PI * 330 * n) / 48000)), 44 + n * 2);
  return wav;
}

/**
 * A device that plays samples from files has no sample loaded in its default project: put a tone on the +Drive over the sample transfer and give it
 * to project slot 1 in SAMPLING, which the default track 1 plays. Ends on the DSP's record of the slot.
 */
async function loadTone(runtime: TestRuntime): Promise<void> {
  const sample = await Sample.create(Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
  const backend = openSamples('stock-rpc', { session: runtime.dk, hashOf: (data) => sample.hash(data) });
  await backend.mkdir('parity');
  const prepared = prepareUpload(sample, 'tone.wav', toneWav());
  await backend.put('parity', prepared);
  expect((await backend.verify('parity', prepared)).ok, 'the tone is on the +Drive').toBe(true);
  const ui = panelKeys(runtime);
  await ui.chord('FUNC', 50); // DT2 SAMPLING (devices/digitakt-ii-leds.toml)
  for (let i = 0; i < 4; i++) await ui.tap('UP');
  await highlightReplaceSlotOne(runtime);
  await ui.tap('YES');
  for (let i = 0; i < 16; i++) await ui.tap('UP'); // +Drive root: FACTORY, parity
  await ui.tap('DOWN');
  await ui.tap('YES'); // the parity folder
  await ui.tap('YES'); // tone -> A001
  await pollEmulated(
    runtime.session,
    async () => (await dspWords(runtime.session, SLOT_ONE + 8, 1))[0]!,
    (bytes) => bytes === TONE_FRAMES * 2,
    { emulatedMs: 30_000, intervalMs: 50, message: 'the tone is loaded into sample slot 1' },
  );
  for (let i = 0; i < 4; i++) await ui.tap('NO');
}

/**
 * The onset of TRIG 1 pressed at DSP frame `frame` and `offset` instructions on: the sample frames from the press to the first sample above
 * 1e-6 of a capture that starts with the press.
 */
async function onsetAt(runtime: TestRuntime, artifacts: string, moment: { frame: number; offset: number }): Promise<number> {
  const { session } = runtime;
  const file = path.join(artifacts, 'onset.wav');
  await rpc(session, 'run.mode', { mode: 'paused' });
  await runToFrame(session, moment.frame);
  await stepWithProgress(session.client, BLOCK_INSNS / 2 + moment.offset);
  await rpc(session, 'pcm.tap', { action: 'capture', path: file });
  await session.client.inputButton(session.key('TRIG 1'), true);
  await runToFrame(session, moment.frame + 200);
  await rpc(session, 'pcm.tap', { action: 'capture_stop' });
  await session.client.inputButton(session.key('TRIG 1'), false);
  const first = readPcm(file).findIndex((sample) => Math.abs(sample) > 1e-6);
  expect(first, `the note at frame ${moment.frame} starts after its press, from silence`).toBeGreaterThan(0);
  return Math.floor(first / 2);
}

const median = (values: readonly number[]) => {
  const sorted = values.toSorted((x, y) => x - y);
  return (sorted[(sorted.length - 1) >> 1]! + sorted[sorted.length >> 1]!) / 2;
};

/** The stock FX pages of track 1 (FX1, DEL, REV, CHO), one note of its stock sound and the onsets of the notes at the moments. */
async function stockSound(device: 'dt2' | 'dn2' | 'st', runtime: TestRuntime, artifacts: string, tag: string) {
  // a device that plays samples from files; the first moment comes after the longer setup of its sample
  const samples = deviceProfile(device).capabilities.card === 'path-fs';
  if (samples) await loadTone(runtime);
  await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
  const fx1 = await shot(runtime.session, artifacts, `${tag}-fx1`);
  await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
  const pages = [fx1, ...(await stockPages(runtime, artifacts, tag))];
  await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
  const file = path.join(artifacts, `${tag}.wav`);
  const { trigger } = await pausedTrigger(runtime.session);
  await captureNote(runtime.session, { file, trigger, tag: `${tag} stock sound` });
  const onsets: number[] = [];
  for (let k = 0; k < NOTES; k++) onsets.push(await onsetAt(runtime, artifacts, momentOf(samples ? 32_001 : 12_001, k)));
  return { pages, file, onsets };
}

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} digikit with no content module`, () => {
    const rig = runtimeRig(device, 'stock parity', {
      image: { kind: 'listed', patchSet: 'device', symbols: ['DKRT_MEM'] },
      dsp: 'sharc', // compares PCM
      cards: {
        presets: { empty: { selection: [] } },
        inventory: { modules: [], kind: 'stock-parity' },
        initialPreset: 'empty',
      },
      evidence: {
        caseEnd: async (runtime) => {
          const overlay = path.join(reusable.parts().artifacts, 'digikit.overlay.bin');
          await rpc(runtime.session, 'card.overlay', { path: overlay });
          rig.overlays.push(overlay);
          await expectNoGuardHits(runtime.session);
          await runtime.session.expectNoFault('stock parity');
        },
      },
      // the sample transfer writes the +Drive, which is the firmware's own write: no card-write policy
      safety: {
        policy: 'default',
        onClose: (report) => {
          expect(report.write_events, 'write-watch on cf.expansion: no stray write').toBe(0);
          expect(report.flush_hits, 'flush check: no hit').toBe(0);
        },
      },
    });
    const reusable = rig.reusable();

    test('draws the stock FX pages and plays a stock sound, sample for sample and on time, as the untouched firmware does', async () => {
      const ours = reusable.fixture.runtime;
      const { artifacts } = reusable.parts();
      await drainInputs(ours.session);
      expect((await ours.dk.modules()).map((module) => module.name), 'no content module').toEqual([]);
      const idle = await idlePasses(device, ours);
      expect(median(idle.instructions), 'instructions of an idle UI pass, at the median').toBeLessThan(IDLE_PASS_INSNS);
      const our = await stockSound(device, ours, artifacts, 'digikit');

      const emulator = await startEmulator(device, {
        firmware: FIRMWARE[device],
        binary: daemonBinary(device),
        autoNo: true,
        dsp: 'sharc',
        cardImage: async () => reusable.baseline('empty').cardImage,
        scope: 'stock parity: untouched firmware',
      });
      const dk = emulatorDk(emulator.session);
      try {
        await emulator.session.client.call('run.mode', { mode: 'free' });
        const untouched = withWaitApi({ session: emulator.session, dk, close: async () => {} });
        await drainInputs(emulator.session);
        const stockIdle = await idlePasses(device, untouched);
        record(artifacts, 'idle-pass', { digikit: idle, untouched: stockIdle });
        for (const [who, passes] of Object.entries({ digikit: idle, untouched: stockIdle }))
          console.info(
            `${device} ${who}: instructions of a UI pass, between passes and of a block interrupt, at the median:`,
            median(passes.instructions),
            median(passes.gaps),
            median(passes.blocks),
          );
        expect(median(idle.gaps), 'instructions from one idle UI pass to the next').toBeGreaterThan(
          IDLE_GAP_OF_STOCK * median(stockIdle.gaps),
        );
        const stock = await stockSound(device, untouched, artifacts, 'stock');

        expect(new Set(stock.pages).size, 'FX1, DEL, REV and CHO are four pages').toBe(4);
        expect(our.pages, 'FX1, DEL, REV and CHO pixels').toEqual(stock.pages);
        const [a, b] = [readPcm(stock.file), readPcm(our.file)];
        const { differ, shift } = alignedCompare(a, b);
        record(artifacts, 'stock-parity', {
          samples: [a.length, b.length],
          peak: [peak(a), peak(b)],
          differ,
          shift,
          onsets: { untouched: stock.onsets, digikit: our.onsets },
        });
        expect(peak(a), 'the stock sound is audible').toBeGreaterThan(0.01);
        expect(differ, 'samples that differ from the onsets on').toBe(0);
        expect(Math.abs(shift! % 2), 'an odd onset shift swaps left and right').toBe(0);
        expect(median(our.onsets), 'the median onset').toBe(median(stock.onsets));
      } finally {
        dk.cancelPending();
        await emulator.close();
      }
    });
  });
}
