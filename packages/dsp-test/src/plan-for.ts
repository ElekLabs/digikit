// The plan of a test for one module on one device: a pure function of the test and the declaration.
import { moduleOf, type Declaration } from './module.ts';
import { PLAN_SCHEMA, type TestPlan } from './plan.ts';
import type { DspTest } from './test.ts';

export function planFor(test: DspTest, declared: Declaration, quick: boolean): TestPlan {
  const module = moduleOf(declared);
  return {
    schema: PLAN_SCHEMA,
    name: test.name,
    module: declared.module,
    device: declared.device,
    quick,
    cases: test.cases({ module, quick }).map((listed) => listed.toCase(module)),
  };
}

/** The plans of a run: for each module and device, each of its tests. */
export function plansFor(
  declared: Declaration[],
  quick: boolean,
  testsOf: (declared: Declaration) => DspTest[],
): TestPlan[] {
  return declared.flatMap((one) => testsOf(one).map((test) => planFor(test, one, quick)));
}
