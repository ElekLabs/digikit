import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { PICKER_TITLE, pickerFlow } from './shot-picker-flow.ts';

// DT2 1.17: the picker over the borrowed stock pool. The flow: shot-picker-flow.ts.
runtimeTests(PICKER_TITLE, pickerFlow, { dsp: 'link', devices: ['dt2'], patchSet: 'sample-tracks' });
