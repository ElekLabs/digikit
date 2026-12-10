import { test } from 'vitest';
import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { runtimeSuite } from '@digi/regression/runtime/runtime-tests.ts';
import { machineCase } from './case.ts';

// The machines surface contract: the shared life of a run-time machine on the firmware, driven by fixture modules (never shipped ones), on one daemon per fixture and device.
//   `test/sine` is the machine of the SDK template; `test/dyn-dn2` is the machine with its own parameter pages and voice of the Digitone II.
// Phases, in order, each on the firmware event or state that ends it:
//   1. load: the module's bytes on the card after the reboot, the DSP loader's MOD_DSP completion, the voice row and type, no failure event (`expectModuleLoad`).
//   2. init: the machines pools (types, voice rows, parameter rows) above their value before the load, and the machine's row mask and type in MODULES.
//   3. parameter: a write of the first knob's Sound word, ended by the debug module's PARAM_CHANGE for it (after its baseline event), and the word reads back.
//   4. process: a note, then no fault, no failure event, the module's fault count 0 and its guard on. Under `dsp: 'link'` the DSP runs no module code, so this is all the firmware shows.
//   5. unload: the live job ends with result 0 and no restart; the module is not in MODULES and the pools are as before the load (the capacity read waits on the pools).
//   6. reload: MODULE_COMMIT of the module, the same type and pools as in init, and the knob value kept.
// Whether the machine's audio is right is the SHARC rig's (`packages/sharc-rig-kit`), not this suite's. What the loader does below the firmware stays with the host tests
// (`services/machines/tests/*.rs`, `dkrt-lifecycle`, the assembly tests); this suite shows the shared lifecycle on the real firmware.
// TODO(one-to-one-declarations step 4): the project's inputs become `sdk/decl/imports/machines.toml` and the struct file once 5b has split sdk.toml (docs/plans/one-to-one-declarations.md).
const fixtures: readonly (RuntimeModule & { runOn: ('dt2' | 'dn2')[] })[] = [
  { id: 'test/sine', type: 'machine', contract: 1, dsp: true, runOn: ['dt2', 'dn2'] },
  { id: 'test/dyn-dn2', type: 'machine', contract: 1, dsp: true, runOn: ['dn2'] },
];

for (const fixture of fixtures) {
  runtimeSuite(`machines contract: ${fixture.id}`, { dsp: 'link', devices: fixture.runOn }, (runtime) => {
    let phases: ReturnType<typeof machineCase> | undefined;
    const phase = async (name: keyof ReturnType<typeof machineCase>) => {
      phases ??= machineCase(await runtime(), fixture);
      await phases[name]();
    };
    test('load', () => phase('load'));
    test('init', () => phase('init'));
    test('parameter write', () => phase('param'));
    test('process', () => phase('process'));
    test('unload', () => phase('unload'));
    test('reload', () => phase('reload'));
  });
}
