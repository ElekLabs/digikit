// @vitest-environment happy-dom

import type { DkSession } from '@digi/dk-session';
import { memoryJournal } from '@digi/workbench-core/audition/test-project.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import { expect, test, vi } from 'vitest';
import { createComponent, createSignal } from 'solid-js';
import { render } from 'solid-js/web';
import DspPage from '../../src/dsp-page/DspPage';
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
    journal: memoryJournal(),
    quiet: () => () => {},
  };
  const [active, setActive] = createSignal(true);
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
    expect(button(panel(), 'Record Wet').disabled).toBe(true);
    button(panel(), 'Record Dry').click();
    await vi.waitFor(() => expect(button(panel(), 'Save WAV')).toBeDefined());
    expect(start).toHaveBeenCalledWith({ kind: 'usb', input: 'host-usb-id' });
    expect(panel().textContent).toContain('Peak -6.0 dBFS · RMS -6.0 dBFS');
    expect(remoteKey).toHaveBeenCalledTimes(2);

    // closing keeps the takes, and so does leaving the page
    button(panel(), 'Close').click();
    setActive(false);
    setActive(true);
    openRecording(root);
    await vi.waitFor(() => expect(button(panel(), 'Record Wet').disabled).toBe(false));
    button(panel(), 'Record Wet').click();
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
    expect(button(panel(), 'Record Wet')).toBeUndefined();
  } finally {
    dispose();
    root.remove();
    url.mockRestore();
  }
});
