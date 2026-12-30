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

/** One sound with fixed values, and checks on the output. */
export interface PlayCase {
  kind: 'play';
  name: string;
  play: Sound;
  /** The values of the first parameters, in declared order. */
  values: number[];
  seconds: number;
  checks: SignalCheck[];
}

export type Sound =
  | { kind: 'sine'; hz: number; dbfs: number }
  | { kind: 'sine'; hz: number; amp: number }
  | { kind: 'chord' }
  | { kind: 'note'; note: number }
  | { kind: 'sineSample'; hz: number };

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

/** A check of the output of a play case, as the rig's cases name it. */
export type SignalCheck =
  | {
      kind: 'tone';
      freq: number;
      amp: number;
      tol: number;
      image_freq?: number;
      image_db_min?: number;
      skip_blocks?: number;
    }
  | { kind: 'no-clip'; limit: number }
  | { kind: 'peak'; min?: number; max?: number; blocks?: [number, number] };
