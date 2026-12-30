// @vitest-environment happy-dom

// The Transfer page rendered over the fake Transfer app (no Tauri): what the page shows and where the output of a job goes.
import { afterEach, expect, test, vi } from 'vitest';
import { CAP } from '@digi/dk-session/gen_proto';
import { E_SVC_ABI, fileHashHex } from '@digi/dk-session';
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

const pathOf = (id: string) => `modules/tool/${id.replace('/', '-')}.dkm`;
const moduleFile = (id: string) => fakeDkm({ name: id }).slice(0, 0xa0);

/** A device whose card holds one file per module id, each another build than the library's. */
const oldCard = (ids: string[]) =>
  createFakeSessions(() => {
    const base = emptyDeviceSession();
    const files = new Map(ids.map((id) => [pathOf(id), moduleFile(id)]));
    return {
      ...base,
      info: async () => ({ ...(await base.info()), caps: 1 << CAP.READ, free_bytes: 1 << 20 }),
      list: async () => [...files].map(([path, b]) => ({ path, size: b.length, hash: 'old' })),
      header: async (path: string) => files.get(path)!,
    };
  });

const ids = ['a/x', 'test/t'];

/** The page over a card with `ids` out of date and a module `a/new` that is not on it. */
async function oldCardPage() {
  const all = [...ids, 'a/new'];
  const scan = async () => all.map((id) => ({ path: pathOf(id), size: 0xa0 }));
  const read = async (_device: string, path: string) => moduleFile(all.find((id) => pathOf(id) === path)!);
  const rendered = await page({ scan, read }, oldCard(ids));
  const { root } = rendered;
  const button = (name: RegExp) =>
    Array.from(root.querySelectorAll('button')).find((b) => name.test(b.textContent)) as HTMLButtonElement;
  const replace = () => button(/^Replace$/);
  const atBoot = () => root.querySelector('label[title^="After the upload"] input') as HTMLInputElement;
  await vi.waitFor(() => expect(replace()).toBeDefined());
  return { ...rendered, button, replace, atBoot };
}

test('Replace ticks the out-of-date modules, shows a hidden test module and turns load at boot on, and installs nothing', async () => {
  const { app, root, replace, atBoot } = await oldCardPage();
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

test('the load at boot of Replace goes off with its selection and on a change of target', async () => {
  const { app, replace, atBoot } = await oldCardPage();
  replace().click();
  app.state.setTicks(new Set(['a/x', 'a/new']));
  expect(atBoot().checked).toBe(true);
  app.state.setTicks(new Set(['a/new']));
  expect(atBoot().checked).toBe(false);
  app.state.setTicks(new Set(ids));
  expect(atBoot().checked).toBe(false);

  replace().click();
  app.state.forgetDevice();
  expect(atBoot().checked).toBe(false);
});

test('the load at boot of Replace goes off when the install fails; the one the user turned on stays', async () => {
  const { app, button, replace, atBoot } = await oldCardPage();
  const failing = vi.spyOn(app.backend, 'install').mockRejectedValue(new Error('no'));
  const install = async () => {
    button(/^Install \(/).click();
    await vi.waitFor(() => expect(app.state.busy()).toBe(''));
    await settle();
  };
  replace().click();
  await install();
  expect(failing).toHaveBeenCalledTimes(1);
  expect(atBoot().checked).toBe(false);

  atBoot().click();
  app.state.setTicks(new Set(['a/x']));
  await install();
  expect(atBoot().checked).toBe(true);
});

test('a module refused for another service build is out of date until it is installed, again after a restart that still refuses it', async () => {
  // the card holds the library's build; the last boot refused it (E_SVC_ABI), and so does every later one
  const sessions = createFakeSessions(() => {
    const base = emptyDeviceSession();
    const path = pathOf('a/x');
    const file = moduleFile('a/x');
    return {
      ...base,
      info: async () => ({
        ...(await base.info()),
        caps: (1 << CAP.READ) | (1 << CAP.LOADS),
        free_bytes: 1 << 20,
      }),
      list: async () => [{ path, size: file.length, hash: fileHashHex(file) }],
      header: async () => file,
      loadStates: async () => [{ index: 0, name: 'a-x.dkm', state: 'REFUSED', result: E_SVC_ABI, detail: [0, 0] }],
      restart: async () => {},
      waitForRestart: async () => [],
    };
  });
  const { app, root } = await page(
    { scan: async () => [{ path: pathOf('a/x'), size: 0xa0 }], read: async () => moduleFile('a/x') },
    sessions,
  );
  const button = (name: RegExp) =>
    Array.from(root.querySelectorAll('button')).find((b) => name.test(b.textContent)) as HTMLButtonElement;
  const line = () => root.textContent.includes('1 module is out of date.');
  const idle = async () => {
    await vi.waitFor(() => expect(app.state.busy()).toBe(''));
    await settle();
  };
  const replaceAndInstall = async () => {
    button(/^Replace$/).click();
    // no restart: Replace's load at boot off
    (root.querySelector('label[title^="After the upload"] input') as HTMLInputElement).click();
    button(/^Install \(1\)$/).click();
    await idle();
    await vi.waitFor(() => expect(line()).toBe(false));
  };
  await vi.waitFor(() => expect(line()).toBe(true));

  await replaceAndInstall();

  button(/^Restart$/).click();
  await idle();
  await vi.waitFor(() => expect(line()).toBe(true));

  // another target knows nothing of that install
  await replaceAndInstall();
  await app.target.selectTarget({ kind: 'midi', port: 'another' });
  await vi.waitFor(() => expect(line()).toBe(true));
});
