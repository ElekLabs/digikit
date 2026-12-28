// The controls of the MIDI Controller: where each knob stands and which pads are held. Every way a pad can be let go ends in `release`; a
// note off goes to the channel and key its note on used. Host tests: tests/midi/midi-controller.test.ts.
import { createEffect, createSignal, type Accessor } from 'solid-js';
import type { MidiSettingsOwner } from './midi-settings';
import { KNOBS } from './midi-settings';
import type { MidiStream } from './midi-stream';

export const PADS = 8;
/** The first pad's note: C3 (48). */
export const FIRST_KEY = 48;
const START_VALUE = 64;

export function createMidiController(options: {
  settings: Pick<MidiSettingsOwner, 'value'>;
  /** Why nothing can be sent; '' when it can. */
  off: Accessor<string>;
  stream: Pick<MidiStream, 'push' | 'dropKnobs'>;
}) {
  const { settings, off, stream } = options;
  const [values, setValues] = createSignal<readonly number[]>(Array<number>(KNOBS).fill(START_VALUE));
  const [held, setHeld] = createSignal<ReadonlyMap<number, { channel: number; key: number }>>(new Map());

  const release = (pad: number) => {
    const note = held().get(pad);
    if (!note) return;
    const rest = new Map(held());
    rest.delete(pad);
    setHeld(rest);
    stream.push({ kind: 'note', ...note, on: false });
  };
  const releaseAll = () => [...held().keys()].forEach(release);

  createEffect(() => {
    if (!off()) return;
    releaseAll();
    stream.dropKnobs();
  });

  return {
    value: (knob: number) => values()[knob]!,
    /** Knob `knob` stands at `value` (kept within 0 to 127); a change is sent. */
    turn(knob: number, value: number) {
      const next = Math.round(Math.min(127, Math.max(0, value)));
      if (off() || !Number.isFinite(next) || next === values()[knob]) return;
      setValues(values().map((v, i) => (i === knob ? next : v)));
      const { channel, knobs } = settings.value();
      stream.push({ kind: 'knob', knob, channel, address: knobs[knob]!, value: next });
    },
    held: (pad: number) => held().has(pad),
    press(pad: number) {
      if (off() || held().has(pad)) return;
      const note = { channel: settings.value().channel, key: FIRST_KEY + pad };
      setHeld(new Map(held()).set(pad, note));
      stream.push({ kind: 'note', ...note, on: true });
    },
    release,
    releaseAll,
  };
}

export type MidiController = ReturnType<typeof createMidiController>;
