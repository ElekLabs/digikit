import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { PICKER_TITLE, pickerFlow } from './shot-picker-flow.ts';

// DN2 1.12: the picker over the DDR pool, with project save and load and a restart, on the set that is flashed. The flow: shot-picker-flow.ts.
runtimeTests(PICKER_TITLE, pickerFlow, { dsp: 'link', devices: ['dn2'], patchSet: 'device' });
