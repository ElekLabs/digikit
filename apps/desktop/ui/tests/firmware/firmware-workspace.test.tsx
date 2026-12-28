// @vitest-environment happy-dom
// The Firmware page's tabs over a fake host and a fake emulator flash: a flash that is sending goes on while another tab is open,
// and a request from elsewhere in the app opens the catalog.
import { createComponent, createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import { createAssetStatus } from '@digi/workbench-core/assets/asset-status.ts';
import { memoryBlobStore } from '@digi/workbench-core/blob-store.ts';
import { createEdition } from '@digi/workbench-core/edition/edition.ts';
import { createFirmwareApp } from '@digi/workbench-core/firmware/app.ts';
import type { FlashState } from '@digi/workbench-core/firmware/firmware-core.ts';
import type { PreparedFlash } from '@digi/workbench-core/patch/patchkit-core.ts';
import type { EmulatorFlash } from '@digi/workbench-core/firmware/env.ts';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';
import { createDesktopApps } from '../../src/desktop-app';
import type { ModuleBuildDeps } from '../../src/desktop-env';
import FirmwareWorkspace, { type FirmwareRequest } from '../../src/firmware/FirmwareWorkspace';
import { supportsDevice } from '../../src/modules/default-modules-data';

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

const stock: PreparedFlash = {
  ok: true,
  restore: true,
  device: 'dn2',
  os: '1.12',
  shaStock: 'a'.repeat(64),
  shaImage: 'a'.repeat(64),
  imageId: null,
  runtime: null,
  paceMs: 0,
  ends: [],
  checks: [],
  image: new Uint8Array(1000),
};
const sha256 = 'b'.repeat(64);

function mount(catalog = true) {
  let report!: (state: FlashState) => void;
  let finish!: (state: FlashState) => void;
  let fail!: (error: Error) => void;
  let signal!: AbortSignal;
  const emulatorFlash: EmulatorFlash = {
    status: () => Promise.reject(new Error('not asked')),
    probe: async () => ({ kind: 'connected', d: { port: 'Emulator', model: 'dn2', os: '1.12' } }),
    flash: (_binding, _prepared, abort, progress) =>
      new Promise((resolve, reject) => {
        signal = abort;
        report = progress;
        finish = (state) => resolve({ state });
        fail = reject;
      }),
  };
  const host = {
    ...createFakeHost({ 'firmware.assetStatus': [] }),
    ...(catalog && {
      symbols: {
        profiles: async () => [
          { device: 'dn2', firmware: '1.12', sha256, review: { path: '/review.html', entries: [4096] } },
        ],
        catalogFrame: () => new Promise<string>(() => {}),
      },
    }),
  } as unknown as ReturnType<typeof createFakeHost>;
  const modules = {
    assets: createAssetStatus(async () => []),
    blobs: memoryBlobStore(),
    compiler: {},
  } as unknown as ModuleBuildDeps;
  const apps = createDesktopApps(
    host,
    createEdition('developer', supportsDevice),
    memoryKeyValue(),
    undefined,
    modules,
  );
  const firmware = createFirmwareApp({ ...apps.firmware.env, emulatorFlash, defaultModules: undefined }, apps.app);
  apps.app.target.startOn({ kind: 'emulator' });
  const [request, setRequest] = createSignal<FirmwareRequest>();
  const backToProfile = vi.fn();
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(AppProvider, {
        app: apps.app,
        firmware,
        get children() {
          return createComponent(FirmwareWorkspace, {
            shown: true,
            host,
            get request() {
              return request();
            },
            imageFor: () => Promise.resolve(undefined),
            settings: () => {},
            backToProfile: () => void backToProfile(),
          });
        },
      }),
    root,
  );
  cleanups.push(() => {
    dispose();
    root.remove();
  });

  // by role and accessible name; what is in a hidden tab does not count
  const all = (role: string, name?: string) =>
    Array.from(
      root.querySelectorAll<HTMLElement>(role === 'button' ? 'button:not([role])' : `[role="${role}"]`),
    ).filter(
      (element) =>
        (name === undefined || element.textContent === name) &&
        !element.closest('[style*="display: none"]') &&
        !element.closest('[hidden]'),
    );
  const get = (role: string, name?: string) => {
    const found = all(role, name);
    expect(found, `${role} ${name ?? ''}`).toHaveLength(1);
    return found[0];
  };
  async function startFlash() {
    firmware.state.setRestore(true);
    firmware.state.setPrepared({ kind: 'ready', name: 'stock.syx', size: 1000, p: stock });
    await vi.waitFor(() => expect(get('button', 'Restore Stock on Emulator')).toHaveProperty('disabled', false));
    get('button', 'Restore Stock on Emulator').click();
    await vi.waitFor(() => expect(report).toBeDefined());
  }
  const send = (sent: number) =>
    report({ phase: 'sending', sent, total: 1000, startedMs: 0, nowMs: 1000, unit: 'bytes' });
  const progress = () => get('progressbar').getAttribute('aria-valuenow');
  return {
    root,
    get,
    all,
    setRequest,
    backToProfile,
    startFlash,
    send,
    progress,
    finish: (state: FlashState) => finish(state),
    fail: (error: Error) => fail(error),
    signal: () => signal,
  };
}

test.each(['finishes', 'fails'] as const)('a flash that %s while the Catalog tab is open', async (end) => {
  const page = mount();
  await page.startFlash();
  page.send(250);
  expect(page.progress()).toBe('25');

  page.get('radio', 'Catalog').click();
  expect(page.all('progressbar')).toHaveLength(0);
  page.send(600);
  expect(page.signal().aborted).toBe(false);
  page.get('radio', 'Flash').click();
  expect(page.progress()).toBe('60');

  page.get('radio', 'Catalog').click();
  if (end === 'finishes') page.finish({ phase: 'done', message: 'Stock firmware is back.', lines: [] });
  else page.fail(new Error('The emulator stopped answering.'));
  // the page reads the state the app holds, so the result is there however late the tab is opened again
  await vi.waitFor(() => expect(page.root.textContent).not.toContain('Cancel'));
  page.get('radio', 'Flash').click();
  await vi.waitFor(() =>
    expect(page.root.textContent).toContain(
      end === 'finishes' ? 'Stock firmware is back.' : 'The emulator stopped answering.',
    ),
  );
  expect(page.all('button', 'Close')).toHaveLength(1);
});

test('a function request opens the catalog with the way back to the profile', async () => {
  const page = mount();
  page.setRequest({ sha256, entry: 4096, path: '/review.html', cpu: 'sharc' });
  expect(page.get('radio', 'Catalog').getAttribute('aria-checked')).toBe('true');
  page.get('button', 'Back to Profile').click();
  expect(page.backToProfile).toHaveBeenCalledOnce();

  page.setRequest({ tab: 'flash' });
  expect(page.get('radio', 'Flash').getAttribute('aria-checked')).toBe('true');
  // a firmware picked from Settings names no function, so there is no profile to go back to
  page.setRequest({ sha256 });
  expect(page.all('button', 'Back to Profile')).toHaveLength(0);
});

test('a host without the catalog offers no tabs', () => {
  const page = mount(false);
  expect(page.all('radiogroup', 'Firmware view')).toHaveLength(0);
  page.setRequest({ sha256 });
  expect(page.root.querySelector('[aria-label="Firmware"]')).not.toBeNull();
});
