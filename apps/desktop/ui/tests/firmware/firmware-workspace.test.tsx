// @vitest-environment happy-dom
// The Firmware page over a fake host and a fake flash (the emulator's, or a MIDI device's): a flash goes on whatever page is open, and a
// request from elsewhere in the app opens the catalog.
import { fileHashHex, fmtVersion, type DkModule, type DkTransport } from '@digi/dk-session';
import { CAP } from '@digi/dk-session/gen_proto';
import { Show, createComponent, createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import { afterEach, expect, test, vi } from 'vitest';
import { createAssetStatus } from '@digi/workbench-core/assets/asset-status.ts';
import { memoryBlobStore } from '@digi/workbench-core/blob-store.ts';
import { createEdition } from '@digi/workbench-core/edition/edition.ts';
import { createFirmwareApp } from '@digi/workbench-core/firmware/app.ts';
import type { FlashState } from '@digi/workbench-core/firmware/firmware-core.ts';
import { createDeviceChannelFactory } from '@digi/workbench-core/module-ui/device-channel-factory.ts';
import type { PreparedFlash, RpcAction, RpcMachine } from '@digi/workbench-core/patch/patchkit-core.ts';
import { SYSTEM_PACKAGE_PATH } from '@digi/workbench-core/runtime/system-package.ts';
import { createFakeSessions, emptyDeviceSession } from '@digi/workbench-core/transfer/fake-app.ts';
import type { EmulatorFlash, FirmwareEnv } from '@digi/workbench-core/firmware/env.ts';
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

interface MidiDevice {
  env: Partial<FirmwareEnv>;
  session: Record<string, unknown>;
  transport: DkTransport;
  ports(): Promise<string[]>;
}

/** `midi`: the target is that device over MIDI, not the emulator. */
function mount(catalog = true, midi?: MidiDevice) {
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
    midi && createFakeSessions(() => midi.session),
    modules,
  );
  if (midi) Object.assign(apps.app.env.targets, { ports: midi.ports, open: async () => midi.transport });
  const firmware = createFirmwareApp(
    {
      ...apps.firmware.env,
      emulatorFlash: midi ? undefined : emulatorFlash,
      defaultModules: undefined,
      ...midi?.env,
    },
    apps.app,
  );
  apps.app.target.startOn(midi ? { kind: 'midi', port: 'DN2' } : { kind: 'emulator' });
  const [request, setRequest] = createSignal<FirmwareRequest>();
  // the shell's pages, as far as the Firmware page goes: it is shown, or the Transfer page (or another) is
  const [open, setOpen] = createSignal<'firmware' | 'transfer' | 'other'>('firmware');
  const back = vi.fn(() => void setOpen('other'));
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
              get returnTo() {
                const asked = request();
                return asked && asked.tab !== 'flash' && asked.entry !== undefined ? 'Profile' : undefined;
              },
              back,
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
    back,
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
  expect(page.apps.app.jobs.currentJob()).toMatchObject({
    group: 'emulator',
    writesFlash: true,
    progress: 0.25,
  });
  const target = page.apps.app.jobs.jobs().list.find((job) => job.group === 'target');
  expect(target?.writesFlash).toBe(true);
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
  expect(page.back).toHaveBeenCalledOnce();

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

/** A device that takes one Write and one End, restarts (its port goes once) and answers as the new runtime. */
function midiDevice() {
  const runtime = 0x001f00;
  const imageId = '0123456789abcdef';
  const bytes = Uint8Array.of(1, 2, 3);
  const hash = fileHashHex(bytes);
  let answerWrite!: () => void;
  const written = new Promise<void>((resolve) => (answerWrite = resolve));
  let writes = 0;
  const steps: RpcAction[] = [
    { kind: 'send', bytes, timeoutMs: 60_000 },
    { kind: 'ask' },
    { kind: 'send', bytes, timeoutMs: 1000 },
    { kind: 'reboot' },
  ];
  const machine: RpcMachine = {
    next: () => steps.shift()!,
    reply: () => true,
    timeout: () => {},
    confirm: () => {},
    cancel: () => true,
    taken: () => 0,
    free: () => {},
  };
  let restarted = false;
  const install = vi.fn(async () => ['test/module active']);
  const removed = vi.fn(async () => {});
  const device: MidiDevice = {
    env: {
      rpc: async () => machine,
      systemPackage: async () => ({ runtime, bytes, plan: async () => [] }),
      defaultModules: { entries: () => [{ id: 'test/module', summary: 'Module' }], install },
    },
    session: {
      ...emptyDeviceSession(),
      reserveTransport: async () => () => {},
      clock: { now: async () => 0 },
      probe: <T,>(read: () => Promise<T>) => read(),
      rpc: async () => new TextEncoder().encode('1.12\0'),
      info: async () => ({ port: 'dn2', image_id: imageId, runtime, caps: 1 << CAP.MODULES }),
      list: async () => [{ path: SYSTEM_PACKAGE_PATH, size: bytes.length, hash }],
      verify: async () => hash,
      delete: removed,
    },
    transport: {
      send: () => {},
      recv: async () => {
        if (writes++ === 0) await written;
        return bytes;
      },
    },
    ports: async () => {
      // the first read after the End does not list the port: the device restarts
      if (steps.length || restarted) return ['DN2'];
      restarted = true;
      return [];
    },
  };
  const prepared: PreparedFlash = {
    ...stock,
    restore: false,
    imageId,
    runtime: fmtVersion(runtime),
    ends: [stock.image.length],
  };
  return { device, prepared, answerWrite: () => answerWrite(), install, removed };
}

test('a flash of a MIDI device finishes and installs its modules while Transfer is open; module pages write after it', async () => {
  const midi = midiDevice();
  const page = mount(true, midi.device);
  const channel = createDeviceChannelFactory(page.apps.app)({
    target: 'midi:DN2',
    module: { name: 'test/module', index: 0 } as DkModule,
    current: () => true,
  });
  page.firmware.state.setPrepared({
    kind: 'ready',
    name: 'patched.syx',
    size: 1000,
    p: midi.prepared,
  });
  const flashing = page.firmware.state.startFlash();
  await vi.waitFor(() => expect(page.apps.app.jobs.currentJob()?.writesFlash).toBe(true));
  page.open('transfer');

  const refused = 'Wait for Flashing firmware to finish.';
  await expect(channel.removeFile('a.bin')).rejects.toThrow(refused);
  await expect(channel.sendFile(1, 'a.bin', Uint8Array.of(1))).rejects.toThrow(refused);
  expect(await channel.putSetting('gain', Uint8Array.of(1), 1)).toEqual({
    ok: false,
    error: { code: 'busy', message: refused },
  });
  expect(midi.removed).not.toHaveBeenCalled();

  midi.answerWrite();
  await flashing;
  expect(page.firmware.state.run()).toMatchObject({ phase: 'done' });
  expect(midi.install).toHaveBeenCalledWith('device', 'dn2', ['test/module'], expect.any(Function), expect.any(Object));
  expect(page.apps.app.jobs.currentJob()).toBeUndefined();
  await channel.removeFile('a.bin');
  expect(midi.removed).toHaveBeenCalledOnce();
}, 20_000);
