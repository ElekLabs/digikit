// The source of a device that plays samples: a one-second sine of 375 Hz (375 whole cycles, so that it loops without a step),
// put on the +Drive, loaded into sample slot 1 and looped by track 1.
import fs from 'node:fs';
import path from 'node:path';
import { Sample, prepareUpload } from '../../../packages/dk-session/src/dksample.ts';
import { openSamples } from '../../../packages/dk-session/src/samples.ts';
import { repoRoot } from '../../../packages/test-support/src/firmware-inputs.ts';
import { dspWords } from '../../../tests/regression/runtime/dsp-state.ts';
import { panelKeys } from '../../../tests/regression/runtime/flows/panel-keys.ts';
import { highlightReplaceSlotOne } from '../../../tests/regression/runtime/flows/stock-sampler.ts';
import { pollEmulated } from '../../../tests/regression/runtime/waits.ts';
import type { Bench } from './bench.ts';

const FRAMES = 48_000;
const HZ = 375;
/** The DSP's record of project sample slot 1 on DT2 1.17 (finding 81): its third word is the sample's length in bytes. */
const SLOT_ONE_BYTES = 0x257810 + 0x14 + 8;

export const TONE = 'sine sample 375 Hz';
/**
 * A held note has one small step where the sample first wraps, measured on DT2 1.17 in every held capture, whatever knob moves. It
 * is the source's own, so it is marked like a note start and not judged.
 */
export const FIRST_WRAP_MS = 1000;

function wav(): Uint8Array {
  const out = Buffer.alloc(44 + FRAMES * 2);
  out.write('RIFF');
  out.writeUInt32LE(out.length - 8, 4);
  out.write('WAVEfmt ', 8);
  out.writeUInt32LE(16, 16);
  out.writeUInt16LE(1, 20);
  out.writeUInt16LE(1, 22);
  out.writeUInt32LE(48_000, 24);
  out.writeUInt32LE(96_000, 28);
  out.writeUInt16LE(2, 32);
  out.writeUInt16LE(16, 34);
  out.write('data', 36);
  out.writeUInt32LE(FRAMES * 2, 40);
  for (let n = 0; n < FRAMES; n++)
    out.writeInt16LE(Math.round(16_000 * Math.sin((2 * Math.PI * HZ * n) / 48_000)), 44 + n * 2);
  return out;
}

export async function loadTone(bench: Bench): Promise<void> {
  const { session } = bench;
  const runtime = bench.runtime();
  const { dk } = runtime;
  const sample = await Sample.create(
    Uint8Array.from(fs.readFileSync(path.join(repoRoot(), 'apps/web/public/dksample.wasm'))),
  );
  const backend = openSamples('stock-rpc', { session: dk, hashOf: (data) => sample.hash(data) });
  await backend.mkdir('reference');
  await backend.put('reference', prepareUpload(sample, 'tone.wav', wav()));
  const ui = panelKeys(runtime);
  await ui.chord('FUNC', 50); // SAMPLING
  for (let i = 0; i < 4; i++) await ui.tap('UP');
  await highlightReplaceSlotOne(runtime);
  await ui.tap('YES');
  for (let i = 0; i < 16; i++) await ui.tap('UP'); // the +Drive root: FACTORY, reference
  await ui.tap('DOWN');
  await ui.tap('YES'); // the folder
  await ui.tap('YES'); // tone -> A001
  await pollEmulated(
    session,
    async () => (await dspWords(session, SLOT_ONE_BYTES, 1))[0]!,
    (bytes) => bytes === FRAMES * 2,
    { emulatedMs: 60_000, intervalMs: 50, message: 'the tone is loaded into sample slot 1' },
  );
  for (let i = 0; i < 4; i++) await ui.tap('NO');
  // LOOP on the source page
  for (let i = 0; i < 4; i++) {
    await session.turn('ENC G', 16);
    await bench.run(50);
  }
}
