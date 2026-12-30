// @vitest-environment happy-dom

import { setImmediate } from 'node:timers/promises';
import { createHash } from 'node:crypto';
import type { DkSession } from '@digi/dk-session';
import type { DspQualityProgress } from '@digi/workbench-core/host/dsp-quality.ts';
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

const pickFolder = vi.fn<() => Promise<string | null>>();
const read = vi.fn<(_root: string, path: string) => Promise<ArrayBuffer>>();
const encoded = (value: unknown) => new TextEncoder().encode(JSON.stringify(value)).buffer;
const button = (root: Element, label: string) =>
  Array.from(root.querySelectorAll('button')).find((button) => button.textContent === label)!;
const moduleReport = (root: Element) => root.querySelector('[aria-label="Report summary"] h3')?.textContent;
function selectModule(root: Element, module: string) {
  const select = root.querySelector('select')!;
  expect(select.disabled).toBe(false);
  select.value = module;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  expect(select.value).toBe(module);
}
const wav = `quality-media/audio-${'a'.repeat(64)}.wav`;
const quality = (module: string) => ({
  schema: 'dk.module-quality/1',
  module,
  scope: 'declarative SHARC rig checks',
  sampleRate: 48000,
  outcome: 'fail',
  files: [],
  diagnostics: ['Example <script>bad</script>'],
  comparisons: [
    {
      file: '../external.json',
      baseline: { file: '../../dry.wav', wav },
      candidate: { file: '../../wet.wav' },
      plots: [],
    },
  ],
});
const reportBytes = (module: string) => encoded({ ...quality(module), comparisons: [] });
const savedFolder = (bytes: ArrayBuffer) => `dsp/${createHash('sha256').update(new Uint8Array(bytes)).digest('hex')}`;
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

test('shows baseline conformance independently of the module cases in a saved report', async () => {
  const root = document.createElement('div');
  document.body.append(root);
  const baselineCase = { case: 'all-max/noise', device: 'fx', tap: 'fx-master', status: 'fail', checks: [] };
  const bytes = encoded({
    ...quality('some/fx'),
    baseline: { status: 'fail', cases: [baselineCase] },
    files: [{ file: 'module.toml', cases: [{ ...baselineCase, case: 'module behavior', status: 'pass' }] }],
    comparisons: [],
  });
  const workspace = savedWorkspace('/session', 'some/fx', savedFolder(bytes));
  const dispose = render(
    () => <DspPage active fs={{ pickFolder, read: async () => bytes }} workspace={workspace} openTransfer={() => {}} />,
    root,
  );
  const section = (label: string) => root.querySelector(`section[aria-label="${label}"]`);
  await vi.waitFor(() => expect(section('Baseline conformance')?.textContent).toContain('all-max/noise'));
  expect(section('Baseline conformance')?.textContent).toContain('0 / 1 cases passed');
  expect(section('Module-specific checks')?.textContent).toContain('module behavior');
  expect(section('Listening comparisons')?.textContent).toContain('No listening comparison');
  dispose();
  root.remove();
});

test('the report remains open when the page hides and late media reads cannot create URLs', async () => {
  const url = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:preview');
  const [active, setActive] = createSignal(true);
  const root = document.createElement('div');
  document.body.append(root);
  let release!: (bytes: ArrayBuffer) => void;
  const delayed = new Promise<ArrayBuffer>((resolve) => (release = resolve));
  pickFolder.mockResolvedValueOnce('/picked').mockResolvedValueOnce(null);
  read.mockImplementation((_root, path) =>
    path.endsWith('.wav') ? delayed : Promise.resolve(encoded(quality('some/fx'))),
  );
  const dispose = render(() => <DspPage active={active()} fs={{ pickFolder, read }} openTransfer={() => {}} />, root);
  root.querySelector<HTMLButtonElement>('button')!.click();
  await vi.waitFor(() => expect(root.textContent).toContain('some/fx'));
  expect(root.textContent).toContain('Baseline conformance was not run in this report.');
  expect(root.querySelector('script')).toBeNull();
  await vi.waitFor(() => expect(read.mock.calls.some(([, path]) => path === wav)).toBe(true));
  setActive(false);
  expect(root.textContent).not.toContain('some/fx');

  const bytes = new Uint8Array(44);
  bytes.set(new TextEncoder().encode('RIFF'));
  bytes.set(new TextEncoder().encode('WAVE'), 8);
  release(bytes.buffer);
  await delayed;
  await setImmediate();
  expect(url).not.toHaveBeenCalled();

  setActive(true);
  expect(root.textContent).toContain('some/fx');
  root.querySelector<HTMLButtonElement>('button')!.click();
  await vi.waitFor(() => expect(root.querySelector<HTMLButtonElement>('button')!.disabled).toBe(false));
  expect(root.textContent).toContain('some/fx');
  dispose();
  root.remove();
  url.mockRestore();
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
        fs={{ pickFolder, read }}
        rig={{
          listModules: async () => [{ id: module, name: 'FX' }],
          listReports: async () => [],
          run: async () => ({ folder: '' }),
        }}
        audition={audition()}
        openTransfer={() => {}}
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

test('the picker refreshes on opening, shows catalog failures, and runs the selected module', async () => {
  const module = { id: 'acme/short-delay', name: 'Short Delay' };
  const [active, setActive] = createSignal(false);
  const listModules = vi.fn<() => Promise<{ id: string; name: string }[]>>();
  const run = vi.fn().mockResolvedValue({ folder: '/generated' });
  const fs = {
    pickFolder: vi.fn(),
    read: vi.fn().mockResolvedValue(reportBytes(module.id)),
  };
  const root = document.createElement('div');
  document.body.append(root);
  listModules.mockResolvedValueOnce([]).mockRejectedValueOnce(new Error('Checkout missing'));
  listModules.mockResolvedValueOnce([module]);
  const dispose = render(
    () => (
      <DspPage
        active={active()}
        fs={fs}
        rig={{ listModules, listReports: async () => [], run }}
        openTransfer={() => {}}
      />
    ),
    root,
  );
  expect(listModules).not.toHaveBeenCalled();
  setActive(true);
  expect(root.textContent).toContain('Loading modules…');
  await vi.waitFor(() => expect(root.textContent).toContain('No source machines or effects'));
  expect(button(root, 'Run Rig Report').disabled).toBe(true);
  setActive(false);
  setActive(true);
  await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toContain('Checkout missing'));
  button(root, 'Refresh Modules').click();
  await vi.waitFor(() => expect(root.textContent).toContain(`${module.name} (${module.id})`));
  selectModule(root, module.id);
  button(root, 'Run Rig Report').click();
  await vi.waitFor(() => expect(moduleReport(root)).toBe(module.id));
  expect(run).toHaveBeenCalledWith(module.id, expect.any(Function));
  dispose();
  root.remove();
});

test('runs a prepared fixture for a source module without declarative rig cases', async () => {
  const module = { id: 'acme/new-machine', name: 'New Machine', hasRigCases: false };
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
        fs={{ pickFolder, read: async () => new ArrayBuffer(0) }}
        rig={{ listModules: async () => [module], listReports: async () => [], run: vi.fn() }}
        runFixture={runFixture}
        openTransfer={() => {}}
      />
    ),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.textContent).toContain(module.name));
    selectModule(root, module.id);
    expect(button(root, 'Run Rig Report').disabled).toBe(true);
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
  const module = { id: 'acme/new-machine', name: 'New Machine', hasRigCases: false };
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
        fs={{ pickFolder, read: async () => new ArrayBuffer(0) }}
        rig={{ listModules: async () => [module], listReports: async () => [], run: vi.fn() }}
        runFixture={runFixture}
        openTransfer={() => {}}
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

test('a workspace saves a selection before a run and restores its report after a switch', async () => {
  const old = encoded(quality('old/fx'));
  const moved = encoded(quality('new/fx'));
  let release!: (bytes: ArrayBuffer) => void;
  const delayed = new Promise<ArrayBuffer>((resolve) => (release = resolve));
  const fs = {
    pickFolder: vi.fn().mockResolvedValue('/picked'),
    read: vi.fn((root: string, name: string) => {
      if (!name.endsWith('quality.json')) return Promise.reject(new Error('Unavailable'));
      return root === '/old' ? delayed : Promise.resolve(moved);
    }),
  };
  const [workspace, setWorkspace] = createSignal(savedWorkspace('/selection', 'selected/fx'));
  const saveDsp = vi.fn().mockResolvedValue(undefined);
  const runRig = vi.fn();
  const listModules = vi.fn().mockResolvedValue([{ id: 'another/fx', name: 'Another Effect' }]);
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => (
      <DspPage
        active
        fs={fs}
        workspace={workspace()}
        saveDsp={saveDsp}
        rig={{ listModules, listReports: async () => [], run: runRig }}
        openTransfer={() => {}}
      />
    ),
    root,
  );
  const select = root.querySelector('select')!;
  expect(select.value).toBe('selected/fx');
  const save = button(root, 'Save to Workspace');
  save.click();
  await vi.waitFor(() => expect(root.textContent).toContain('DSP selection saved to the workspace.'));
  expect(saveDsp).toHaveBeenCalledWith('selected/fx', undefined);
  setWorkspace(savedWorkspace('/old', 'old/fx', savedFolder(old)));
  await vi.waitFor(() =>
    expect(fs.read).toHaveBeenCalledWith('/old', `${savedFolder(old)}/quality.json`, expect.any(Number)),
  );
  setWorkspace(savedWorkspace('/moved', 'new/fx', savedFolder(moved)));
  await vi.waitFor(() => expect(moduleReport(root)).toBe('new/fx'));
  expect(select.value).toBe('new/fx');
  expect(select.selectedOptions[0]?.textContent).toContain('(unavailable)');
  expect(button(root, 'Run Rig Report').disabled).toBe(true);
  expect(fs.read).toHaveBeenCalledWith('/moved', `${savedFolder(moved)}/quality.json`, expect.any(Number));
  release(old);
  await delayed;
  await setImmediate();
  expect(moduleReport(root)).toBe('new/fx');
  expect(runRig).not.toHaveBeenCalled();
  save.click();
  await vi.waitFor(() => expect(saveDsp).toHaveBeenLastCalledWith('new/fx', undefined));
  await vi.waitFor(() => expect(save.disabled).toBe(false));
  selectModule(root, 'another/fx');
  expect(moduleReport(root)).toBeUndefined();
  expect(root.querySelector('[aria-label="Module report"] h3')?.textContent).toBe('another/fx');
  await vi.waitFor(() => expect(root.textContent).toContain('No DSP report open for this module.'));
  save.click();
  await vi.waitFor(() => expect(saveDsp).toHaveBeenLastCalledWith('another/fx', undefined));
  await vi.waitFor(() => expect(save.disabled).toBe(false));
  selectModule(root, 'new/fx');
  expect(moduleReport(root)).toBe('new/fx');
  save.click();
  await vi.waitFor(() =>
    expect(saveDsp).toHaveBeenLastCalledWith('new/fx', {
      folder: `/moved/${savedFolder(moved)}`,
      sha256: savedFolder(moved).slice(4),
    }),
  );
  await vi.waitFor(() => expect(save.disabled).toBe(false));
  button(root, 'Open Report Folder').click();
  expect(fs.pickFolder).toHaveBeenCalledWith(expect.objectContaining({ start: `/moved/${savedFolder(moved)}` }));
  await vi.waitFor(() => expect(fs.read).toHaveBeenCalledWith('/picked', 'quality.json', expect.any(Number)));
  await vi.waitFor(() => expect(save.disabled).toBe(false));
  save.click();
  await vi.waitFor(() =>
    expect(saveDsp).toHaveBeenLastCalledWith('new/fx', { folder: '/picked', sha256: savedFolder(moved).slice(4) }),
  );
  dispose();
  root.remove();
});

test('live rig progress follows its module and yields to the saved report when the run completes', async () => {
  const a = { id: 'acme/a', name: 'Effect A' };
  const b = { id: 'acme/b', name: 'Effect B' };
  let finishRun!: (result: { folder: string }) => void;
  let receive!: (event: DspQualityProgress) => void;
  let finishRead!: (bytes: ArrayBuffer) => void;
  const delayed = new Promise<{ folder: string }>((resolve) => (finishRun = resolve));
  const generated = new Promise<ArrayBuffer>((resolve) => (finishRead = resolve));
  const previous = { folder: '/previous/b', modifiedAtMs: 1, outcome: 'pass' as const };
  const rig = {
    listModules: vi.fn().mockResolvedValue([a, b]),
    listReports: async (module: string) => (module === b.id ? [previous] : []),
    run: vi.fn((_module: string, onProgress?: (event: DspQualityProgress) => void) => {
      receive = onProgress!;
      return delayed;
    }),
  };
  const fs = {
    pickFolder: vi.fn(),
    read: vi.fn((folder: string) =>
      folder === previous.folder
        ? Promise.resolve(encoded({ ...quality(b.id), scope: 'Earlier report', outcome: 'pass', comparisons: [] }))
        : generated,
    ),
  };
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(() => <DspPage active fs={fs} rig={rig} openTransfer={() => {}} />, root);
  const live = () => root.querySelector('[aria-label="Live rig report"]');
  const baseline = () => live()?.querySelector('[aria-label="Baseline conformance"]');
  const authored = () => live()?.querySelector('[aria-label="Module-specific checks"]');
  try {
    await vi.waitFor(() => expect(root.textContent).toContain(a.name));
    selectModule(root, a.id);
    button(root, 'Run Rig Report').click();
    expect(rig.run).toHaveBeenCalledWith(a.id, expect.any(Function));
    expect(root.textContent).toContain('Running SHARC rig checks');
    receive({ type: 'stage', stage: 'preparing' });
    expect(live()?.textContent).toContain('Preparing SHARC rig');
    receive({ type: 'stage', stage: 'baseline' });
    receive({
      type: 'caseList',
      section: 'baseline',
      cases: [
        {
          id: 'baseline-noise',
          name: 'All-max noise',
          device: 'dn2',
          tap: 'fx-master',
          totalBlocks: 64,
          checkNames: ['hook health', 'master peak', 'instruction budget'],
        },
      ],
    });
    const caseRow = baseline()?.querySelector('details');
    expect(caseRow?.textContent).toContain('Queued');
    receive({ type: 'caseStarted', id: 'baseline-noise' });
    receive({ type: 'blockProgress', id: 'baseline-noise', completed: 12, total: 64 });
    expect(baseline()?.querySelector('details')).toBe(caseRow);
    expect(caseRow?.textContent).toContain('12 / 64 blocks');
    expect(caseRow?.textContent).toContain('Pending');
    expect(caseRow?.textContent).not.toContain('Not run');

    selectModule(root, b.id);
    await vi.waitFor(() => expect(moduleReport(root)).toBe(b.id));
    expect(root.textContent).toContain('Earlier report');
    expect(live()).toBeNull();
    receive({
      type: 'caseFinished',
      id: 'baseline-noise',
      result: {
        case: 'All-max noise',
        device: 'dn2',
        tap: 'fx-master',
        status: 'fail',
        checks: [{ kind: 'hook health', ok: false, observed: { guardFaults: 1 }, expected: { guardFaults: 0 } }],
      },
    });
    selectModule(root, a.id);
    expect(moduleReport(root)).toBeUndefined();
    expect(baseline()?.textContent).toContain('1 / 1 cases finished');
    expect(baseline()?.textContent).toContain('master peak Not run');
    expect(baseline()?.textContent).toContain('instruction budget Not run');
    expect(baseline()?.querySelector('.dsp-measurements')?.textContent).toContain('"guardFaults": 1');
    expect(baseline()?.querySelector('.dsp-measurements')?.textContent).toContain('"guardFaults": 0');

    receive({ type: 'stage', stage: 'moduleChecks' });
    receive({
      type: 'caseList',
      section: 'moduleChecks',
      cases: [{ id: 'decay', name: 'Tail decay', checkNames: ['rms', 'rms'] }],
    });
    receive({ type: 'caseStarted', id: 'decay' });
    receive({ type: 'checkFinished', id: 'decay', index: 1, check: { kind: 'rms', ok: true, observed: 0.2 } });
    expect(authored()?.querySelector('.dsp-measurements')?.textContent).toContain('0.2');
    expect(authored()?.textContent).toContain('Pending');
    expect(authored()?.textContent).toContain('0 / 1 cases finished');

    receive({ type: 'stage', stage: 'writing' });
    finishRun({ folder: '/generated/a' });
    await vi.waitFor(() => expect(fs.read).toHaveBeenCalledWith('/generated/a', 'quality.json', expect.any(Number)));
    receive({ type: 'stage', stage: 'baseline' });
    expect(live()?.textContent).toContain('Writing DSP report');
    expect(moduleReport(root)).toBeUndefined();
    finishRead(reportBytes(a.id));
    await vi.waitFor(() => expect(moduleReport(root)).toBe(a.id));
    expect(live()).toBeNull();

    selectModule(root, b.id);
    button(root, 'Run Rig Report').click();
    await vi.waitFor(() =>
      expect(root.querySelector('[role="alert"]')?.textContent).toContain(`Expected a report for ${b.id}`),
    );
    expect(moduleReport(root)).toBe(b.id);

    let rejectRun!: (error: Error) => void;
    rig.run.mockImplementationOnce(() => new Promise((_resolve, reject) => (rejectRun = reject)));
    button(root, 'Run Rig Report').click();
    expect(root.textContent).not.toContain(`Expected a report for ${b.id}`);
    selectModule(root, a.id);
    expect(root.textContent).toContain(`Running rig for ${b.id}`);
    rejectRun(new Error('Could not write quality.json'));
    await vi.waitFor(() => expect(button(root, 'Run Rig Report').disabled).toBe(false));
    expect(root.textContent).not.toContain('Could not write quality.json');
    selectModule(root, b.id);
    expect(root.querySelector('[role="alert"]')?.textContent).toContain('Could not write quality.json');
    expect(moduleReport(root)).toBe(b.id);
  } finally {
    dispose();
    root.remove();
  }
});

test('imports load under their report module and cannot update a replacement workspace', async () => {
  const a = { id: 'acme/a', name: 'Effect A' };
  const b = { id: 'acme/b', name: 'Effect B' };
  let finishFirst!: (bytes: ArrayBuffer) => void;
  let finishSecond!: (bytes: ArrayBuffer) => void;
  const first = new Promise<ArrayBuffer>((resolve) => (finishFirst = resolve));
  const second = new Promise<ArrayBuffer>((resolve) => (finishSecond = resolve));
  const [workspace, setWorkspace] = createSignal(savedWorkspace('/original', a.id));
  const rig = { listModules: vi.fn().mockResolvedValue([a, b]), listReports: async () => [], run: vi.fn() };
  const fs = {
    pickFolder: vi.fn().mockResolvedValueOnce('/picked/b').mockResolvedValueOnce('/picked/a'),
    read: vi.fn().mockReturnValueOnce(first).mockReturnValueOnce(second),
  };
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => <DspPage active fs={fs} rig={rig} workspace={workspace()} openTransfer={() => {}} />,
    root,
  );
  await vi.waitFor(() => expect(root.textContent).toContain(b.name));
  const open = button(root, 'Open Report Folder');
  open.click();
  await vi.waitFor(() => expect(fs.read).toHaveBeenCalledWith('/picked/b', 'quality.json', expect.any(Number)));
  selectModule(root, b.id);
  finishFirst(reportBytes(b.id));
  await vi.waitFor(() => expect(moduleReport(root)).toBe(b.id));
  selectModule(root, a.id);
  expect(moduleReport(root)).toBeUndefined();

  open.click();
  expect(fs.pickFolder).toHaveBeenLastCalledWith(expect.objectContaining({ start: null }));
  await vi.waitFor(() => expect(fs.read).toHaveBeenCalledWith('/picked/a', 'quality.json', expect.any(Number)));
  setWorkspace(savedWorkspace('/replacement', a.id));
  finishSecond(reportBytes(a.id));
  await second;
  await setImmediate();
  expect(moduleReport(root)).toBeUndefined();
  selectModule(root, b.id);
  expect(moduleReport(root)).toBeUndefined();
  dispose();
  root.remove();
});

test('DSP report history loads the newest report and preserves explicit choices across module changes', async () => {
  const a = { id: 'acme/a', name: 'Effect A' };
  const b = { id: 'acme/b', name: 'Effect B' };
  const first = { folder: '/runs/old', modifiedAtMs: 1, outcome: 'pass' as const };
  const latest = { folder: '/runs/latest', modifiedAtMs: 2, outcome: 'pass' as const };
  const invalid = { folder: '/runs/invalid', modifiedAtMs: 3, outcome: 'pass' as const };
  const generated = { folder: '/runs/generated', modifiedAtMs: 3, outcome: 'fail' as const };
  const other = { folder: '/runs/other', modifiedAtMs: 4, outcome: 'pass' as const };
  const listReports = vi.fn(async (module: string) => (module === a.id ? [invalid, latest, first] : [other]));
  const run = vi.fn(async () => generated);
  const fs = {
    pickFolder: vi.fn().mockResolvedValue('/imported'),
    read: vi.fn((folder: string) =>
      Promise.resolve(
        encoded({
          ...quality(folder === other.folder ? b.id : a.id),
          scope: folder,
          comparisons: [],
          files: folder === invalid.folder ? [null] : [],
        }),
      ),
    ),
  };
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => (
      <DspPage active fs={fs} rig={{ listModules: async () => [a, b], listReports, run }} openTransfer={() => {}} />
    ),
    root,
  );
  const history = () => root.querySelectorAll<HTMLSelectElement>('select')[1];
  const summary = () => root.querySelector('[aria-label="Report summary"]')?.textContent;
  try {
    await vi.waitFor(() => expect(root.textContent).toContain(a.name));
    expect(history()).toBeUndefined();
    selectModule(root, a.id);
    await vi.waitFor(() => expect(summary()).toContain(latest.folder));
    expect(history().value).toBe(latest.folder);
    history().value = first.folder;
    history().dispatchEvent(new Event('change', { bubbles: true }));
    await vi.waitFor(() => expect(summary()).toContain(first.folder));

    selectModule(root, b.id);
    await vi.waitFor(() => expect(summary()).toContain(other.folder));
    expect(Array.from(history().options, ({ value }) => value)).toEqual([other.folder]);
    selectModule(root, a.id);
    await vi.waitFor(() => expect(history()?.value).toBe(first.folder));
    expect(summary()).toContain(first.folder);

    button(root, 'Open Report Folder').click();
    await vi.waitFor(() => expect(history().value).toBe('/imported'));
    expect(summary()).toContain('/imported');

    // Even if the post-run history snapshot has yet to see the new folder, keep it selected.
    button(root, 'Run Rig Report').click();
    await vi.waitFor(() => expect(summary()).toContain(generated.folder));
    await vi.waitFor(() => expect(history()?.value).toBe(generated.folder));
    expect(listReports.mock.calls.filter(([module]) => module === a.id)).toHaveLength(3);
  } finally {
    dispose();
    root.remove();
  }
});

test('a late history lookup cannot replace the saved report in a different workspace', async () => {
  const module = { id: 'acme/delay', name: 'Delay' };
  const bytes = reportBytes(module.id);
  const [workspace, setWorkspace] = createSignal(savedWorkspace('/original', module.id));
  let resolveHistory!: (result: { folder: string; modifiedAtMs: number; outcome: 'pass' }[]) => void;
  const pending = new Promise<Parameters<typeof resolveHistory>[0]>((resolve) => (resolveHistory = resolve));
  const report = { folder: '/runs/latest', modifiedAtMs: 1, outcome: 'pass' as const };
  const listReports = vi.fn().mockReturnValueOnce(pending).mockResolvedValue([report]);
  const fs = { pickFolder: vi.fn(), read: vi.fn().mockResolvedValue(bytes) };
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () => (
      <DspPage
        active
        fs={fs}
        rig={{ listModules: async () => [module], listReports, run: vi.fn() }}
        workspace={workspace()}
        openTransfer={() => {}}
      />
    ),
    root,
  );
  try {
    await vi.waitFor(() => expect(listReports).toHaveBeenCalledWith(module.id));
    setWorkspace(savedWorkspace('/replacement', module.id, savedFolder(bytes)));
    await vi.waitFor(() => expect(moduleReport(root)).toBe(module.id));
    resolveHistory([{ ...report, folder: '/runs/stale' }]);
    await pending;
    await setImmediate();
    const history = root.querySelectorAll<HTMLSelectElement>('select')[1];
    expect(history.value).toBe(`/replacement/${savedFolder(bytes)}`);
    expect(Array.from(history.options, ({ value }) => value)).toEqual([history.value, report.folder]);
    expect(fs.read.mock.calls.map(([folder]) => folder)).toEqual(['/replacement']);
  } finally {
    dispose();
    root.remove();
  }
});
