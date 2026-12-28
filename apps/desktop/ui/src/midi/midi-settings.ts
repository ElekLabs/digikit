// What the user gave the MIDI Controller: the channel, each knob's CC or NRPN number and the input port. Kept like the dock layout: page
// storage per workspace id (`digikit.midiPanel.<id>`), never part of the document. Knob positions are not kept: the panel cannot read the
// device's values. Host tests: tests/midi/midi-settings.test.ts.
import { createEffect, createMemo, createSignal, on, type Accessor } from 'solid-js';
import type { KnobAddress } from '@digi/workbench-core/midi/midi-stream.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';

export const KNOBS = 8;

export type { KnobAddress };

export interface MidiSettings {
  /** 1 to 16. */
  channel: number;
  knobs: KnobAddress[];
  /** A MIDI input port of the computer that is forwarded; none: the panel only. */
  input?: string;
}

const cc = (number: number): KnobAddress => ({ kind: 'cc', number });
const nrpn = (msb: number, lsb: number): KnobAddress => ({ kind: 'nrpn', msb, lsb });

export const defaultSettings = (): MidiSettings => ({
  channel: 1,
  knobs: [cc(74), cc(75), cc(20), cc(21), cc(22), cc(23), nrpn(1, 20), nrpn(1, 21)],
});

const key = (id: string | undefined) => (id === undefined ? 'digikit.midiPanel' : `digikit.midiPanel.${id}`);

const within = (value: unknown, low: number, high: number): value is number =>
  Number.isInteger(value) && (value as number) >= low && (value as number) <= high;

export function knobAddress(raw: unknown): KnobAddress | undefined {
  const a = (typeof raw === 'object' && raw !== null ? raw : {}) as Record<string, unknown>;
  if (a.kind === 'cc' && within(a.number, 0, 127)) return cc(a.number);
  if (a.kind === 'nrpn' && within(a.msb, 0, 127) && within(a.lsb, 0, 127)) return nrpn(a.msb, a.lsb);
  return undefined;
}

export const addressLabel = (address: KnobAddress): string =>
  address.kind === 'cc' ? `CC ${address.number}` : `NRPN ${address.msb}:${address.lsb}`;

/** Stored text made safe: what is missing or out of range takes its default. */
export function parseSettings(text: string | null): MidiSettings {
  const base = defaultSettings();
  let raw: Partial<Record<keyof MidiSettings, unknown>> = {};
  try {
    raw = (JSON.parse(text ?? 'null') as typeof raw | null) ?? {};
  } catch {
    return base;
  }
  const knobs = Array.isArray(raw.knobs) ? raw.knobs : [];
  return {
    channel: within(raw.channel, 1, 16) ? raw.channel : base.channel,
    knobs: base.knobs.map((knob, i) => knobAddress(knobs[i]) ?? knob),
    ...(typeof raw.input === 'string' && raw.input ? { input: raw.input } : {}),
  };
}

export function createMidiSettings(options: {
  storage: KeyValue;
  /** The id of the open workspace; none while no workspace is open. */
  id: Accessor<string | undefined>;
}) {
  const { storage } = options;
  const id = createMemo(options.id);
  const read = () => parseSettings(storage.get(key(id())));
  const [value, setValue] = createSignal(read());
  createEffect(on(id, () => setValue(read()), { defer: true }));
  const change = (patch: Partial<MidiSettings>) => {
    const next = parseSettings(JSON.stringify({ ...value(), ...patch }));
    setValue(next);
    storage.set(key(id()), JSON.stringify(next));
  };

  return {
    value,
    setChannel: (channel: number) => change({ channel }),
    setKnob(index: number, address: KnobAddress) {
      change({ knobs: value().knobs.map((knob, i) => (i === index ? address : knob)) });
    },
    /** Forward the port `name`; none: the panel only. */
    setInput: (name: string | undefined) => change({ input: name }),
    /** The workspace `to` starts with the settings of workspace `from` (Save As). Safe to repeat. */
    adopt(from: string, to: string) {
      const text = storage.get(key(from));
      if (text !== null) storage.set(key(to), text);
    },
  };
}

export type MidiSettingsOwner = ReturnType<typeof createMidiSettings>;
