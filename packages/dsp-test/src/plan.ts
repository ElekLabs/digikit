// The shape of a test plan (`dk.dsp-plan/1`): plain data that a test file makes and a runner plays and measures.
// Rust reads it (packages/dsp-quality/src/plan); `tests/fixtures/dsp-plan/all.plan.json` holds the two shapes together.

export const PLAN_SCHEMA = 'dk.dsp-plan/1';

/** What one module needs on one device. */
export interface TestPlan {
  schema: typeof PLAN_SCHEMA;
  name: string;
  module: string;
  device: string;
  quick: boolean;
  /** The plan of the baseline: it alone gives the levels. Another test passes or fails by itself. */
  baseline: boolean;
  cases: Case[];
}

export type Case = CheckCase | MoveCase | PlayCase;

/** Checks that move no knob. */
export interface CheckCase {
  kind: 'check';
  expect: Expect[];
}

/** One parameter moves while each sound plays. */
export interface MoveCase {
  kind: 'move';
  parameter: string;
  play: Sound[];
  /** The fixed values of the first parameters, in declared order; absent when all keep their default. */
  values?: number[];
  course: Segment[];
  /** Seconds between the notes of a sound that dies away. */
  retrigger: number;
  expect: Expect[];
}

/** One sound with values that are fixed for each step, and checks on the output. */
export interface PlayCase {
  kind: 'play';
  name: string;
  play: Input;
  steps: Step[];
  checks: SignalCheck[];
}

/** A span of a play. */
export interface Step {
  blocks: number;
  /** The values of the first parameters, in declared order. */
  values: number[];
  /** The dry/wet mix from this step on. A case that sets one looks at the output after the mix. */
  mix?: number;
  /** The parameter with this index takes a new value in each block. */
  each?: { index: number; values: number[] };
}

export type Sound =
  | { kind: 'sine'; hz: number; dbfs: number }
  | { kind: 'sine'; hz: number; amp: number }
  | { kind: 'chord' }
  | { kind: 'note'; note: number }
  | { kind: 'sineSample'; hz: number };

/** An input of an effect that is only for a play with fixed values. */
export type FileInput =
  { kind: 'recording'; file: string } | { kind: 'squareNoise'; amp: number } | { kind: 'unrepeating' };

/** What a play with fixed values feeds an effect. */
export type Input = Extract<Sound, { kind: 'sine' }> | FileInput;

/** A part of the course of a knob. Positions are 0 (minimum) to 1 (maximum), durations are seconds. */
export type Segment =
  | { kind: 'hold'; at: number; seconds: number }
  | { kind: 'rest'; seconds: number }
  | { kind: 'sweep'; from: number; to: number; seconds: number; settle: number }
  | { kind: 'jump'; from: number; to: number; settle: number }
  | { kind: 'wiggle'; hz: number; seconds: number; settle: number };

export type Level = 'Safe' | 'Clean' | 'Smooth';

export type Measure =
  'conformance' | 'clipping' | 'dc' | 'tail' | 'stability' | 'stereo' | 'correlation' | 'dropout' | 'click' | 'zipper';

export interface Exception {
  module: string;
  parameter?: string;
  reason: string;
}

/** A bound on a measured value, and the level it belongs to. */
export interface Expect {
  check: Measure;
  level: Level;
  atMost?: number;
  atLeast?: number;
  /** The bound with its unit, as a view shows it. */
  limit: string;
  provisional?: boolean;
  /** A value with this share of the signal, or less, passes. */
  minShare?: number;
  /** Parameters with no stock measurement to set the bound against. */
  noReference?: string[];
  exempt?: Exception[];
}

export type Channel = 'left' | 'right' | 'both';

interface Looks {
  /** The blocks the check looks at; absent for all. */
  blocks?: [number, number];
  /** Absent: the check holds on every channel. */
  channel?: Channel;
}

/** A check of the output of a play case, as the rig's cases name it. */
export type SignalCheck =
  | ({ kind: 'tone-fit'; freq: number; amp: number; tol: number; image_freq?: number; image_db_min?: number } & Looks)
  | ({ kind: 'tone-stable'; freq: number; amp: number; tol: number; amp_spread: number; phase_drift: number } & Looks)
  | ({ kind: 'peak'; min?: number; max?: number } & Looks)
  | ({ kind: 'matches-table'; file: string; atol: number } & Looks)
  | ({ kind: 'scales-input'; gain: number; rel_peak: number } & Looks)
  | ({ kind: 'same-channels' } & Looks)
  | { kind: 'instructions'; of: 'first' | 'idle' | 'steady'; max: number };
