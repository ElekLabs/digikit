import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { Sample, prepareUpload } from '@digi/dk-session/dksample';
import { buildCard } from '@digi/regression/runtime/card-store.ts';
import { sampleWav } from '@digi/regression/runtime/fixtures.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { neededServices, cardPortFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { repoRoot } from '@digi/test-support';

type Pack = { name: string; file: string };

/**
 * The card of a SHOT run with one sample in the digikit store (`samples/NAME`): the port file, the services the packs need and the packs, the first two selected.
 * `wav` is the sample (a 0.1 s mono tone by default); `more` adds files to the store. Returns the card and its scratch directory, which the caller removes after the run. No pool entry names the file; a caller that wants one seeds the settings.
 */
export async function storeSampleCard(
  device: Parameters<typeof buildCard>[0],
  { prefix, name, shotPack, debugPack, wav = sampleWav(1), more = [] }: { prefix: string; name: string; shotPack: Pack; debugPack: Pack; wav?: Uint8Array; more?: { name: string; wav: Uint8Array }[] },
) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), `${prefix}-`));
  const wasm = path.join(repoRoot(), 'apps/web/public/dksample.wasm');
  const sample = await Sample.create(Uint8Array.from(fs.readFileSync(wasm)));
  const files = [{ name, wav }, ...more].map((file, i) => {
    const native = path.join(dir, `sample${i}.bin`);
    fs.writeFileSync(native, prepareUpload(sample, `${file.name}.wav`, file.wav).stored);
    return { name: `samples/${file.name}`, file: native };
  });
  const services = neededServices([shotPack.file, debugPack.file]).map(({ service, moduleId }) => ({
    name: servicePath(service), file: moduleArtifact(device, moduleId),
  }));
  const card = await buildCard(device, {
    dir,
    modules: [cardPortFile(device), ...services, shotPack, debugPack, ...files],
    selection: [shotPack.name, debugPack.name],
  });
  return { card, dir };
}

const RATE = 48_000;

/** A mono 16-bit WAV of `frames` frames of a tone of `hz` at 48 kHz. */
export function toneWav(frames: number, hz = 440): Uint8Array {
  const pcm = Buffer.alloc(frames * 2);
  for (let i = 0; i < frames; i++) pcm.writeInt16LE(Math.round(12000 * Math.sin((2 * Math.PI * hz * i) / RATE)), i * 2);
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
