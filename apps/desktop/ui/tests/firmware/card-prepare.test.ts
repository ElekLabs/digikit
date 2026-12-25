// The card of a new workspace is prepared from the page's own plan: only for a stock image booted with the runtime, with the modules the page compiled
// kept in the host's library first, and a plan that cannot be made leaves the card to the after-boot install.
import { WAITING_NOTE } from '@digi/workbench-core/library/wasm/waiting-compiler.ts';
import type { LibraryModule } from '@digi/workbench-core/modules/transfer-types.ts';
import { expect, test, vi } from 'vitest';
import { createCardPrepare } from '../../src/firmware/card-prepare';

const PACKAGE = { runtime: 0x010000, bytes: new Uint8Array([1, 2, 3]), plan: async () => [] };
const compiled = (id: string): LibraryModule =>
  ({ id, path: `modules/machine/${id.replace('/', '-')}.dkm`, bytes: new Uint8Array([9]) }) as LibraryModule;

function setup(
  options: {
    ticked?: string[];
    fwId?: string | null;
    library?: LibraryModule[];
    failures?: string[];
    driveSelection?: string[];
    /** The library says this while it builds. */
    libraryNote?: string;
  } = {},
) {
  let listener: ((text: string | undefined) => void) | undefined;
  const ids = options.ticked ?? ['digikit/debug'];
  const storeModule = vi.fn(async () => {});
  const log = vi.fn();
  const prepare = createCardPrepare({
    firmware: {
      identity: vi.fn(async () => ({
        device: 'dev',
        fwId: options.fwId === undefined ? 'f'.repeat(16) : options.fwId,
      })),
    },
    library: { storeModule },
    workspace: { driveSelection: vi.fn(async () => options.driveSelection ?? []) },
    installer: { ticked: () => ids },
    systemPackage: async () => PACKAGE,
    transfer: () => ({
      env: {
        library: {
          onNote: (l: (text: string | undefined) => void) => ((listener = l), () => (listener = undefined)),
        },
      } as never,
      loadCompiled: async (_device, _ids, emit) => {
        listener?.(options.libraryNote);
        for (const id of options.failures ?? []) emit({ event: 'compile-failed', id, log: 'E1' });
        return { library: options.library ?? ids.map(compiled), failed: options.failures ?? [], files: [] };
      },
      installDeps: async () => ({
        services: [],
        ports: [],
        runtimeIdentity: () => ({ version: 0, fingerprint: null, fw: null }),
        runtimeServices: new Set(),
      }),
      headers: async () => ({ header: () => null }) as never,
    }),
    log,
  });
  return { prepare, storeModule, log };
}

test('a stock image with the runtime gets the package, the modules the page compiled and their selection; each compiled module is kept in the host library first', async () => {
  const { prepare, storeModule } = setup();
  expect(await prepare('/fw.syx', true)).toEqual({
    files: [
      { path: 'digikit/system.dksp', from: { kind: 'package' } },
      {
        path: 'modules/machine/digikit-debug.dkm',
        from: { kind: 'library', device: 'dev', file: 'digikit/debug.dkm' },
      },
    ],
    selection: ['modules/machine/digikit-debug.dkm'],
    setUp: true,
  });
  expect(storeModule).toHaveBeenCalledExactlyOnceWith('dev', 'digikit/debug', new Uint8Array([9]));
});

test('a wait for the compiler build is told to the start job', async () => {
  const { prepare } = setup({ libraryNote: WAITING_NOTE });
  const note = vi.fn();
  await prepare('/fw.syx', true, note);
  expect(note).toHaveBeenCalledExactlyOnceWith(WAITING_NOTE);
});

test('the folder the card starts from keeps its own selection ahead of the defaults', async () => {
  const { prepare } = setup({ driveSelection: ['modules/machine/own.dkm'] });
  expect((await prepare('/fw.syx', true))?.selection).toEqual([
    'modules/machine/own.dkm',
    'modules/machine/digikit-debug.dkm',
  ]);
});

test('a module the library already holds as a built file is read from there, not written again', async () => {
  const held = { ...compiled('digikit/debug'), entry: 'digikit/debug.dkm' };
  const { prepare, storeModule } = setup({ library: [held] });
  expect((await prepare('/fw.syx', true))?.files.at(-1)?.from).toEqual({
    kind: 'library',
    device: 'dev',
    file: 'digikit/debug.dkm',
  });
  expect(storeModule).not.toHaveBeenCalled();
});

test.each([
  ['the runtime is off: no package and no defaults follow the boot', { fwId: 'f'.repeat(16) }, false],
  ['the image has no firmware id (a patched file: its stock base is not in it)', { fwId: null }, true],
])('%s', async (_name, options, runtime) => {
  const { prepare, storeModule } = setup(options);
  expect(await prepare('/fw.syx', runtime)).toBeUndefined();
  expect(storeModule).not.toHaveBeenCalled();
});

test('a module that does not build leaves the card unprepared, says so in the Log, and writes nothing', async () => {
  const { prepare, storeModule, log } = setup({ failures: ['digikit/debug'] });
  expect(await prepare('/fw.syx', true)).toBeUndefined();
  expect(storeModule).not.toHaveBeenCalled();
  expect(log).toHaveBeenCalledWith(expect.stringContaining('not prepared'), expect.stringContaining('digikit/debug'));
});
