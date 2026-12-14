// The compiler of the browser preview: a preview package is a module id, and its build is the module's prebuilt pack for the device.
import { CompileError, type CompilerProvider } from '@digi/workbench-core/library/module-compiler.ts';
import type { PreviewLibrary } from './module-library';

export function previewCompiler(library: PreviewLibrary): CompilerProvider {
  const compiler = {
    toolchainId: 'preview-packs',
    async compile(dkmod: Uint8Array, device: string) {
      const id = new TextDecoder().decode(dkmod);
      const module = library.modules(device).find((m) => m.id === id);
      if (!module) throw new CompileError(`the preview has no pack of ${id} for ${device}`);
      return {
        dkm: new Uint8Array(await library.library.read(device, module.pack.file)),
        log: `preview pack of ${id}`,
      };
    },
  };
  return async () => compiler;
}
