// A sample instrument that answers the mapping queries as a device does: a change and a delete name their knob, and LEARN goes
// from a knob to a control. It has no rules of its own about mappings: only the device judges them.
import type { ServiceHandlers } from '@digi/module-ui';
import { Refusal, Stage, State, type Mappings } from './gen/midi_mappings_pb.js';

export interface SampleMapping {
  slot: number;
  track: number;
  name: string;
  number: number;
  channel: number;
  from: number;
  to: number;
  state?: State;
}

const LIST_PAGE = 6;

export class SampleDevice {
  readonly #mappings: SampleMapping[];
  #revision = 1;
  /** The number of the FX track that the replies name; 0 as a module that is older than the field. */
  fxTrack = 16;
  /** A refusal that every write gets, for the tests and the pictures. */
  refuse = Refusal.NONE;
  learn = { stage: Stage.OFF, refusal: Refusal.NONE, saved: false, number: 0, name: '', track: 0, target: 0 };

  constructor(mappings: readonly SampleMapping[]) {
    this.#mappings = mappings.map((mapping) => ({ ...mapping }));
  }

  mapping(slot: number): SampleMapping | undefined {
    return this.#mappings.find((mapping) => mapping.slot === slot);
  }

  /** The slot holds another mapping from now on: a delete and a LEARN that used the slot again. */
  replace(slot: number, name: string, number: number): void {
    Object.assign(this.mapping(slot)!, { name, number });
    this.#revision++;
  }

  /** The mapping in a slot gets a new end of its range: the same knob and source. */
  narrow(slot: number, to: number): void {
    const mapping = this.mapping(slot)!;
    Object.assign(mapping, { to });
    this.#revision++;
  }

  remove(slot: number): void {
    this.#mappings.splice(this.#mappings.indexOf(this.mapping(slot)!), 1);
    this.#revision++;
  }

  readonly handlers: ServiceHandlers<typeof Mappings> = {
    list: ({ first }) => {
      const rest = this.#mappings.filter((mapping) => mapping.slot >= first).toSorted((a, b) => a.slot - b.slot);
      return {
        revision: this.#revision,
        mappings: rest.slice(0, LIST_PAGE).map((mapping) => ({ slot: mapping.slot, name: mapping.name, state: mapping.state ?? State.WORKS, record: recordOf(mapping) })),
        next: rest.length > LIST_PAGE ? rest[LIST_PAGE]!.slot : 0,
        fxTrack: this.fxTrack,
      };
    },
    change: ({ slot, seen, number, channel, from, to }) => {
      const mapping = this.mapping(slot);
      if (!mapping || !isSeen(mapping, seen)) return { refusal: Refusal.CHANGED };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      const holds = (other: SampleMapping) => other !== mapping && other.number === number && other.channel === channel && other.track === mapping.track && other.name === mapping.name;
      if (this.#mappings.some(holds)) return { refusal: Refusal.EXISTS };
      Object.assign(mapping, { number, channel, from, to });
      this.#revision++;
      return { refusal: Refusal.NONE };
    },
    delete: ({ slot, seen }) => {
      const mapping = this.mapping(slot);
      if (!mapping) return { refusal: Refusal.NONE };
      if (!isSeen(mapping, seen)) return { refusal: Refusal.CHANGED };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      this.remove(slot);
      return { refusal: Refusal.NONE };
    },
    learnStart: () => {
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      if (this.learn.stage === Stage.OFF) this.learn = { ...this.learn, stage: Stage.KNOB, refusal: Refusal.NONE, saved: false };
      return { refusal: Refusal.NONE };
    },
    learnStop: () => {
      this.learn = { ...this.learn, stage: Stage.OFF };
      return { refusal: Refusal.NONE };
    },
    learn: () => ({ ...this.learn, fxTrack: this.fxTrack }),
  };
}

// the sample's knobs are told apart by their names
const recordOf = (mapping: SampleMapping) => ({
  source: 0x10 | mapping.channel,
  number: mapping.number,
  target: 0x20 | mapping.track,
  from: mapping.from,
  to: mapping.to,
  code: 0,
  module: 1,
  item: [...mapping.name].reduce((hash, c) => (hash * 31 + c.charCodeAt(0)) >>> 0, 0),
});

const isSeen = (mapping: SampleMapping, seen: Partial<ReturnType<typeof recordOf>> | undefined) =>
  Object.entries(recordOf(mapping)).every(([field, value]) => seen?.[field as keyof ReturnType<typeof recordOf>] === value);
