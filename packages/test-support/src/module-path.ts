import fs from 'node:fs';
import path from 'node:path';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import { modulePath, type Group } from '@digi/workbench-core/modules/module-path.ts';
import { repoRoot } from './firmware-inputs.ts';

/** patchkit.wasm: the one decoder of the package header (packages/dkheader). A device test that reaches this file keys on it (`PATCHKIT_WASM_USERS`, tools/nx/device-test-keys.mjs). */
export const PATCHKIT_WASM = 'apps/web/public/patchkit.wasm';

let reader: DkNeeds | undefined;
const headers = (): DkNeeds => {
  if (reader) return reader;
  const file = path.join(repoRoot(), PATCHKIT_WASM);
  if (!fs.existsSync(file)) throw new Error(`missing ${file}: run nx run patchkit:wasm`);
  return (reader = DkNeeds.createSync(new Uint8Array(fs.readFileSync(file))));
};

/** The group of a packed .dkm, which names the folder under `modules/` of its store path: the decoder's `group`; bytes that are not a file of the format are Tools. */
const groupOfPacked = (bytes: Uint8Array): Group => headers().header(bytes)?.group ?? 'Tools';

/**
 * The store path of a packed module: `modules/<kind>/<author>-<name>.dkm`, the rule of Transfer (`modulePath`), the kind from the records of the file's bytes.
 * `fileName` is the name a test chooses (`modules/<kind>/<fileName>.dkm`).
 */
export const moduleStorePathOf = (id: string, bytes: Uint8Array, fileName?: string): string =>
  modulePath(id, groupOfPacked(bytes), fileName);
