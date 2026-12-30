// The plans of a run: a pure function of the tests and the declarations. The command line and the app both make them here.
import { moduleOf, type Declaration } from './module.ts';
import { PLAN_SCHEMA, type TestPlan } from './plan.ts';
import type { DspTest } from './test.ts';

/** The plan of a test for one module on one device. */
export function planFor(test: DspTest, declared: Declaration, quick: boolean, baseline = false): TestPlan {
  const module = moduleOf(declared);
  return {
    schema: PLAN_SCHEMA,
    name: test.name,
    module: declared.module,
    device: declared.device,
    quick,
    baseline,
    cases: test.cases({ module, quick }).map((listed) => {
      // a play() or move() with no expect() would check nothing
      if (typeof listed.toCase !== 'function') throw new Error(`A case of ${test.name} has no expect().`);
      return listed.toCase(module);
    }),
  };
}

/** The module folder of a test file, both as paths from the repository's root. */
export const moduleFolderOf = (file: string): string => file.slice(0, file.lastIndexOf('/tests/dsp/'));

/**
 * The plans of a run: for each module and device the baseline, then the module's own tests in the order of their files. A
 * module that could not be declared gets the baseline alone: the run says why it did not run.
 */
export function plansFor(
  declared: Declaration[],
  quick: boolean,
  baseline: DspTest,
  files: Readonly<Record<string, DspTest>>,
): TestPlan[] {
  const names = Object.keys(files).toSorted();
  return declared.flatMap((one) => [
    planFor(baseline, one, quick, true),
    ...names
      .filter((file) => !one.error && moduleFolderOf(file) === one.folder)
      .map((file) => planFor(files[file]!, one, quick)),
  ]);
}
