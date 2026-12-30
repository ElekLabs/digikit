import { createRoot, createSignal } from 'solid-js';
import { describe, expect, it, vi } from 'vitest';
import { NO_STALE_MODULES, type StaleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import { createNotices } from '../src/notices/notices';
import { createStaleModulesNotice } from '../src/session/stale-modules-notice';

function mount() {
  const log = vi.fn();
  const [stale, setStale] = createSignal<StaleModules>(NO_STALE_MODULES);
  const action = { label: 'Update Card Modules', run: vi.fn() };
  return createRoot(() => {
    const notices = createNotices({ log, showLog: () => {} });
    createStaleModulesNotice({ notices, stale, action });
    return { notices, setStale, action, log };
  });
}

describe('stale modules notice', () => {
  it('warns once with the update action while modules are listed, and goes when the list is empty', async () => {
    const { notices, setStale, action } = mount();
    expect(notices.list()).toEqual([]);
    setStale({ update: ['a/pluck', 'a/wash'], noSource: [] });
    await Promise.resolve();
    expect(notices.list()).toMatchObject([
      { key: 'stale-modules', tone: 'warn', text: '2 card modules were built for an older runtime', actions: [action] },
    ]);
    setStale(NO_STALE_MODULES);
    await Promise.resolve();
    expect(notices.list()).toEqual([]);
  });

  it('offers no action when no listed module can be rebuilt, and counts those that need an updated pack', async () => {
    const { notices, setStale } = mount();
    setStale({ update: [], noSource: ['modules/fx/b-gone.dkm'] });
    await Promise.resolve();
    expect(notices.list()).toMatchObject([
      { text: '1 card module was built for an older runtime (1 need an updated pack)', actions: [] },
    ]);
  });
});
