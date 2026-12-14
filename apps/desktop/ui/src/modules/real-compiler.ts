// The module compiler of the desktop app: the WebAssembly toolchain of the host. The toolchain may still be building in the background
// (`mise run wb`), so the first build asks for the compiler and waits for it.
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { CompilerProvider } from '@digi/workbench-core/library/module-compiler.ts';
import { wasmModuleCompilerIfAvailable } from '@digi/workbench-core/library/wasm/wasm-compiler.ts';
import { waitingCompiler } from '@digi/workbench-core/library/wasm/waiting-compiler.ts';
import type { WasmSource } from '@digi/workbench-core/wasm-source.ts';
import type { WorkerFactory } from '@digi/workbench-core/workers.ts';

export function realCompiler(
  host: Host,
  wasm: WasmSource,
  workers: WorkerFactory<'compile'>,
): (note: (text: string | undefined) => void) => CompilerProvider {
  return (note) =>
    waitingCompiler({
      resolve: () => wasmModuleCompilerIfAvailable({ workers, wasm }),
      building: () => host.firmware.assetsBuilding(),
      note,
    });
}
