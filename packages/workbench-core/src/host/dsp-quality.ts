import type { Declaration, TestPlan } from '@digi/dsp-test';

export interface DspBaselineProgress {
  module: string;
  device: string;
  stage: string;
  done: number;
  total: number;
}

/** The DSP baseline of modules. A result is the JSON of `dk.dsp-baseline/1`. */
export interface DspBaselineHost {
  /** The last stored result of the module. */
  load(module: string): Promise<string | null>;
  /** The digest that a run of these plans would store now; a result with another one is outdated. */
  digest(module: string, plans: TestPlan[]): Promise<string | null>;
  /**
   * What the test files may ask about the module, for each device of a run. With `job`, `cancel(job)` stops it. A module
   * that does not load is declared with why.
   */
  declare(module: string, quick: boolean, job?: string): Promise<Declaration[]>;
  /** Plays and measures the plans. Rejects with `cancelled` after `cancel(job)`. */
  run(
    job: string,
    module: string,
    quick: boolean,
    plans: TestPlan[],
    onProgress: (progress: DspBaselineProgress) => void,
  ): Promise<string>;
  /** Stops the job: a call of it that goes on, and one that comes later. */
  cancel(job: string): Promise<void>;
  /** A result file the user chooses, with its file name; null when the dialog is cancelled. */
  open(): Promise<{ name: string; json: string } | null>;
  /** Saves a result as a file; the path, or null when the dialog is cancelled. */
  export(
    json: string,
    format: 'html' | 'json',
    look: { theme: string; palette: string },
    name: string,
  ): Promise<string | null>;
}
