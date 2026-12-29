// A sample instrument that answers the mapping queries as a device does: a change and a delete name their knob, and LEARN goes
// from a knob to a control. It has no rules of its own about mappings: only the device judges them.
import type { ServiceHandlers } from '@digi/module-ui';
import { Refusal, Stage, State, type Mappings } from './gen/midi_mappings_pb.js';

export interface SampleMapping {
  slot: number;
  track: number;
  owner: string;
  name: string;
  number: number;
  channel: number;
  from: number;
  to: number;
  state?: State;
}

const LIST_PAGE = 5;

export class SampleDevice {
  readonly #mappings: SampleMapping[];
  #revision = 1;
  /** A refusal that every write gets, for the tests and the pictures. */
  refuse = Refusal.NONE;
  learn = { stage: Stage.OFF, refusal: Refusal.NONE, saved: false, number: 0, name: '', owner: '', track: 0 };

  constructor(mappings: readonly SampleMapping[]) {
    this.#mappings = mappings.map((mapping) => ({ ...mapping }));
  }

  mapping(slot: number): SampleMapping | undefined {
    return this.#mappings.find((mapping) => mapping.slot === slot);
  }

  /** The slot holds a different knob from now on. */
  replace(slot: number, name: string): void {
    this.mapping(slot)!.name = name;
    this.#revision++;
  }

  readonly handlers: ServiceHandlers<typeof Mappings> = {
    list: ({ first }) => {
      const rest = this.#mappings.filter((mapping) => mapping.slot >= first).toSorted((a, b) => a.slot - b.slot);
      return {
        revision: this.#revision,
        mappings: rest.slice(0, LIST_PAGE).map((mapping) => ({ ...mapping, state: mapping.state ?? State.WORKS, knob: knobOf(mapping) })),
        next: rest.length > LIST_PAGE ? rest[LIST_PAGE]!.slot : 0,
      };
    },
    change: ({ slot, knob, number, channel, from, to }) => {
      const mapping = this.mapping(slot);
      if (!mapping || knob?.item !== knobOf(mapping).item) return { refusal: Refusal.CHANGED };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      Object.assign(mapping, { number, channel, from, to });
      this.#revision++;
      return { refusal: Refusal.NONE };
    },
    delete: ({ slot, knob }) => {
      const mapping = this.mapping(slot);
      if (!mapping) return { refusal: Refusal.NONE };
      if (knob?.item !== knobOf(mapping).item) return { refusal: Refusal.CHANGED };
      if (this.refuse !== Refusal.NONE) return { refusal: this.refuse };
      this.#mappings.splice(this.#mappings.indexOf(mapping), 1);
      this.#revision++;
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
    learn: () => this.learn,
  };
}

// the sample's knobs are told apart by their names
const knobOf = (mapping: SampleMapping) => ({
  target: mapping.track,
  code: 0,
  module: 1,
  item: [...mapping.name].reduce((hash, c) => (hash * 31 + c.charCodeAt(0)) >>> 0, 0),
});
