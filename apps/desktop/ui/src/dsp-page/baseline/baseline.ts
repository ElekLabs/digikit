// The DSP baseline in the app: the run that goes on and the results that it fills.
import type { DspBaselineHost } from '@digi/workbench-core/host/dsp-quality.ts';
import { createBaselineResults } from './baseline-results';
import { createBaselineRun } from './baseline-run';
import type { Planner } from './planner';

export function createBaseline(port: DspBaselineHost, look: () => { theme: string; palette: string }, plan: Planner) {
  const results = createBaselineResults(port, look, plan);
  return { results, run: createBaselineRun(port, plan, results) };
}

export type Baseline = ReturnType<typeof createBaseline>;
