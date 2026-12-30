// The planner of the app: the baseline and the test files are built into the UI.
import { plansFor, type Declaration, type TestPlan } from '@digi/dsp-test';
import baseline from '@digi/dsp-test/baseline';
import tests from 'virtual:dsp-tests';

export type Planner = (declared: Declaration[], quick: boolean) => TestPlan[];

export const planRun: Planner = (declared, quick) => plansFor(declared, quick, baseline, tests);
