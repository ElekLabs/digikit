// @vitest-environment happy-dom
// The panel over the real owners, a session on the emulator's transport and a fake host: what a knob and a pad do reaches `midi.usb.in`, and
// closing the panel ends a held note. The firmware's side is proven by the device test that drives the same stream
// (packages/emulator/tests/daemon/panel-midi.device.test.ts).
import { createComponent, createRoot } from 'solid-js';
import { render } from 'solid-js/web';
import { expect, test, vi } from 'vitest';
import { DkSession, EmuUsbTransport } from '@digi/dk-session';
import { createFakeHost } from '@digi/workbench-core/host/fake-host.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import MidiPanel from '../../src/midi/MidiPanel';
import { createMidiInstrument } from '../../src/midi/midi-instrument';

function mount() {
  // a queue of 0: the firmware takes at once
  const host = createFakeHost({ 'ports.midiIn.list': [] });
  const calls: string[] = [];
  const session = new DkSession(
    new EmuUsbTransport(async <T,>(method: string, params?: Record<string, unknown>) => {
      const bytes = (params?.bytes as string | undefined) ?? '';
      calls.push(`${method} ${bytes}`);
      // the link reads 0 as a dropped message when the call had bytes
      return { queued: bytes ? 1 : 0 } as T;
    }),
  );
  const target = {
    name: () => 'Emulator',
    port: () => undefined,
    openPort: () => undefined,
    off: () => '',
    owes: () => false,
    check: async () => {},
    send: async (messages: readonly Uint8Array[]) => (await session.sendMidi(messages), true),
  };
  const { panel, dispose } = createRoot((stop) => ({
    dispose: stop,
    panel: createMidiInstrument({ host, storage: memoryKeyValue(), workspaceId: () => 'w', target }),
  }));
  const node = document.body.appendChild(document.createElement('div'));
  const unmount = render(() => createComponent(MidiPanel, { panel }), node);
  return {
    node,
    unmount,
    /** The calls that carried bytes. */
    sent: () => calls.filter((c) => !c.endsWith(' ')),
    close() {
      unmount();
      dispose();
      node.remove();
    },
  };
}
const key = (target: Element, type: string, name: string) =>
  target.dispatchEvent(new KeyboardEvent(type, { key: name, bubbles: true }));
const pointer = (target: Element, type: string, clientY = 0) =>
  target.dispatchEvent(new PointerEvent(type, { button: 0, pointerId: 1, clientY, bubbles: type !== 'pointerleave' }));

test('a CC and a note from the panel reach the emulator, and closing the panel releases the pad', async () => {
  const m = mount();
  const dial = m.node.querySelector('[role="slider"][aria-label="Knob 1, CC 74"]')!;
  const field = m.node.querySelector<HTMLInputElement>('[aria-label="Knob 1 value"]')!;
  expect([field.value, dial.getAttribute('aria-valuetext')]).toEqual(['', 'no value sent']);
  // the first step of a knob without a value sends the middle
  key(dial, 'keydown', 'ArrowUp');
  await vi.waitFor(() => expect(m.sent()).toEqual(['midi.usb.in b04a40']));
  await vi.waitFor(() => expect(m.node.querySelector('.midi-last')!.textContent).toContain('74'));
  field.value = '64';
  field.dispatchEvent(new Event('input', { bubbles: true }));
  key(field, 'keydown', 'Enter');
  await vi.waitFor(() => expect(m.sent()).toEqual(['midi.usb.in b04a40', 'midi.usb.in b04a40']));

  key(m.node.querySelector('[aria-label="Pad 1, note C3"]')!, 'keydown', ' ');
  m.unmount();
  await vi.waitFor(() => expect(m.sent().slice(2).join()).toMatch(/903064.*803000/));
  m.close();
});

test('a drag turns a knob; a pad ends its note when the pointer leaves it and when the window loses focus', async () => {
  const m = mount();
  const dial = m.node.querySelector<HTMLElement>('[aria-label="Knob 1, CC 74"][role="slider"]')!;
  dial.setPointerCapture = () => {};
  pointer(dial, 'pointerdown', 100);
  pointer(dial, 'pointermove', 100);
  expect(dial.getAttribute('aria-valuenow')).toBeNull();
  pointer(dial, 'pointermove', 85);
  expect(dial.getAttribute('aria-valuenow')).toBe('74');
  dial.dispatchEvent(new PointerEvent('lostpointercapture', { pointerId: 1 }));
  pointer(dial, 'pointermove', 40);
  expect(dial.getAttribute('aria-valuenow')).toBe('74');
  await vi.waitFor(() => expect(m.sent()).toEqual(['midi.usb.in b04a4a']));

  const pad = m.node.querySelector<HTMLButtonElement>('[aria-label="Pad 1, note C3"]')!;
  pad.hasPointerCapture = () => false;
  for (const end of [() => pointer(pad, 'pointerleave'), () => void window.dispatchEvent(new Event('blur'))]) {
    pointer(pad, 'pointerdown');
    expect(pad.getAttribute('aria-pressed')).toBe('true');
    end();
    expect(pad.getAttribute('aria-pressed')).toBe('false');
  }
  await vi.waitFor(() =>
    expect(
      m
        .sent()
        .slice(1)
        .join()
        .match(/903064|803000/g),
    ).toHaveLength(4),
  );
  m.close();
});
