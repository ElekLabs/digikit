// @vitest-environment happy-dom

// The Transfer page rendered over the fake Transfer app (no Tauri): what the page shows and where the output of a job goes.
import { afterEach, expect, test, vi } from 'vitest';
import { E_CONTRACT } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { render } from 'solid-js/web';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';
import TransferPage from '@digi/workbench-core/ui/transfer/TransferPage.tsx';
import {
  createFakeSessions,
  createFakeTransferApp,
  emptyDeviceSession,
} from '@digi/workbench-core/transfer/fake-app.ts';
import { fakeDkm } from '@digi/workbench-core/target-ops/fake-store.ts';
import { installModules } from '@digi/workbench-core/transfer/transfer-core.ts';
import type { TransferEnv } from '@digi/workbench-core/transfer/env.ts';
import type { JobLogLine } from '@digi/workbench-core/jobs/jobs.ts';

// the module file preview (a boot-screen player) is not part of what this page test checks
vi.mock('@digi/workbench-core/ui/components/ModuleFilePreview.tsx', () => ({
  default: () => null,
  previewError: () => '',
}));

const settle = async () => {
  for (let i = 0; i < 8; i++) await new Promise((r) => setTimeout(r, 0));
};
const uncompiled = { id: 'a/x', version: '1', group: 'Tools' as const, needs: [], requires: [] };

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  dispose = undefined;
  document.body.replaceChildren();
});

async function page(library: Partial<TransferEnv['library']> = {}, sessions?: ReturnType<typeof createFakeSessions>) {
  const log: JobLogLine[] = [];
  const app = createFakeTransferApp({
    sessions,
    env: {
      library: {
        scan: async () => [{ path: 'modules/x.dkm', size: 0, uncompiled }],
        read: async () => new Uint8Array(),
        ...library,
      },
      logJob: (line) => void log.push(line),
    },
  });
  const root = document.createElement('div');
  document.body.append(root);
  dispose = render(
    () => (
      <AppProvider app={app}>
        <TransferPage />
      </AppProvider>
    ),
    root,
  );
  await settle();
  return { app, root, log };
}

test('a source module is listed as a row from its manifest and can be ticked for the install, which compiles it', async () => {
  const { app, root } = await page();
  const row = root.querySelector('[data-key]') as HTMLElement;
  expect(row).not.toBeNull();
  expect(installModules(app.state.lastView()!, new Set([row.dataset.key as string]))).toEqual(['a/x']);
});

test('Import runs its library job although the target is busy, and its result goes to the Log, not onto the page', async () => {
  const added: string[] = [];
  const { app, root, log } = await page({
    addFiles: async (files) => (added.push(...files.map((f) => f.name)), ['Added hello.dkmod']),
  });
  // a device job holds the target
  void (await import('@digi/workbench-core/transfer/run-transfer.ts')).runTransfer(
    app,
    'Reading',
    () => new Promise<void>(() => {}),
  );
  await settle();
  expect(app.state.busy()).toBe('Reading');

  const input = root.querySelector('input[type=file]') as HTMLInputElement;
  const file = new File([new Uint8Array([1, 2, 3])], 'hello.dkmod');
  Object.defineProperty(input, 'files', { value: [file], configurable: true });
  input.dispatchEvent(new Event('change', { bubbles: true }));
  await settle();

  expect(added).toEqual(['hello.dkmod']);
  expect(log.some((l) => l.group === 'library' && l.text.includes('Added hello.dkmod'))).toBe(true);
  // the job's output is not a run of lines on the page
  expect(root.textContent).not.toContain('Added hello.dkmod');
  expect(app.state.busy()).toBe('Reading');
});

test('an Import that fails reaches the Log as an error', async () => {
  const { root, log } = await page({
    addFiles: async () => {
      throw new Error('no space');
    },
  });
  const input = root.querySelector('input[type=file]') as HTMLInputElement;
  Object.defineProperty(input, 'files', {
    value: [new File([new Uint8Array(1)], 'a.dkmod')],
    configurable: true,
  });
  input.dispatchEvent(new Event('change', { bubbles: true }));
  await settle();
  expect(log.some((l) => l.level === 'error' && l.text.includes('no space'))).toBe(true);
});

/** A device whose card holds one file per module id, each refused at the last boot as built for another runtime. */
const oldCard = (ids: string[]) =>
  createFakeSessions(() => {
    const base = emptyDeviceSession();
    const files = new Map(
      ids.map((id) => [`modules/tool/${id.replace('/', '-')}.dkm`, fakeDkm({ name: id }).slice(0, 0xa0)]),
    );
    return {
      ...base,
      info: async () => ({ ...(await base.info()), caps: (1 << CAP.READ) | (1 << CAP.LOADS) }),
      list: async () => [...files].map(([path, b]) => ({ path, size: b.length, hash: 'old' })),
      header: async (path: string) => files.get(path)!,
      loadStates: async () =>
        [...files.keys()].map((path, index) => ({
          index,
          name: path.slice(path.lastIndexOf('/') + 1),
          state: 'REFUSED',
          result: E_CONTRACT,
          detail: [0, 0],
        })),
    };
  });

test('Replace ticks the out-of-date modules, shows a hidden test module and turns load at boot on, and installs nothing', async () => {
  const ids = ['a/x', 'test/t'];
  const scan = async () =>
    [...ids, 'a/new'].map((id) => ({
      path: `modules/${id.replace('/', '-')}.dkm`,
      size: 0,
      uncompiled: { ...uncompiled, id },
    }));
  const { app, root } = await page({ scan }, oldCard(ids));
  const replace = () =>
    Array.from(root.querySelectorAll('button')).find((b) => b.textContent === 'Replace') as HTMLButtonElement;
  const atBoot = () => root.querySelector('label[title^="After the upload"] input') as HTMLInputElement;
  await vi.waitFor(() => expect(replace()).toBeDefined());
  expect(root.textContent).toContain('2 modules are out of date.');
  app.state.setTicks(new Set(['a/new']));
  expect(atBoot().checked).toBe(false);

  replace().click();
  expect(app.state.ticks()).toEqual(new Set(ids));
  expect(app.state.showTests()).toBe(true);
  expect(atBoot().checked).toBe(true);
  expect(app.state.busy()).toBe('');

  void (await import('@digi/workbench-core/transfer/run-transfer.ts')).runTransfer(
    app,
    'Reading',
    () => new Promise<void>(() => {}),
  );
  await settle();
  expect(replace().disabled).toBe(true);
});
