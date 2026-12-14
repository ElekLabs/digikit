import { readFileSync } from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { openSamples } from '@digi/dk-session/samples';
import { encoder, litPixels, repoRoot } from '@digi/test-support';
import { expect } from 'vitest';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { bounded } from '@digi/regression/runtime/guest-access.ts';
import { memory } from '@digi/regression/runtime/memory.ts';
import { panelKeys } from '@digi/regression/runtime/flows/panel-keys.ts';
import { viewChange } from '@digi/regression/runtime/panel-waits.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { expectPollEmulated } from '@digi/regression/runtime/waits.ts';

// DT2 1.17: page 2 of freesample draws the waveform of the sample its track's own sample slot selects (knob D of the stock SRC page). The
// samples service reads that slot's file from the card by the id in the slot's key (dk_sample_stock_peaks_window, the adapter's window step
// with a null path). The sample is loud in its first half and silent in its second: the left half of the plot shows tall columns, the right
// half only the zero line. ZOOM (knob B) keeps START (0) on the left, so the loud first part then fills the whole plot.

const RATE = 48000;
const FOLDER = 'stockwave';
/** The live kit's pointer and the Sound layout ([fx] of devices/digitakt-ii.toml), and Sound word 28, the sample slot. */
const KIT_PTR = 0x80004704;
const SOUND_OFF = 0x34;
const SOUND_STRIDE = 0x450;
const SLOT_WORD_AT = 0x14 + 2 * 28;
/** Row of the first run-time machine in the machine list, after the stock rows (finding 33). */
const DYNAMIC_ROW = 7;
/** The page canvas on the display: 99 x 53 from x 25 (services/machines native_page/canvas.rs), the bottom 53 rows. The plot is canvas rows 9 .. 38. */
const CANVAS_X = 25;
const CANVAS_Y = 64 - 53;
const PLOT_TOP = CANVAS_Y + 9;
const PLOT_BOTTOM = CANVAS_Y + 39;

/** One second of 16-bit mono: a 220 Hz sine at 2/3 of full scale for the first half, then silence. */
function halfLoud(): Uint8Array {
  const frames = RATE;
  const pcm = Buffer.alloc(frames * 2);
  for (let n = 0; n < frames / 2; n++) pcm.writeInt16LE(Math.round(22000 * Math.sin((2 * Math.PI * 220 * n) / RATE)), n * 2);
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

runtimeTests(
  'freesample page 2 draws the waveform of its track’s sample slot (knob D), read from the card, and zooms',
  async (runtime) => {
    const { session, dk } = runtime;
    const artifacts = liveArtifacts(session, 'freesample-stock-wave');
    const mem = memory(session);
    const ui = panelKeys(runtime);
    await installWithDebug(runtime, 'alexdorfler/freesample', 'test/stock-pool');

    const sample = await Sample.create(Uint8Array.from(readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))));
    const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
    await backend.mkdir(FOLDER);
    const file = prepareUpload(sample, 'half.wav', halfLoud());
    await backend.put(FOLDER, file);
    expect((await backend.verify(FOLDER, file)).ok, 'half.wav verifies on the card').toBe(true);

    // the stock loader through test/stock-pool (mode 1: queued on the sample loader worker), as stock-slot-dt2.device.test.ts does
    async function loadSlot(slot: number): Promise<void> {
      const tried: string[] = [];
      for (const candidate of [`/${FOLDER}/half`, `${FOLDER}/half`, `/${FOLDER}/half.wav`, `/+Drive/${FOLDER}/half`]) {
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
        tried.push(candidate);
        if (status.readInt32BE(8) === 0) {
          expect(status.readInt32BE(4), `the loader takes ${candidate} into slot 0x${slot.toString(16)}`).toBe(0);
          return;
        }
      }
      throw new Error(`no path opened: ${JSON.stringify(tried)}`);
    }
    async function slotWord(track: number): Promise<number> {
      const kit = (await mem.cf(KIT_PTR)) >>> 0;
      const at = kit + SOUND_OFF + SOUND_STRIDE * track + SLOT_WORD_AT;
      const w = (await mem.cf(at & ~3)) >>> 0;
      return (at & 3) === 0 ? w >>> 16 : w & 0xffff;
    }

    // track 1 plays freesample: FUNC + SRC, the first run-time machine
    await ui.tap('NO');
    await runtime.ui.tap('SRC', { held: 'FUNC', until: viewChange('the machine list') });
    for (let i = 0; i < 16; i++) await ui.tap('UP');
    for (let i = 0; i < DYNAMIC_ROW; i++) await ui.tap('DOWN');
    await ui.tap('YES', 300);
    await ui.tap('YES', 300);
    let slot = await slotWord(0);
    if ((slot & 0x7f) === 0) {
      const before = slot;
      await bounded(() => session.client.inputTurn(encoder('ENC D'), 1));
      await expectPollEmulated(
        session,
        async () => (slot = await slotWord(0)) !== before,
        (value) => expect(value, 'knob D moves the slot word').toBe(true),
        { emulatedMs: 5000, intervalMs: 20 },
      );
    }
    expect(slot & 0x7f, `track 1 points at a slot (word 28 = 0x${slot.toString(16)})`).not.toBe(0);
    await loadSlot(slot);

    // page 2: SRC again
    await ui.tap('SRC', 300);
    const halves = async () => {
      const frame = await session.frameBytes();
      const plotLeft = CANVAS_X + 2;
      const plotMid = CANVAS_X + 49;
      const plotRight = CANVAS_X + 97;
      return {
        left: litPixels(frame, plotLeft, plotMid - 3, PLOT_TOP, PLOT_BOTTOM),
        right: litPixels(frame, plotMid + 3, plotRight, PLOT_TOP, PLOT_BOTTOM),
      };
    };
    let seen = { left: 0, right: 0 };
    try {
      await expectPollEmulated(
        session,
        async () => {
          const h = await halves();
          seen = { left: h.left, right: h.right };
          return h.left > 300 && h.right < h.left / 5;
        },
        (value) => expect(value, `the loud half is drawn tall, the silent half flat (${JSON.stringify(seen)})`).toBe(true),
        { emulatedMs: 20000, intervalMs: 200 },
      );
    } finally {
      record(artifacts, 'wave-1x', { ...seen, page: await session.client.framebufferGet({ hash: true, data: true }) });
    }

    // ZOOM (knob B) with START at 0: the view keeps the start on the left and shows the loud first part over the whole plot
    await bounded(() => session.client.inputTurn(encoder('ENC B'), 24));
    let zoomed = { left: 0, right: 0 };
    try {
      await expectPollEmulated(
        session,
        async () => {
          const h = await halves();
          zoomed = { left: h.left, right: h.right };
          return h.left > 300 && h.right > 300;
        },
        (value) => expect(value, `zoomed on the start, the loud part fills both halves (${JSON.stringify(zoomed)})`).toBe(true),
        { emulatedMs: 20000, intervalMs: 200 },
      );
    } finally {
      record(artifacts, 'wave-zoomed', { ...zoomed, page: await session.client.framebufferGet({ hash: true, data: true }) });
    }
    await session.expectNoFault('stock wave');
  },
  // the stock loader writes the sample into the DSP's pool: the SHARC core runs
  { dsp: 'sharc', devices: ['dt2'] },
);
