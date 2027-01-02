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
import { FakeHeaders } from '@digi/workbench-core/modules/fake-headers.ts';
import { ROLE_SERVICE } from '@digi/workbench-core/modules/header-reader.ts';
import { nameHash } from '@digi/workbench-core/modules/services.ts';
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

async function page(
  library: Partial<TransferEnv['library']> = {},
  sessions?: ReturnType<typeof createFakeSessions>,
  headers?: FakeHeaders,
) {
  const log: JobLogLine[] = [];
  const app = createFakeTransferApp({
    sessions,
    ...(headers && { needs: async () => stubNeeds(headers) }),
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
/** `salt`: another build of the same module. */
const moduleFile = (id: string, salt = 0) => {
  const b = fakeDkm({ name: id, size: 0xa0 });
  b[0x70] = salt;
  return b;
};

/** A device whose card holds one file per module id, and `others`; each another file than the library's. */
const oldCard = (ids: string[], others: string[] = []) =>
  createFakeSessions(() => {
    const base = emptyDeviceSession();
    const files = new Map([
      ...ids.map((id) => [pathOf(id), moduleFile(id)] as const),
      ...others.map((path) => [path, new Uint8Array(0xa0)] as const),
    ]);
    return {
      ...base,
      info: async () => ({ ...(await base.info()), caps: 1 << CAP.READ, free_bytes: 1 << 20 }),
      list: async () => [...files].map(([path, b]) => ({ path, size: b.length, hash: 'old' })),
      header: async (path: string) => files.get(path)!,
    };
  });

const ids = ['digikit/x', 'digikit/t'];
const FX = 'services/fx.dks';

/** A needs reader over `headers` that finds no needs: the library's service file is told to it. */
const stubNeeds = (headers: FakeHeaders) => ({
  read: () => ({ error: 'stub needs reader' }),
  of: () => null,
  fit: () => ({ each: [], set: null, line: '' }),
  keys: () => ({ repeat: null, shared: null, missing: null }),
  header: (bytes: Uint8Array) => headers.header(bytes),
});

test('Replace runs the card step at once for the modules and the service that the line counts, and installs nothing', async () => {
  const headers = new FakeHeaders(true);
  const fx = fakeDkm({ name: 'fx', size: 0xa0 });
  headers.add(fx, { role: ROLE_SERVICE, table: { provides: [[nameHash('fx'), 0x010000]] } });
  const scan = async () => [...ids.map((id) => ({ path: pathOf(id), size: 0xa0 })), { path: FX, size: 0xa0 }];
  const read = async (_device: string, path: string) =>
    path === FX
      ? fx
      : moduleFile(
          ids.find((id) => pathOf(id) === path)!,
          1,
        );
  const { app, root } = await page({ scan, read }, oldCard(ids, [FX]), headers);
  const replace = () =>
    Array.from(root.querySelectorAll('button')).find((b) => b.textContent === 'Replace') as HTMLButtonElement;
  await vi.waitFor(() =>
    expect(root.textContent).toContain('2 modules are out of date. 1 service file is out of date.'),
  );
  const step = vi
    .spyOn(app.backend, 'updateCardFiles')
    .mockResolvedValue({ written: [FX, ...ids.map(pathOf)], updated: ids, notUpdated: [], restartDue: true });
  const install = vi.spyOn(app.backend, 'install');

  replace().click();
  await vi.waitFor(() => expect(app.state.busy()).toBe(''));

  expect(step).toHaveBeenCalledExactlyOnceWith(undefined, expect.any(Function), 'emulator');
  expect(install).not.toHaveBeenCalled();
  expect(app.state.ticks()).toEqual(new Set());
  expect(app.state.log()).toEqual(['Card files updated: 3.', 'Restart the device to load them.']);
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
  const installRow = async () => {
    app.state.setTicks(new Set(['a/x']));
    await settle();
    button(/^Install \(1\)$/).click();
    await idle();
    await vi.waitFor(() => expect(line()).toBe(false));
  };
  await vi.waitFor(() => expect(line()).toBe(true));

  await installRow();

  button(/^Restart$/).click();
  await idle();
  await vi.waitFor(() => expect(line()).toBe(true));

  // another target knows nothing of that install
  await installRow();
  await app.target.selectTarget({ kind: 'midi', port: 'another' });
  await vi.waitFor(() => expect(line()).toBe(true));
});
