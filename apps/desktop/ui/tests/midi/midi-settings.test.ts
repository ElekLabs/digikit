// The MIDI Controller's settings on page storage (apps/desktop/ui/src/midi/midi-settings.ts).
import { createRoot, createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import { createMidiSettings, defaultSettings, parseSettings } from '../../src/midi/midi-settings';

test('stored text that is not usable takes the default, field by field', () => {
  expect(parseSettings('{')).toEqual(defaultSettings());
  const got = parseSettings(
    JSON.stringify({
      channel: 17,
      knobs: [
        { kind: 'cc', number: 200 },
        { kind: 'nrpn', msb: 2, lsb: 3 },
      ],
      input: '',
    }),
  );
  expect(got).toEqual({
    ...defaultSettings(),
    knobs: [defaultSettings().knobs[0], { kind: 'nrpn', msb: 2, lsb: 3 }, ...defaultSettings().knobs.slice(2)],
  });
});

test('each workspace has its own settings, and Save As takes them along', () => {
  const storage = memoryKeyValue();
  const [id, setId] = createSignal<string | undefined>('a');
  // outside the root's body, where effects run at once
  const { settings, dispose } = createRoot((stop) => ({
    dispose: stop,
    settings: createMidiSettings({ storage, id }),
  }));
  settings.setChannel(5);
  settings.setKnob(7, { kind: 'cc', number: 9 });
  settings.setInput('IAC');
  setId('b');
  expect(settings.value()).toEqual(defaultSettings());
  settings.adopt('a', 'c');
  setId('c');
  expect(settings.value()).toMatchObject({ channel: 5, input: 'IAC' });
  expect(settings.value().knobs[7]).toEqual({ kind: 'cc', number: 9 });
  settings.setInput(undefined);
  expect(settings.value().input).toBeUndefined();
  dispose();
});
