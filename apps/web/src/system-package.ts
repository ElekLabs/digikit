import type { PatchKitLike } from '@digi/workbench-core/patch/patchkit-core.ts';
import { readSystemPackage } from '@digi/workbench-core/runtime/system-package-source.ts';
import type { WasmSource } from '@digi/workbench-core/wasm-source.ts';

/** The site's package source for the Firmware and Transfer environments: the shipped envelope and the wasm planner. */
export function webSystemPackage(wasm: WasmSource, kit: () => Promise<PatchKitLike>) {
  return () =>
    readSystemPackage(
      () => wasm.bytes('modules/system-package.bin'),
      async (input) => (await kit()).systemPackagePlan(input),
    );
}
