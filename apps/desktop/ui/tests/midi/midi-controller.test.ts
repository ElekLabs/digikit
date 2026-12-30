// The controls (apps/desktop/ui/src/midi/midi-controller.ts): a note off on every way out, on the channel of its note on.
import { createRoot, createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { createMidiController } from '../../src/midi/midi-controller';
import { defaultSettings } from '../../src/midi/midi-settings';
import type { MidiEvent } from '@digi/workbench-core/midi/midi-stream.ts';

test('a held pad is released on its own channel, once; when sending stops all are released', () => {
  const events: MidiEvent[] = [];
  let dropped = 0;
  let settings = defaultSettings();
  const [off, setOff] = createSignal('');
  const { controller, dispose } = createRoot((stop) => ({
    dispose: stop,
    controller: createMidiController({
      settings: { value: () => settings },
      off,
      player: () => 'Emulator',
      stream: { push: (e) => events.push(e), clear: () => void dropped++ },
    }),
  }));

  controller.press(0);
  controller.press(0);
  settings = { ...settings, channel: 9 };
  controller.release(0);
  controller.release(0);
  expect(events).toEqual([
    { kind: 'note', channel: 1, key: 48, on: true },
    { kind: 'note', channel: 1, key: 48, on: false },
  ]);

  events.length = 0;
  controller.press(1);
  controller.press(2);
  setOff('The emulator is paused.');
  expect(events.map((e) => e.kind === 'note' && [e.key, e.on])).toEqual([
    [49, true],
    [50, true],
    [49, false],
    [50, false],
  ]);
  expect(dropped).toBeGreaterThan(0);
  events.length = 0;
  controller.press(3);
  controller.turn(0, 10);
  expect(events).toEqual([]);
  dispose();
});

test('a knob is kept within 0 to 127 and sends only a change', () => {
  const events: MidiEvent[] = [];
  createRoot((stop) => {
    const controller = createMidiController({
      settings: { value: defaultSettings },
      off: () => '',
      player: () => 'Emulator',
      stream: { push: (e) => events.push(e), clear: () => {} },
    });
    controller.turn(0, 500);
    controller.turn(0, 127.2);
    controller.turn(0, Number.NaN);
    expect(events).toEqual([{ kind: 'knob', knob: 0, channel: 1, address: { kind: 'cc', number: 74 }, value: 127 }]);
    stop();
  });
});

test('a knob has a value only for what and whom it sent to; a typed value is always sent', () => {
  const events: MidiEvent[] = [];
  const [settings, setSettings] = createSignal(defaultSettings());
  const [player, setPlayer] = createSignal('Emulator');
  const { controller, dispose } = createRoot((stop) => ({
    dispose: stop,
    controller: createMidiController({
      settings: { value: settings },
      off: () => '',
      player,
      stream: { push: (e) => events.push(e), clear: () => {} },
    }),
  }));
  expect(controller.value(0)).toBeUndefined();
  controller.enter(0, 64);
  controller.enter(0, 64);
  controller.turn(0, 64);
  expect(events).toHaveLength(2);
  setSettings((before) => ({ ...before, channel: 2 }));
  expect(controller.value(0)).toBeUndefined();
  controller.turn(0, 64);
  expect(events).toHaveLength(3);
  setPlayer('MIDI: Port A');
  expect(controller.value(0)).toBeUndefined();
  dispose();
});
