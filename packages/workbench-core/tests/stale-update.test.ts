import { describe, expect, it, vi } from 'vitest';
import type { TransferRow } from '../src/modules/transfer-types.ts';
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
