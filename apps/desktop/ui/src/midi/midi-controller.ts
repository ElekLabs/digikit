// The controls of the MIDI Controller: what each knob has sent and which pads are held. A knob that has sent nothing to what it now points
// at (target, channel and number) has no value: the panel cannot read the device's. Every way a pad can be let go ends in `release`; a
// note off goes to the channel and key its note on used. Host tests: tests/midi/midi-controller.test.ts.
import { createEffect, createSignal, on, type Accessor } from 'solid-js';
import { KNOBS, addressLabel, type MidiSettingsOwner } from './midi-settings';
import type { MidiStream } from '@digi/workbench-core/midi/midi-stream.ts';

export const PADS = 8;
/** The first pad's note: C3 (48). */
export const FIRST_KEY = 48;
/** Where a knob without a value starts when it is turned. */
export const MIDDLE = 64;

/** No knob has sent anything. */
const unsent = (): undefined[] => Array.from({ length: KNOBS }, () => undefined);

export function createMidiController(options: {
  settings: Pick<MidiSettingsOwner, 'value'>;
  /** Why nothing can be sent; '' when it can. */
  off: Accessor<string>;
  /** The target that is played: another one has none of the knob values. */
  player: Accessor<string | undefined>;
  stream: Pick<MidiStream, 'push' | 'clear'>;
}) {
  const { settings, off, player, stream } = options;
  const [sent, setSent] = createSignal<readonly ({ to: string; value: number } | undefined)[]>(unsent());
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
    stream.clear();
  });
  createEffect(on(player, () => setSent(unsent()), { defer: true }));

  /** What knob `knob` points at. */
  const target = (knob: number) => {
    const { channel, knobs } = settings.value();
    return { channel, address: knobs[knob]!, name: `${channel} ${addressLabel(knobs[knob]!)}` };
  };
  const value = (knob: number) => {
    const last = sent()[knob];
    return last?.to === target(knob).name ? last.value : undefined;
  };
  const send = (knob: number, wanted: number, unchanged: boolean) => {
    const next = Math.round(Math.min(127, Math.max(0, wanted)));
    if (off() || !Number.isFinite(next) || (!unchanged && next === value(knob))) return;
    const { channel, address, name } = target(knob);
    setSent(sent().map((v, i) => (i === knob ? { to: name, value: next } : v)));
    stream.push({ kind: 'knob', knob, channel, address, value: next });
  };

  return {
    value,
    /** Knob `knob` is turned to `value` (kept within 0 to 127); a change is sent. */
    turn: (knob: number, wanted: number) => send(knob, wanted, false),
    /** A typed value: sent also when the knob already shows it. */
    enter: (knob: number, wanted: number) => send(knob, wanted, true),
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
