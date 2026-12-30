import fs from 'node:fs';
import type { HeaderReader } from '@digi/workbench-core/modules/header-reader.ts';
import { libraryModule } from '@digi/workbench-core/modules/library-module.ts';
import type { InstallableModule } from '@digi/workbench-core/modules/transfer-types.ts';

/**
 * The workbench engine's view of a packed module file: its header fields, store path and hash, as the Transfer library holds them. `id` is what the test
 * calls the module and must be the header's name, so a test that names another module than it packs fails here and not as a missing card file.
 * `reader` is the header decoder (`nodeHeaderReader()` in a test that has patchkit.wasm).
 */
export async function libraryModuleOf(reader: HeaderReader, id: string, artifact: string): Promise<InstallableModule> {
  const module = await libraryModule(reader, new Uint8Array(fs.readFileSync(artifact)));
  if (!module) throw new Error(`${artifact} is not a module file of the runtime format`);
  if (module.id !== id) throw new Error(`${artifact} holds module ${module.id}, not ${id}`);
  if (module.group === null) throw new Error(`${artifact} has no readable header table, so no store path`);
  return module;
}
