// @vitest-environment happy-dom
// The panel over the real owners and a fake host: what a knob and a pad do reaches the emulator's `midi.usb.in`, and closing the panel
// ends a held note. The firmware's side of `midi.usb.in` is proven by the device tests that use the same `MidiOut` (tests/regression/runtime/midi.ts).
import { createComponent, createRoot } from 'solid-js';
import { render } from 'solid-js/web';
import { expect, test, vi } from 'vitest';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import MidiPanel from '../../src/midi/MidiPanel';
import { createMidiPanel } from '../../src/midi/midi-panel';

test('a CC and a note from the panel reach the emulator, and closing the panel releases the pad', async () => {
  const host = createFakeHost({ 'rpc.call': () => ({ queued: 3 }), 'ports.midiIn.list': [] });
  const { panel, dispose } = createRoot((stop) => ({
    dispose: stop,
    panel: createMidiPanel({ host, storage: memoryKeyValue(), workspaceId: () => 'w', off: () => '' }),
  }));
  const node = document.body.appendChild(document.createElement('div'));
  const unmount = render(() => createComponent(MidiPanel, { panel }), node);
  const hex = () =>
    host.argsOf('rpc.call').map(([method, params]) => `${String(method)} ${(params as { bytes: string }).bytes}`);

  const dial = node.querySelector('[role="slider"][aria-label="Knob 1, CC 74"]')!;
  dial.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', bubbles: true }));
  await vi.waitFor(() => expect(hex()).toEqual(['midi.usb.in b04a41']));
  await vi.waitFor(() => expect(node.querySelector('.midi-last')!.textContent).toContain('74'));

  const pad = node.querySelector('[aria-label="Pad 1, note C3"]')!;
  pad.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true }));
  unmount();
  await vi.waitFor(() => expect(hex().slice(1)).toEqual(['midi.usb.in 903064', 'midi.usb.in 803000']));
  dispose();
  node.remove();
});
