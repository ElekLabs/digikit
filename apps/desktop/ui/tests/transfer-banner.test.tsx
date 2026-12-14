// @vitest-environment happy-dom

// The Transfer page's banner and the Log drawer over one LogStore, driven through ModulesMode's Install button (`install` -> `installOutcome`): a
// refused install shows the same entries in both, the banner offers the recovery from the entry's data, and nothing else words the failure.
import { afterEach, expect, test, vi } from 'vitest';
import { render } from 'solid-js/web';
import AppProvider from '@digi/workbench-core/ui/transfer/AppProvider.tsx';
import TransferPage from '@digi/workbench-core/ui/transfer/TransferPage.tsx';
import { createFakeTransferApp } from '@digi/workbench-core/transfer/fake-app.ts';
import { copyText } from '@digi/workbench-core/log/log-text.ts';
import type { TransferEvent } from '@digi/workbench-core/modules/dktransfer.ts';
import { jobEntry } from '@digi/workbench-core/log/job-entry.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { ServiceRefusal } from '@digi/workbench-core/modules/services.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { createLog } from '../src/log/log';
import type { LogFollow } from '../src/log/log-follow';
import LogPanel from '../src/log/LogPanel';

vi.mock('@digi/workbench-core/ui/components/ModuleFilePreview.tsx', () => ({
  default: () => null,
  previewError: () => '',
}));

const settle = async () => {
  for (let i = 0; i < 8; i++) await new Promise((r) => setTimeout(r, 0));
};
const refusal: ServiceRefusal = { module: 'digikit/mantra', service: 'fx', kind: 'no-port', fw: '1.17' };

let dispose: (() => void) | undefined;
afterEach(() => {
  dispose?.();
  dispose = undefined;
  document.body.replaceChildren();
});

const follow = {
  status: () => ({ emulator: 'off', device: 'off' }),
  modules: () => ({ emulator: [], device: [] }),
  config: () => ({ emulator: undefined, device: undefined }),
  logcfg: () => ({ emulator: undefined, device: undefined }),
  cardlog: () => ({ emulator: undefined, device: undefined }),
} as unknown as LogFollow;

const uncompiled = { id: 'a/x', version: '1', group: 'Tools' as const, needs: [], requires: [] };
type Install = (modules: string[], onEvent: (e: TransferEvent) => void) => Promise<unknown>;

/** The page and the drawer over one log; Install is clicked on the ticked module and `install` is what the device side does. */
async function mount(install: Install) {
  const { log, logWriter, logStore } = createLog(memoryKeyValue(), { shown: () => true, show: () => {} });
  const app = createFakeTransferApp({
    env: {
      library: {
        scan: async () => [{ path: 'modules/x.dkm', size: 0, uncompiled }],
        read: async () => new Uint8Array(),
      },
      log: logStore,
      logJob: (line) => logWriter.logInput(jobEntry(line)),
    },
  });
  app.target.startOn({ kind: 'emulator' });
  (app.backend as { install: Install }).install = install;
  const onEmulator = vi.fn();
  const root = document.createElement('div');
  const drawer = document.createElement('div');
  document.body.append(root, drawer);
  dispose = render(
    () => (
      <>
        <AppProvider app={app}>
          <TransferPage onEmulator={onEmulator} />
        </AppProvider>
        <LogPanel
          host={{} as Host}
          follow={follow}
          log={log}
          close={() => {}}
          emulatorRunning={() => false}
          devicePort={() => undefined}
          toggleKey="Ctrl+J"
        />
      </>
    ),
    root,
  );
  await settle();
  app.state.setBrowsing(false);
  app.state.setTicks(new Set(['a/x']));
  await settle();
  const clickInstall = async () => {
    (root.querySelector('button.act.primary') as HTMLButtonElement).click();
    await settle();
  };
  return { app, root, onEmulator, log, logStore, clickInstall };
}

const refused: Install = async (_modules, onEvent) => {
  onEvent({ event: 'refuse', refusal });
  return { uploaded: [], onCard: [], refused: [refusal], failed: [] };
};
const bannerTexts = (root: HTMLElement) =>
  [...root.querySelectorAll('.err .msg > div[data-level]')].map((n) => n.firstChild?.textContent);

test("a refused install: the banner renders the run's warning and error, once, and the drawer lists the same texts", async () => {
  const { app, root, clickInstall } = await mount(refused);
  await clickInstall();
  const entries = app.state.banner.entries();
  expect(entries.map((e) => e.level)).toEqual(['warn', 'error']);
  expect(bannerTexts(root)).toEqual(entries.map((e) => e.text));
  for (const e of entries) expect(root.querySelector('ol')?.textContent).toContain(e.text);
  // the refusal is shown once: one banner with one recovery button and one Copy, and the modules list has no box of its own
  expect(root.querySelectorAll('.err').length).toBe(1);
  expect(root.querySelectorAll('.refusals').length).toBe(0);
  expect([...root.querySelectorAll('.err button')].filter((b) => b.textContent === 'Open Emulator').length).toBe(1);
  expect([...root.querySelectorAll('.err button')].filter((b) => /copy/i.test(b.textContent ?? '')).length).toBe(1);
  expect(root.querySelector('.err')!.textContent!.split(entries[0]!.text).length - 1).toBe(1);
  expect(root.textContent!.split(entries[0]!.text).length - 1).toBe(2); // the banner and the drawer row
});

test('the recovery button comes from the entry data and opens the page the data names', async () => {
  const { root, onEmulator, clickInstall } = await mount(refused);
  await clickInstall();
  const button = [...root.querySelectorAll('.err button')].find((b) => b.textContent === 'Open Emulator');
  expect(button).toBeDefined();
  (button as HTMLButtonElement).click();
  expect(onEmulator).toHaveBeenCalledOnce();
});

test("Copy puts exactly the banner's entries on the clipboard", async () => {
  const writeText = vi.fn(async () => {});
  vi.stubGlobal('navigator', { clipboard: { writeText } });
  const { app, root, clickInstall } = await mount(refused);
  await clickInstall();
  const copy = [...root.querySelectorAll('.err button')].find((b) => /copy/i.test(b.textContent ?? ''));
  (copy as HTMLButtonElement).click();
  await settle();
  expect(writeText).toHaveBeenCalledWith(copyText(app.state.banner.entries()));
  vi.unstubAllGlobals();
});

test('Clear in the drawer leaves the banner, and 600 lines after the refusal keep it', async () => {
  const { app, root, logStore, clickInstall } = await mount(refused);
  await clickInstall();
  const before = bannerTexts(root);
  expect(before.length).toBe(2);
  for (let i = 0; i < 600; i++) logStore.write({ source: 'app', level: 'info', text: `line ${i}` });
  await settle();
  expect(bannerTexts(root)).toEqual(before);
  ([...document.querySelectorAll('button')].find((b) => b.textContent === 'Clear') as HTMLButtonElement).click();
  await settle();
  expect(logStore.entries()).toEqual([]);
  expect(bannerTexts(root)).toEqual(before);
  expect(app.state.banner.entries().length).toBe(2);
});

test('a cancelled install: the bar says Cancelled, the banner is empty, the drawer has the info line', async () => {
  const { root, logStore, clickInstall } = await mount(async () => {
    throw Object.assign(new Error('cancelled'), { kind: 'cancelled' });
  });
  await clickInstall();
  expect(root.textContent).toContain('Cancelled');
  expect(root.textContent).not.toContain('Failed');
  expect(root.querySelector('.err')).toBeNull();
  expect(logStore.entries().some((e) => e.level === 'info' && e.text.endsWith(': cancelled'))).toBe(true);
});

test('an upload failure with no refusal: an error entry in the banner and in the drawer', async () => {
  const { root, logStore, clickInstall } = await mount(async () => {
    throw new Error('device did not answer');
  });
  await clickInstall();
  const errors = logStore.entries().filter((e) => e.level === 'error');
  expect(errors.length).toBe(1);
  expect(bannerTexts(root)).toEqual([errors[0]!.text]);
  expect(root.querySelector('ol')?.textContent).toContain(errors[0]!.text);
  expect(root.textContent).toContain('Failed');
});
