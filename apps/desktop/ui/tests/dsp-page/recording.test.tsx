// @vitest-environment happy-dom

import type { DkSession } from '@digi/dk-session';
import { memoryJournal } from '@digi/workbench-core/audition/test-project.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { expect, test, vi } from 'vitest';
import { createComponent, createSignal } from 'solid-js';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { createSpeaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { render } from 'solid-js/web';
import DspPage from '../../src/dsp-page/DspPage';
import { createRecording } from '../../src/dsp-page/recording/recording';
import type { RecordingTarget } from '../../src/dsp-page/recording/recording-target';

const button = (root: Element, label: string) =>
  Array.from(root.querySelectorAll('button')).find((found) => found.textContent === label)!;
/** A dialog stays in the page when it is closed: its buttons are found all the same. */
const openRecording = (root: Element) => button(root, 'Record from target…').click();
function selectModule(root: Element, module: string) {
  const select = root.querySelector('select')!;
  expect(select.disabled).toBe(false);
  select.value = module;
  select.dispatchEvent(new Event('change', { bubbles: true }));
  expect(select.value).toBe(module);
}

test('recording requires explicit USB audio, retains dry while preparing wet, and clears on target change', async () => {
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
  const target: RecordingTarget = {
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
    quiet: () => () => {},
  };
  const [active, setActive] = createSignal(true);
  const recording = createRecording(createJobs(), createSpeaker(), memoryJournal());
  const [recordingTarget, setRecordingTarget] = createSignal(target);
  const root = document.createElement('div');
  document.body.append(root);
  const url = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:audition');
  const dispose = render(
    () =>
      createComponent(DspPage, {
        get active() {
          return active();
        },
        rig: { listModules: async () => [{ id: module, name: 'FX' }] },
        get recordingTarget() {
          return recordingTarget();
        },
        recording,
      }),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.querySelector(`option[value="${module}"]`)).not.toBeNull());
    selectModule(root, module);
    openRecording(root);
    const panel = () => root.querySelector('dialog')!;
    await vi.waitFor(() => expect(panel().textContent).toContain('USB audio: USB stereo'));
    expect(panel().querySelector('option[value="host-usb-id"]')).toBeNull();
    const checkbox = panel().querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    checkbox.checked = true;
    checkbox.dispatchEvent(new Event('change', { bubbles: true }));
    expect(button(panel(), 'Record wet').disabled).toBe(true);
    button(panel(), 'Record dry').click();
    await vi.waitFor(() => expect(button(panel(), 'Save WAV')).toBeDefined());
    expect(start).toHaveBeenCalledWith({ kind: 'usb', input: 'host-usb-id' });
    expect(panel().textContent).toContain('Peak -6.0 dBFS · RMS -6.0 dBFS');
    expect(remoteKey).toHaveBeenCalledTimes(2);

    // closing keeps the takes, and so does leaving the page
    button(panel(), 'Close').click();
    setActive(false);
    setActive(true);
    openRecording(root);
    await vi.waitFor(() => expect(button(panel(), 'Record wet').disabled).toBe(false));
    button(panel(), 'Record wet').click();
    await vi.waitFor(() => expect(remoteKey).toHaveBeenCalledTimes(4));
    await vi.waitFor(() => expect(button(panel(), 'Save WAV')).toBeDefined());
    button(panel(), 'Save WAV').click();
    const [wav, name] = saveWav.mock.calls[0];
    expect(name).toBe('acme-send-effect-dry.wav');
    expect(new TextDecoder().decode(wav.slice(0, 4))).toBe('RIFF');
    expect(new DataView(wav.buffer).getFloat32(48, true)).toBe(-0.5);

    setRecordingTarget({
      ...target,
      binding: { ...target.binding, target: { kind: 'midi', port: 'Second MIDI port' } },
      source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto' }) },
    });
    expect(panel().textContent).toContain('No USB audio input for Second MIDI port');
    expect(button(panel(), 'Save WAV')).toBeUndefined();
    expect(button(panel(), 'Record wet')).toBeUndefined();
  } finally {
    dispose();
    root.remove();
    url.mockRestore();
  }
});

const pick = (root: Element, module: string) => selectModule(root, module);

/** The page on a fake device with a USB input, two loaded send effects and the dialog ready to record. */
async function recordingPage(finish: RecordingTarget['capture']['finish']) {
  const session = {
    info: async () => ({ port: registry.runtimeIds[0], fw_id: 'fw-a', image_id: 'image-a' }),
    modules: async () => [{ name: 'acme/a', rows: 0, effects: [{ running: 2, saved: 2, row: 0 }] }],
    remoteState: async () => ({ enabled: true }),
    remoteKey: async () => {},
    clock: { pause: async () => {} },
  };
  const target: RecordingTarget = {
    binding: {
      target: { kind: 'midi', port: 'MIDI port' },
      check: () => {},
      beforeLeave: () => () => true,
      session: async () => session as unknown as DkSession,
    },
    source: { kind: 'usb', selected: () => ({ inputs: [], choice: 'auto', input: { id: 'usb', name: 'USB' } }) },
    capture: { start: async () => 1, finish },
    saveWav: vi.fn(),
    quiet: () => () => {},
  };
  const jobs = createJobs();
  const recording = createRecording(jobs, createSpeaker(), memoryJournal());
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(DspPage, {
        active: true,
        rig: {
          listModules: async () => [
            { id: 'acme/a', name: 'A' },
            { id: 'acme/b', name: 'B' },
          ],
        },
        recordingTarget: target,
        recording,
      }),
    root,
  );
  await vi.waitFor(() => expect(root.querySelector('option[value="acme/b"]')).not.toBeNull());
  pick(root, 'acme/a');
  openRecording(root);
  await vi.waitFor(() => expect(root.querySelector('dialog input[type="checkbox"]')).not.toBeNull());
  const box = root.querySelector<HTMLInputElement>('dialog input[type="checkbox"]')!;
  box.checked = true;
  box.dispatchEvent(new Event('change', { bubbles: true }));
  button(root, 'Record dry').click();
  const leave = () => {
    dispose();
    root.remove();
  };
  return { root, recording, jobs, leave };
}

test('a take goes on when another module is chosen, and the header shows it with its module', async () => {
  let end!: (pcm: ArrayBuffer) => void;
  const finish = vi.fn((_id: number, _cancel: boolean) => new Promise<ArrayBuffer>((done) => (end = done)));
  const page = await recordingPage(finish);
  try {
    await vi.waitFor(() => expect(finish).toHaveBeenCalled());
    expect(page.jobs.busy('target')).toBe(true);
    pick(page.root, 'acme/b');
    expect(page.recording.state()).toMatchObject({ name: 'recording', module: 'acme/a' });
    expect(page.root.querySelector('header')!.textContent).toContain('acme/a');
    button(page.root, 'Close').click();
    end(new ArrayBuffer(8));
    await vi.waitFor(() => expect(page.jobs.busy('target')).toBe(false));
    expect(finish.mock.calls.map((call) => call[1])).toEqual([false]);

    // the result that nobody saw opens first, whatever module the page shows
    page.recording.open();
    expect(button(page.root, 'Save WAV')).toBeDefined();
    expect(page.root.querySelector('dialog')!.textContent).toContain('acme/a');
    // seen: closing ends it, and the next opening is of the chosen module
    button(page.root, 'Close').click();
    expect(page.recording.state().name).toBe('idle');
    openRecording(page.root);
    expect(button(page.root, 'Save WAV')).toBeUndefined();
    expect(page.root.querySelector('dialog')!.textContent).toContain('acme/b');
  } finally {
    page.leave();
  }
});

test('closing the dialog stops the take that plays', async () => {
  const paused = vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();
  vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:take');
  const page = await recordingPage(async () => new ArrayBuffer(8));
  try {
    await vi.waitFor(() => expect(page.root.querySelector('audio')).not.toBeNull());
    const audio = page.root.querySelector('audio')!;
    Object.defineProperty(audio, 'duration', { value: 1 });
    audio.dispatchEvent(new Event('loadedmetadata'));
    button(page.root, 'Play').click();
    paused.mockClear();
    button(page.root, 'Close').click();
    expect(paused).toHaveBeenCalled();
  } finally {
    page.leave();
    vi.restoreAllMocks();
  }
});

test('a project that was not loaded again is named and offered without USB audio, for any module', async () => {
  const journal = memoryJournal();
  await journal.write({
    device: 'other',
    identity: '',
    unit: '',
    module: 'acme/a',
    originalSlot: 0,
    testSlot: -1,
    slots: [{ slot: 0, name: 'KIT A' }],
    at: '',
    stage: 'created',
  });
  const target: RecordingTarget = {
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
  };
  const recording = createRecording(createJobs(), createSpeaker(), journal);
  const root = document.createElement('div');
  document.body.append(root);
  const dispose = render(
    () =>
      createComponent(DspPage, {
        active: true,
        rig: { listModules: async () => [{ id: 'acme/b', name: 'B' }] },
        recordingTarget: target,
        recording,
      }),
    root,
  );
  try {
    await vi.waitFor(() => expect(root.querySelector('option[value="acme/b"]')).not.toBeNull());
    pick(root, 'acme/b');
    // the header names it at once, and leads to the offer
    const named = "Your project 'KIT A' is not loaded";
    await vi.waitFor(() => expect(button(root, named)).toBeDefined());
    button(root, named).click();
    await vi.waitFor(() => expect(root.querySelector('dialog')!.textContent).toContain('Restore original project'));
  } finally {
    dispose();
    root.remove();
  }
});
