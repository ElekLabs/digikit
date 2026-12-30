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
 * `extra` are more packs the run selects. `syx` seeds the card with the stock firmware's project (a test that saves one). `wav` is the sample (a 0.1 s mono tone by default). Returns the card and its scratch directory, which the caller removes after the run. No pool entry names the file; a caller that wants one seeds the settings.
 */
export async function storeSampleCard(
  device: Parameters<typeof buildCard>[0],
  { prefix, name, shotPack, debugPack, wav = sampleWav(1), extra = [], syx }: { prefix: string; name: string; shotPack: Pack; debugPack: Pack; wav?: Uint8Array; extra?: Pack[]; syx?: string },
) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), `${prefix}-`));
  const wasm = path.join(repoRoot(), 'apps/web/public/dksample.wasm');
  const sample = await Sample.create(Uint8Array.from(fs.readFileSync(wasm)));
  const native = path.join(dir, 'sample.bin');
  fs.writeFileSync(native, prepareUpload(sample, `${name}.wav`, wav).stored);
  const services = neededServices([shotPack.file, debugPack.file, ...extra.map((p) => p.file)]).map(({ service, moduleId }) => ({
    name: servicePath(service), file: moduleArtifact(device, moduleId),
  }));
  const card = await buildCard(device, {
    dir,
    modules: [cardPortFile(device), ...services, shotPack, debugPack, ...extra, { name: `samples/${name}`, file: native }],
    selection: [shotPack.name, debugPack.name, ...extra.map((p) => p.name)],
    ...(syx ? { syx } : {}),
  });
  return { card, dir };
}
