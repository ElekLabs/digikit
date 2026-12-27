import { DkError, fileHashHex } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { describe, expect, it, vi } from 'vitest';
import { CompileError } from '../src/library/module-compiler.ts';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { nameHash } from '../src/modules/services.ts';
import type { TransferRow } from '../src/modules/transfer-types.ts';
import { fakeDkm } from '../src/target-ops/fake-store.ts';
import { createFakeSessions, createFakeTransferApp } from '../src/transfer/fake-app.ts';
import { updateStaleModules, type StaleBackend } from '../src/transfer/stale-update.ts';

const row = (id: string, path: string): TransferRow =>
  ({ id, card_path: path, target_path: path, on_card: 'yes' }) as TransferRow;

function backend(patch: { install?: Partial<Awaited<ReturnType<StaleBackend['install']>>>; failed?: string[] } = {}) {
  const addToBootSelection = vi.fn(async (paths: string[]) => ({
    selection: paths,
    loaded: [],
    modules: [],
    loads: [],
    failed: (patch.failed ?? []).map((path) => ({ path, reason: 'refused by contract' })),
  }));
  const install = vi.fn(async () => ({
    uploaded: [],
    onCard: [],
    refused: [],
    failed: [],
    conflicts: [],
    ...patch.install,
  }));
  const list = vi.fn(async () => ({
    modules: [row('a/pluck', 'modules/a-pluck.dkm'), row('a/wash', 'modules/a-wash.dkm')],
    card_only: [],
  }));
  return { list, install, addToBootSelection } as unknown as StaleBackend & {
    addToBootSelection: typeof addToBootSelection;
  };
}

describe('update of stale card modules', () => {
  it('installs the modules and restarts once for the whole batch', async () => {
    const b = backend();
    const result = await updateStaleModules(b, ['a/pluck', 'a/wash']);
    expect(b.addToBootSelection).toHaveBeenCalledOnce();
    expect(b.addToBootSelection.mock.calls[0]![0]).toEqual(['modules/a-pluck.dkm', 'modules/a-wash.dkm']);
    expect(result.outcomes).toEqual([
      { id: 'a/pluck', ok: true },
      { id: 'a/wash', ok: true },
    ]);
  });

  it('leaves a module that did not build out of the restart and tells why; the runtime refusing one after the restart is its outcome', async () => {
    const b = backend({ install: { failed: ['a/wash'] }, failed: ['modules/a-pluck.dkm'] });
    const result = await updateStaleModules(b, ['a/pluck', 'a/wash']);
    expect(b.addToBootSelection.mock.calls[0]![0]).toEqual(['modules/a-pluck.dkm']);
    expect(result.outcomes).toEqual([
      { id: 'a/pluck', ok: false, reason: 'refused by contract' },
      { id: 'a/wash', ok: false, reason: 'did not build' },
    ]);
  });

  it('does not restart when nothing was installed', async () => {
    const b = backend({ install: { failed: ['a/pluck'] } });
    const result = await updateStaleModules(b, ['a/pluck']);
    expect(b.addToBootSelection).not.toHaveBeenCalled();
    expect(result.states).toBeUndefined();
  });
});

const OLD = 0x001f00;
const NEW = 0x002000;

/** A card of an older runtime and a library that has the builds for the new one: `a/pluck` prebuilt, `a/wash` from source. */
function outdatedCard({ compiles = true, selected = ['a-pluck.dkm', 'a-wash.dkm', 'a-keep.dkm'] } = {}) {
  const headers = new FakeHeaders(true);
  const dkm = (name: string, runtime: number, size = 4096) => {
    const bytes = fakeDkm({ name, runtime, size });
    bytes[0x70] = runtime === OLD ? 1 : 2; // the fake tells two files of one name apart by these bytes
    headers.add(bytes, { runtime });
    return bytes;
  };
  const files = new Map([
    ['modules/tool/a-pluck.dkm', dkm('a/pluck', OLD)],
    ['modules/tool/a-wash.dkm', dkm('a/wash', OLD)],
    ['modules/tool/a-keep.dkm', dkm('a/keep', NEW)],
    ['modules/tool/copy-of-pluck.dkm', dkm('a/pluck', OLD, 8192)],
  ]);
  const built = { pluck: dkm('a/pluck', NEW), wash: dkm('a/wash', NEW), keep: dkm('a/keep', NEW) };
  // the new build of `a/pluck` needs a service that the card does not have yet
  const service = fakeDkm({ name: 'lfo', role: 1 });
  headers.add(service, { role: 1, table: { provides: [[nameHash('lfo'), 0x10000]] } });
  headers.add(built.pluck, { runtime: NEW, table: { needs: [[nameHash('lfo'), 0, true]] } });
  const session = {
    info: async () => ({
      port: 'dt2',
      runtime: NEW,
      caps: (1 << CAP.FOLDERS) | (1 << CAP.READ) | (1 << CAP.VERIFY) | (1 << CAP.LOADS) | (1 << CAP.MODULES),
      safe_mode: true,
      svc_abi: null,
      fw_id: null,
    }),
    list: async (prefix = '') =>
      [...files]
        .filter(([path]) => path.startsWith(prefix))
        .map(([path, b]) => ({ path, size: b.length, hash: fileHashHex(b) })),
    header: async (path: string) => files.get(path)!.subarray(0, 0xa0),
    read: async (path: string) => ({ size: files.get(path)!.length, bytes: files.get(path)! }),
    put: vi.fn(async (path: string, bytes: Uint8Array) => void files.set(path, bytes)),
    verify: async (path: string) => fileHashHex(files.get(path)!),
    // LOADS is the resident core's: it names the boot selection also when the runtime runs without its package
    loadStates: vi.fn(async () => selected.map((name, index) => ({ index, name }))),
    // the package's commands: the runtime runs without it here
    loaded: async () => {
      throw new DkError({ error: 'Package hook unavailable', kind: 'device', status: 'E_PROTO' });
    },
    select: vi.fn(),
    restart: vi.fn(),
    delete: vi.fn(),
  };
  const library: Record<string, Uint8Array> = {
    'a-pluck.dkm': built.pluck,
    'a-keep.dkm': built.keep,
    'lfo.dks': service,
  };
  const app = createFakeTransferApp({
    sessions: createFakeSessions(() => session),
    needs: async () => ({
      read: () => ({ error: 'stub' }),
      of: () => null,
      fit: () => ({ each: [], set: null, line: '' }),
      keys: () => ({ repeat: null, shared: null, missing: null }),
      header: (bytes) => headers.header(bytes),
    }),
    env: {
      library: {
        scan: async () => [
          ...Object.entries(library).map(([path, b]) => ({ path, size: b.length })),
          {
            path: 'a-wash',
            size: 0,
            uncompiled: { id: 'a/wash', version: '1', group: 'Tools' as const, needs: [], requires: [] },
          },
        ],
        read: async (_device: string, path: string) => {
          if (path !== 'a-wash') return library[path]!;
          if (!compiles) throw new CompileError('no such symbol');
          return built.wash;
        },
      },
    },
  });
  return { app, session, files, built };
}

describe('outdated card modules before the restart for a new system package', () => {
  it('replaces the refused modules at their own path and touches nothing else', async () => {
    const { app, session, files, built } = outdatedCard();
    const out = await app.backend.replaceStaleModules('dt2', NEW, () => {});
    expect(out.replaced.toSorted()).toEqual(['a/pluck', 'a/wash']);
    expect(session.put.mock.calls.map(([path]) => path).toSorted()).toEqual([
      'modules/tool/a-pluck.dkm',
      'modules/tool/a-wash.dkm',
      'services/lfo.dks',
    ]);
    expect(files.get('modules/tool/a-wash.dkm')).toBe(built.wash);
    for (const call of [session.select, session.restart, session.delete]) expect(call).not.toHaveBeenCalled();
  });

  it('rebuilds only the modules of the boot selection', async () => {
    const { app, session, files } = outdatedCard({ selected: ['a-pluck.dkm'] });
    const unselected = files.get('modules/tool/a-wash.dkm');
    const events: string[] = [];
    const out = await app.backend.replaceStaleModules('dt2', NEW, (e) => events.push(`${e.event} ${String(e.id)}`));
    expect(out.replaced).toEqual(['a/pluck']);
    expect(events).not.toContain('build a/wash');
    expect(files.get('modules/tool/a-wash.dkm')).toBe(unselected);
    expect(session.put.mock.calls.map(([path]) => path)).not.toContain('modules/tool/a-wash.dkm');
  });

  // a selected path past the record's head has no name in LOADS; a selected file that is gone cannot be mapped either
  it.each(['', 'gone.dkm'])('replaces nothing when the boot selection cannot be read (%j)', async (name) => {
    const { app, session } = outdatedCard({ selected: ['a-pluck.dkm', name] });
    const out = await app.backend.replaceStaleModules('dt2', NEW, () => {});
    expect(out.replaced).toEqual([]);
    expect(out.unread).toBeDefined();
    expect(session.put).not.toHaveBeenCalled();
  });

  it('keeps the old file of a module that does not compile and goes on with the others', async () => {
    const { app, session } = outdatedCard({ compiles: false });
    const events: string[] = [];
    const out = await app.backend.replaceStaleModules('dt2', NEW, (e) => events.push(e.event));
    expect(out.replaced).toEqual(['a/pluck']);
    expect(session.put.mock.calls.map(([path]) => path)).not.toContain('modules/tool/a-wash.dkm');
    expect(events).toContain('compile-failed');
  });

  it('writes nothing after a cancel', async () => {
    const { app, session } = outdatedCard();
    const stop = new AbortController();
    const run = app.backend.replaceStaleModules(
      'dt2',
      NEW,
      (e) => e.event === 'build' && stop.abort(new Error('cancelled')),
      undefined,
      stop.signal,
    );
    await expect(run).rejects.toThrow(/cancelled/);
    expect(session.put).not.toHaveBeenCalled();
  });
});
