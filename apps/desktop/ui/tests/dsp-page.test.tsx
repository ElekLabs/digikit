// @vitest-environment happy-dom

import type { DkSession } from '@digi/dk-session';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { expect, test, vi } from 'vitest';
import { Suspense, createComponent, createSignal } from 'solid-js';
import type { ProvisionPort } from '@digi/workbench-core/audition/provision.ts';
import { render } from 'solid-js/web';
import DspPage from '../src/dsp/DspPage';
import ComparisonAudio from '../src/dsp/ComparisonAudio';
import { memoryJournal, type TestProjectRecord } from '@digi/workbench-core/audition/test-project.ts';
import TargetTest from '../src/dsp/TargetTest';
import type { AuditionTarget } from '../src/dsp/Audition';

const read = vi.fn<(_root: string, path: string) => Promise<ArrayBuffer>>();
const button = (root: Element, label: string) =>
  Array.from(root.querySelectorAll('button')).find((button) => button.textContent === label)!;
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

test('A/B uses the same playback time and releases both players on disposal', () => {
  const root = document.createElement('div');
  document.body.append(root);
  const position = vi.fn();
  const dispose = render(() => <ComparisonAudio urls={['blob:a', 'blob:b']} position={position} />, root);
  const [left, right] = Array.from(root.querySelectorAll('audio'));
  for (const audio of [left, right]) {
    Object.defineProperty(audio, 'duration', { value: 3 });
    audio.play = vi.fn(async () => {});
    audio.pause = vi.fn();
    audio.load = vi.fn();
    audio.dispatchEvent(new Event('loadedmetadata'));
  }
  const [play, , selectB] = root.querySelectorAll('button');
  play.click();
  left.currentTime = 1.25;
  selectB.click();
  expect(left.pause).toHaveBeenCalledOnce();
  expect(right.currentTime).toBe(1.25);
  expect(right.play).toHaveBeenCalledOnce();
  expect(position).toHaveBeenLastCalledWith(1.25);
  dispose();
  root.remove();
  expect(left.load).toHaveBeenCalledOnce();
  expect(right.load).toHaveBeenCalledOnce();
});

test('audition requires explicit USB audio, retains dry while preparing wet, and clears on target change', async () => {
  const module = 'acme/send-effect';
  const remoteKey = vi.fn(async () => {});
  const start = vi.fn(async () => 1);
  const finishing = vi.fn(async () => {
    const pcm = new DataView(new ArrayBuffer(8));
    pcm.setFloat32(0, 0.5, true);
    pcm.setFloat32(4, -0.5, true);
    return pcm.buffer;
  });
  const saveWav = vi.fn(async (_bytes: Uint8Array, _name: string) => '/saved.wav');
  const session = {
    info: async () => ({ port: registry.runtimeIds[0], fw_id: 'fw-a', image_id: 'image-a' }),
    modules: async () => [{ name: module, rows: 0, effects: [{ running: 2, saved: 2, row: 0 }] }],
    remoteState: async () => ({ enabled: true }),
    remoteKey,
    clock: { pause: async () => {} },
  };
  const target: AuditionTarget = {
    binding: {
      target: { kind: 'midi', port: 'First MIDI port' },
      check: () => {},
      beforeLeave: () => () => true,
      session: async () => session as unknown as DkSession,
    },
    source: {
      kind: 'usb',
      selected: () => ({ inputs: [], choice: 'auto', input: { id: 'host-usb-id', name: 'USB stereo' } }),
    },
    capture: { start, finish: finishing },
    saveWav,
    journal: memoryJournal(),
    quiet: () => () => {},
  };
  const [active, setActive] = createSignal(true);
  const [audition, setAudition] = createSignal(target);
  const root = document.createElement('div');
  document.body.append(root);
  const url = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:audition');
  const dispose = render(
    () => (
      <DspPage
        active={active()}
        fs={{ read }}
        rig={{ listModules: async () => [{ id: module, name: 'FX' }] }}
        audition={audition()}
      />
    ),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.querySelector(`option[value="${module}"]`)).not.toBeNull());
    selectModule(root, module);
    const panel = () => root.querySelector('[aria-label="Selected target audition"]')!;
    await vi.waitFor(() => expect(panel().textContent).toContain('Recording from: USB stereo (USB audio)'));
    expect(panel().querySelector('option[value="host-usb-id"]')).toBeNull();
    const checkbox = panel().querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    checkbox.checked = true;
    checkbox.dispatchEvent(new Event('change', { bubbles: true }));
    expect(button(panel(), 'Record Wet').disabled).toBe(true);
    button(panel(), 'Record Dry').click();
    await vi.waitFor(() => expect(button(panel(), 'Save WAV')).toBeDefined());
    expect(start).toHaveBeenCalledWith({ kind: 'usb', input: 'host-usb-id' });
    expect(panel().textContent).toContain('Peak -6.0 dBFS · RMS -6.0 dBFS');
    expect(remoteKey).toHaveBeenCalledTimes(2);

    setActive(false);
    setActive(true);
    await vi.waitFor(() => expect(button(panel(), 'Record Wet').disabled).toBe(false));
    button(panel(), 'Record Wet').click();
    await vi.waitFor(() => expect(remoteKey).toHaveBeenCalledTimes(4));
    await vi.waitFor(() => expect(button(panel(), 'Save WAV')).toBeDefined());
    button(panel(), 'Save WAV').click();
    const [wav, name] = saveWav.mock.calls[0];
    expect(name).toBe('acme-send-effect-dry.wav');
    expect(new TextDecoder().decode(wav.slice(0, 4))).toBe('RIFF');
    expect(new DataView(wav.buffer).getFloat32(48, true)).toBe(-0.5);

    setAudition({
      ...target,
      binding: { ...target.binding, target: { kind: 'midi', port: 'Second MIDI port' } },
      source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto' }) },
    });
    expect(panel().textContent).toContain('No USB audio input matches Second MIDI port');
    expect(button(panel(), 'Save WAV')).toBeUndefined();
    expect(button(panel(), 'Record Wet')).toBeUndefined();
  } finally {
    dispose();
    root.remove();
    url.mockRestore();
  }
});

/** The target test on a device whose session fails, under a Suspense that shows if a read suspends. */
function renderOfflineTargetTest(readJournal: () => Promise<TestProjectRecord | undefined>, provision?: ProvisionPort) {
  const target: AuditionTarget = {
    binding: {
      target: { kind: 'midi', port: 'MIDI port' },
      check: () => {},
      beforeLeave: () => () => true,
      session: async () => {
        throw new Error('Offline');
      },
    },
    source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto' }) },
    capture: { start: vi.fn(), finish: vi.fn() },
    saveWav: vi.fn(),
    quiet: () => () => {},
    journal: { read: readJournal, write: vi.fn(), clear: vi.fn() },
  };
  const root = document.createElement('div');
  document.body.append(root);
  // createComponent, not JSX: its result is typed
  const dispose = render(
    () =>
      createComponent(Suspense, {
        fallback: 'suspended',
        get children() {
          return createComponent(TargetTest, {
            target,
            source: { kind: 'usb', input: 'usb' },
            module: 'acme/fx',
            busy: false,
            beginOperation: () => () => {},
            renderTakes: () => null,
            provision,
          });
        },
      }),
    root,
  );
  return { root, dispose };
}

test('the target test shows a failed device read as an error, not as still loading', async () => {
  const offline = async () => {
    throw new Error('Offline');
  };
  const { root, dispose } = renderOfflineTargetTest(async () => undefined, {
    rows: offline,
    install: offline,
    addToBootSelection: offline,
  });
  try {
    await vi.waitFor(() => expect(root.textContent).toContain('Device modules failed to read. Offline'));
    await vi.waitFor(() => expect(root.textContent).toContain('not readable'));
    expect(root.textContent).not.toContain('Checking device modules');
    expect(button(root, 'Run Target Test').disabled).toBe(true);
  } finally {
    dispose();
    root.remove();
  }
});

test('the target test keeps its content, and offers no action, while its journal is read again', async () => {
  const left = { testSlot: -1, device: 'other', originalSlot: 0, slots: [] } as unknown as TestProjectRecord;
  let finish!: () => void;
  const reread = new Promise<undefined>((resolve) => (finish = () => resolve(undefined)));
  const journalRead = vi
    .fn<() => Promise<TestProjectRecord | undefined>>()
    .mockResolvedValueOnce(left)
    .mockReturnValue(reread);
  const { root, dispose } = renderOfflineTargetTest(journalRead);
  const restore = () =>
    Array.from(root.querySelectorAll('button')).find((b) => b.textContent.startsWith('Restore original project'));
  try {
    await vi.waitFor(() => expect(restore()).toBeDefined());
    restore()!.click();
    await vi.waitFor(() => expect(journalRead).toHaveBeenCalledTimes(2));
    expect(root.textContent).toContain('An earlier run left');
    expect(restore()!.disabled).toBe(true);
    expect(button(root, 'Run Target Test').disabled).toBe(true);
    finish();
    await vi.waitFor(() => expect(restore()).toBeUndefined());
  } finally {
    dispose();
    root.remove();
  }
});

test('the picker refreshes on opening and shows catalog failures', async () => {
  const module = { id: 'acme/short-delay', name: 'Short Delay' };
  const [active, setActive] = createSignal(false);
  const listModules = vi.fn<() => Promise<{ id: string; name: string }[]>>();
  const root = document.createElement('div');
  document.body.append(root);
  listModules.mockResolvedValueOnce([]).mockRejectedValueOnce(new Error('Checkout missing'));
  listModules.mockResolvedValueOnce([module]);
  const dispose = render(() => <DspPage active={active()} fs={{ read }} rig={{ listModules }} />, root);
  expect(listModules).not.toHaveBeenCalled();
  setActive(true);
  expect(root.textContent).toContain('Loading modules…');
  await vi.waitFor(() => expect(root.textContent).toContain('No source machines or effects'));
  setActive(false);
  setActive(true);
  await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toContain('Checkout missing'));
  setActive(false);
  setActive(true);
  await vi.waitFor(() => expect(root.textContent).toContain(`${module.name} (${module.id})`));
  dispose();
  root.remove();
});

test('runs a prepared fixture for a source module', async () => {
  const module = { id: 'acme/new-machine', name: 'New Machine' };
  const device = registry.devices.find(({ acceptance }) => acceptance)!.id;
  const runFixture = vi.fn().mockImplementation(async (_module, _device, { onProgress }) => {
    onProgress('Booting a private fixture');
    return { folder: '/fixture', outcome: 'fail', detail: 'Wet capture is silent.' };
  });
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => (
      <DspPage
        active
        fixtureEmulator
        fixtureDevice={device}
        fs={{ read: async () => new ArrayBuffer(0) }}
        rig={{ listModules: async () => [module] }}
        runFixture={runFixture}
      />
    ),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.textContent).toContain(module.name));
    selectModule(root, module.id);
    button(root, 'Run Target Test').click();
    await vi.waitFor(() => expect(root.textContent).toContain('Wet capture is silent.'));
    expect(root.textContent).toContain('/fixture');
    expect(runFixture).toHaveBeenCalledWith(
      module.id,
      device,
      expect.objectContaining({ signal: expect.any(AbortSignal) }),
    );
  } finally {
    dispose();
    root.remove();
  }
});

test('cancelling a running target test aborts it and shows the outcome', async () => {
  const module = { id: 'acme/new-machine', name: 'New Machine' };
  const device = registry.devices.find(({ acceptance }) => acceptance)!.id;
  const runFixture = vi.fn().mockImplementation(
    (_module, _device, { signal, onProgress }: { signal: AbortSignal; onProgress(line: string): void }) =>
      new Promise((resolve) => {
        onProgress('Booting a private fixture');
        signal.addEventListener('abort', () =>
          resolve({ folder: '/fixture', outcome: 'fail', detail: 'Target fixture cancelled.' }),
        );
      }),
  );
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => (
      <DspPage
        active
        fixtureEmulator
        fixtureDevice={device}
        fs={{ read: async () => new ArrayBuffer(0) }}
        rig={{ listModules: async () => [module] }}
        runFixture={runFixture}
      />
    ),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.textContent).toContain(module.name));
    selectModule(root, module.id);
    button(root, 'Run Target Test').click();
    await vi.waitFor(() => expect(root.textContent).toContain('Booting a private fixture'));
    button(root, 'Cancel').click();
    await vi.waitFor(() => expect(root.textContent).toContain('Target fixture cancelled.'));
    expect(root.textContent).not.toContain('Booting a private fixture');
  } finally {
    dispose();
    root.remove();
  }
});

test('a workspace with a saved report shows its module, and Save keeps the selection', async () => {
  const [workspace, setWorkspace] = createSignal(savedWorkspace('/selection', 'selected/fx', `dsp/${'a'.repeat(64)}`));
  const saveDsp = vi.fn().mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('Disk full'));
  const listModules = vi.fn().mockResolvedValue([{ id: 'another/fx', name: 'Another Effect' }]);
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => <DspPage active fs={{ read }} workspace={workspace()} saveDsp={saveDsp} rig={{ listModules }} />,
    root,
  );
  const select = root.querySelector('select')!;
  expect(select.value).toBe('selected/fx');
  await vi.waitFor(() => expect(select.selectedOptions[0]?.textContent).toContain('(unavailable)'));
  const save = button(root, 'Save to Workspace');
  save.click();
  await vi.waitFor(() => expect(root.textContent).toContain('DSP selection saved to the workspace.'));
  expect(saveDsp).toHaveBeenCalledWith('selected/fx');
  setWorkspace(savedWorkspace('/other', 'new/fx'));
  expect(select.value).toBe('new/fx');
  expect(root.textContent).not.toContain('DSP selection saved');
  selectModule(root, 'another/fx');
  save.click();
  await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toContain('Disk full'));
  expect(saveDsp).toHaveBeenLastCalledWith('another/fx');
  dispose();
  root.remove();
});
