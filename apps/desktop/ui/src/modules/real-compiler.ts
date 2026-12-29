// The module compiler of the desktop app: the WebAssembly toolchain of the host. The toolchain may still be building in the background
// (`mise run wb`), so the first build asks for the compiler and waits for it.
import type { AssetStatus } from '@digi/workbench-core/assets/asset-status.ts';
import type { CompilerProvider } from '@digi/workbench-core/library/module-compiler.ts';
import { defaultMaxWorkers, wasmModuleCompilerIfAvailable } from '@digi/workbench-core/library/wasm/wasm-compiler.ts';
import { waitingCompiler } from '@digi/workbench-core/library/wasm/waiting-compiler.ts';
import type { WasmSource } from '@digi/workbench-core/wasm-source.ts';
import type { WorkerFactory } from '@digi/workbench-core/workers.ts';

export function realCompiler(
  assets: AssetStatus,
  wasm: WasmSource,
  workers: WorkerFactory<'compile'>,
): CompilerProvider {
  return waitingCompiler({
    resolve: () =>
      wasmModuleCompilerIfAvailable({ workers, wasm, maxWorkers: defaultMaxWorkers(navigator.hardwareConcurrency) }),
    assets,
  });
}
