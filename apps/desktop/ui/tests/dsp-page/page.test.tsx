// @vitest-environment happy-dom

import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { expect, test, vi } from 'vitest';
import { createComponent, createSignal, type JSX } from 'solid-js';
import { render } from 'solid-js/web';
import DspPage from '../../src/dsp-page/DspPage';

function selectModule(root: Element, module: string) {
  const select = root.querySelector('select')!;
  expect(select.disabled).toBe(false);
  select.value = module;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  expect(select.value).toBe(module);
}
const savedWorkspace = (root: string, module: string, reportFolder?: string): SavedWorkspace => ({
  root,
  document: {
    schema: 'dk.workspace/3',
    id: root,
    name: 'Workspace',
    device: '',
    target: 'emulator',
    emulator: {
      firmware: { path: '/test.syx', sha256: '', runtime: true, dsp: true, imageSha256: null },
      restoreCheckpoint: true,
      card: { origin: 'imported', checkpoint: null },
    },
    dsp: { module, reportFolder },
  },
});

const withRoot = async (view: () => JSX.Element, check: (root: HTMLElement) => Promise<void>) => {
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(view, root);
  try {
    await check(root);
  } finally {
    dispose();
    root.remove();
  }
};

test('the picker refreshes on opening and shows catalog failures', async () => {
  const module = { id: 'acme/short-delay', name: 'Short Delay' };
  const [active, setActive] = createSignal(false);
  const listModules = vi.fn<() => Promise<{ id: string; name: string }[]>>();
  listModules.mockResolvedValueOnce([]).mockRejectedValueOnce(new Error('Checkout missing'));
  listModules.mockResolvedValueOnce([module]);
  await withRoot(
    () =>
      createComponent(DspPage, {
        get active() {
          return active();
        },
        rig: { listModules },
      }),
    async (root) => {
      expect(listModules).not.toHaveBeenCalled();
      setActive(true);
      expect(root.textContent).toContain('Loading modules…');
      await vi.waitFor(() => expect(root.textContent).toContain('No machine or effect found.'));
      setActive(false);
      setActive(true);
      await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toContain('Checkout missing'));
      setActive(false);
      setActive(true);
      await vi.waitFor(() => expect(root.querySelector(`option[value="${module.id}"]`)).not.toBeNull());
    },
  );
});

test('the workspace gives the module and keeps each choice', async () => {
  const [workspace, setWorkspace] = createSignal(savedWorkspace('/selection', 'selected/fx'));
  const saveDsp = vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('Disk full'));
  const listModules = vi.fn().mockResolvedValue([{ id: 'another/fx', name: 'Another Effect' }]);
  await withRoot(
    () =>
      createComponent(DspPage, {
        active: true,
        get workspace() {
          return workspace();
        },
        saveDsp: saveDsp,
        rig: { listModules },
      }),
    async (root) => {
      const select = root.querySelector('select')!;
      await vi.waitFor(() => expect(select.selectedOptions[0]?.textContent).toBe('selected/fx (unavailable)'));
      expect(select.value).toBe('selected/fx');
      selectModule(root, 'another/fx');
      expect(saveDsp).toHaveBeenLastCalledWith('another/fx');
      setWorkspace(savedWorkspace('/other', 'new/fx'));
      expect(select.value).toBe('new/fx');
      selectModule(root, 'another/fx');
      await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toContain('Disk full'));
    },
  );
});
