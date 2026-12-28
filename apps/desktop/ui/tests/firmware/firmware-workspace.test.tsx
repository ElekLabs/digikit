// @vitest-environment happy-dom
// The Firmware page over a fake host and a fake emulator flash: a flash goes on whatever page is open, and a request from elsewhere in
// the app opens the catalog.
import { Show, createComponent, createSignal } from 'solid-js';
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
import { startProgress } from '@digi/workbench-core/transfer/transfer-core.ts';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';
import TransferPage from '@digi/workbench-core/ui/transfer/TransferPage.tsx';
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
  let fail!: (error: Error) => void;
  let signal!: AbortSignal;
  let flashes = 0;
  const emulatorFlash: EmulatorFlash = {
    status: () => Promise.reject(new Error('not asked')),
    probe: async () => ({ kind: 'connected', d: { port: 'Emulator', model: 'dn2', os: '1.12' } }),
    flash: (_binding, _prepared, abort, progress) =>
      new Promise((_resolve, reject) => {
        flashes++;
        signal = abort;
        report = progress;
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
  // the shell's pages, as far as the Firmware page goes: it is shown, or the Transfer page (or another) is
  const [open, setOpen] = createSignal<'firmware' | 'transfer' | 'other'>('firmware');
  const backToProfile = vi.fn(() => void setOpen('other'));
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(AppProvider, {
        app: apps.app,
        firmware,
        get children() {
          return [
            createComponent(Show, {
              get when() {
                return open() === 'transfer';
              },
              get children() {
                return createComponent(TransferPage, {});
              },
            }),
            createComponent(FirmwareWorkspace, {
              get shown() {
                return open() === 'firmware';
              },
              host,
              get request() {
                return request();
              },
              imageFor: () => Promise.resolve(undefined),
              settings: () => void setOpen('other'),
              backToProfile,
            }),
          ];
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
  const send = (sent: number, flashing = false) =>
    report({ phase: 'sending', sent, flashing, total: 1000, startedMs: 0, nowMs: 1000, unit: 'bytes' });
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
    apps,
    firmware,
    open: setOpen,
    flashes: () => flashes,
    fail: (error: Error) => fail(error),
    signal: () => signal,
  };
}

test('a flash goes on while other pages are open, and the page shows the same run on return', async () => {
  const page = mount();
  await page.startFlash();
  page.send(250);
  expect(page.progress()).toBe('25');
  // what an earlier install left on the Transfer page does not overwrite the flash's progress in the status bar
  page.apps.app.state.setProgress(startProgress([], true));
  page.open('transfer');
  await vi.waitFor(() => expect(page.root.textContent).toContain('Transfer'));
  expect(page.all('progressbar')).toHaveLength(0);
  // an emulator flash reports on its emulator job, which the status bar shows; its target job (the one a hardware flash reports on)
  // gets nothing from the Transfer page
  expect(page.apps.app.jobs.currentJob()).toMatchObject({ group: 'emulator', owner: 'firmware', progress: 0.25 });
  const target = page.apps.app.jobs.jobs().list.find((job) => job.group === 'target');
  expect(target?.owner).toBe('firmware');
  expect(target?.progress).toBeUndefined();
  page.send(600);
  page.open('firmware');
  expect(page.progress()).toBe('60');
  expect(page.all('button', 'Cancel')).toHaveLength(1);

  // no second flash: the page offers none, and asking the state does nothing
  expect(page.all('button', 'Restore Stock on Emulator')).toHaveLength(0);
  await page.firmware.state.startFlash();
  expect(page.flashes()).toBe(1);

  // the Catalog tab's two ways out
  for (const way of ['Firmware Settings', 'Back to Profile']) {
    page.setRequest({ sha256, entry: 4096, path: '/review.html' });
    page.get('button', way).click();
    expect(page.all('progressbar')).toHaveLength(0);
    page.setRequest({ tab: 'flash' });
    page.open('firmware');
    expect(page.progress()).toBe('60');
  }

  expect(page.signal().aborted).toBe(false);
  page.get('button', 'Cancel').click();
  expect(page.signal().aborted).toBe(true);
});

test('a flash that fails while another page is open shows it on return', async () => {
  const page = mount();
  await page.startFlash();
  page.send(250);
  page.open('transfer');
  page.fail(new Error('The emulator stopped answering.'));
  await vi.waitFor(() => expect(page.apps.app.jobs.currentJob()).toBeUndefined());
  page.open('firmware');
  expect(page.root.textContent).toContain('The emulator stopped answering.');
  expect(page.all('button', 'Close')).toHaveLength(1);
});

test('closing the window stops a flash that is sending, but not one the device has accepted', async () => {
  const page = mount();
  await page.startFlash();
  page.send(1000, true);
  page.open('transfer');
  window.dispatchEvent(new Event('pagehide'));
  expect(page.signal().aborted).toBe(false);
  page.send(250);
  window.dispatchEvent(new Event('pagehide'));
  expect(page.signal().aborted).toBe(true);
});

test('a function request opens the catalog with the way back to the profile', async () => {
  const page = mount();
  page.setRequest({ sha256, entry: 4096, path: '/review.html', cpu: 'sharc' });
  expect(page.get('radio', 'Catalog').getAttribute('aria-checked')).toBe('true');
  page.get('button', 'Back to Profile').click();
  expect(page.backToProfile).toHaveBeenCalledOnce();

  page.setRequest({ tab: 'flash' });
  page.open('firmware');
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
