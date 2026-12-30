// The port between `LiveRun` and a producer of measurements of a running target: the emulator's main processor and its second ColdFire now, later
// the DSP and the device's debug module. A source is chosen by what it can do (`liveSources`), never by a device name.

/** `main`: the main ColdFire. `peer`: the second ColdFire of a board that has two. */
export type LiveProcessor = 'main' | 'peer';

import type { FirmwareCpu } from '../host/firmware-index.ts';

/**
 * What a session measures. `cpus`: the processors of the function databases whose code it can name; of any other it says
 * nothing. `share`: `sampled` is a PC every few instructions, `counted` every instruction, false nothing. `ran`: the source
 * knows for each instruction whether it ran, so an address it does not list did not run. `calls`: it can count the calls of one function.
 */
export interface Measures {
  cpus: readonly FirmwareCpu[];
  share: 'sampled' | 'counted' | false;
  ran: boolean;
  calls: boolean;
}

/**
 * How often the cost of the running code is sampled. A source reads the unit it works in: the emulator's outside view every
 * `interval` instructions, the sampler of the debug module `perSecond` samples a second.
 */
export interface CostSetting {
  interval: number;
  perSecond: number;
}

/** The finer the setting, the slower the target runs while it measures (docs/INSTRUMENTATION.md "Running now"). */
export const COST_SETTINGS = {
  coarse: { interval: 4096, perSecond: 250 },
  normal: { interval: 1024, perSecond: 1000 },
  fine: { interval: 64, perSecond: 4000 },
} satisfies Record<string, CostSetting>;

/** The calls of the watched function: how many, and the return address of each of the first ones. */
export interface CallReading {
  entry: number;
  calls: number;
  returns: number[];
}

/** What happened since the session opened or was read last. */
export interface LiveReading {
  /** Instructions of the window, the idle ones included; absent where the source does not count them. */
  instructions?: number;
  /** Instructions the emulator skipped as idle. */
  idle?: number;
  /** Instructions attributed to a PC. */
  samples: { addr: number; weight: number }[];
  /** Addresses of instructions that ran; empty when `ran` is not measured. */
  ran: number[];
  calls?: CallReading;
}

export interface LiveSession {
  /** What is measured now: a source can lose an instrument to another user of it. */
  measures(): Measures;
  /** Why something is not measured, in words for the user. */
  notes(): string[];
  /** The window since the last read; `lost` when the measured firmware, or what says what runs, is gone. */
  read(): Promise<LiveReading | { lost: string }>;
  /**
   * Measure the cost from now on, or stop. A source whose samples are its only measure goes on at the coarsest setting
   * when stopped. A refusal is a note.
   */
  cost(setting: CostSetting | undefined): Promise<void>;
  /** Count the calls of the function at `entry` from now on; undefined: of none. A refusal is a note. */
  watch(entry: number | undefined): Promise<void>;
  /** Turn off what the session turned on. Safe to repeat, and never fails: a target that is gone holds nothing. */
  close(): Promise<void>;
}

/** Why a source cannot measure this target, in words for the user, and what would let it. */
export class LiveRefusal extends Error {
  readonly remedy?: 'install-debug';
  constructor(message: string, remedy?: 'install-debug') {
    super(message);
    this.name = 'LiveRefusal';
    this.remedy = remedy;
  }
}

export interface LiveSource {
  readonly processor: LiveProcessor;
  /**
   * Turn on only what says which code runs; cost and calls are asked for separately. Rejects when that cannot be measured,
   * and then leaves nothing on.
   */
  open(): Promise<LiveSession>;
}
