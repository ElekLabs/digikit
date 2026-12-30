// The planner of the app: the baseline and the test files of the modules of this repository are built into the UI, so a run
// needs no Node. They are our own code; test files from other folders are not run.
import { plansFor, type Declaration, type DspTest, type TestPlan } from '@digi/dsp-test';
import baseline from '@digi/dsp-test/baseline';

const own = import.meta.glob<DspTest>('../../../../../modules/*/*/*/tests/dsp/*.dsp.ts', {
  eager: true,
  import: 'default',
});

export type Planner = (declared: Declaration[], quick: boolean) => TestPlan[];

export const planRun: Planner = (declared, quick) =>
  plansFor(declared, quick, ({ module }) => [
    baseline,
    ...Object.keys(own)
      .filter((path) => path.includes(`/${module}/tests/dsp/`))
      .toSorted()
      .map((path) => own[path]!),
  ]);
