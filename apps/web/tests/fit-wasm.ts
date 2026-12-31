// The fit rule of the tests: the Rust rule in apps/web/public/patchkit.wasm (`mise run wasm:patchkit`). A suite that checks code which asks the
// rule (mergeView) calls `await useFitWasm()` once at the top.
import { readFileSync } from 'node:fs';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import { setFitReader } from '@digi/workbench-core/modules/fit.ts';
import { builtWasm } from './support/patchkit-env.ts';

export const WASM = new URL('../public/patchkit.wasm', import.meta.url);

export async function useFitWasm(): Promise<void> {
  builtWasm('patchkit.wasm');
  setFitReader(await DkNeeds.create(new Uint8Array(readFileSync(WASM))));
}
