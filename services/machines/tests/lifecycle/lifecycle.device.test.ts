import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { sequentialPhases } from '../../../../tests/conformance/lifecycle.ts';
import { runtimeSuite } from '@digi/regression/runtime/runtime-tests.ts';
import { machineCase } from './case.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "the shared lifecycle of a run-time machine on the real firmware: module bytes on the card after the reboot, DSP loader completion, the voice row, type and capacity pools of the loader, the Sound word and the debug module's PARAM_CHANGE for a knob write, and the live UNLOAD and LOAD jobs ending without a restart or failure event; the DSP runs no module code under link, so the process phase shows only that a note leaves the firmware healthy",
  dsp: 'link',
  modules: ['digikit/debug', 'test/sine', 'test/dyn-dn2', 'core/services/machines'],
  sources: ['sdk/decl/imports/machines.toml', 'sdk/decl/machine.toml', 'sdk/decl/services/machines.toml'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its debug service (the log, the events and PARAM_CHANGE the test waits on); its own behaviour is not asserted here',
    },
  ],
});

// The machines surface contract: the shared life of a run-time machine on the firmware, driven by fixture modules (never shipped ones), on one daemon per fixture and device.
//   `test/sine` is the machine of the SDK template; `test/dyn-dn2` is the machine with its own parameter pages and voice of the Digitone II.
// Phases, in order, each on the firmware event or state that ends it:
//   1. load: the module's bytes on the card after the reboot, the DSP loader's MOD_DSP completion, the voice row and type, no failure event (`expectModuleLoad`).
//   2. init: the machines pools (types, voice rows, parameter rows) above their value before the load, and the machine's row mask and type in MODULES.
//   3. parameter: a write of the first knob's Sound word, ended by the debug module's PARAM_CHANGE for it (after its baseline event) carrying the value before.
//   4. process: a note, then no fault, no failure event, the module's fault count 0 and its guard on. Under `dsp: 'link'` the DSP runs no module code, so this is all the firmware shows.
//   5. unload: the live job ends with result 0 and no restart; the module is not in MODULES and the pools are as before the load (the capacity read waits on the pools).
//   6. reload: MODULE_COMMIT of the module, the same type and pools as in init.
// Whether the machine's audio is right is the SHARC rig's (`packages/sharc-rig-kit`), not this suite's. What the loader does below the firmware stays with the host tests
// (`services/machines/tests/*.rs`, `dkrt-lifecycle`, the assembly tests); this suite shows the shared lifecycle on the real firmware.
// The record's `sources` are this surface's declaration files (its imports, its struct file and its service file): an edit to one reruns this suite and no other test (docs/plans/one-to-one-declarations.md, step 4).
const fixtures: readonly (RuntimeModule & { runOn: ('dt2' | 'dn2')[] })[] = [
  { id: 'test/sine', type: 'machine', contract: 1, dsp: true, runOn: ['dt2', 'dn2'] },
  { id: 'test/dyn-dn2', type: 'machine', contract: 1, dsp: true, runOn: ['dn2'] },
];

for (const fixture of fixtures) {
  runtimeSuite(`machines contract: ${fixture.id}`, { dsp: 'link', devices: fixture.runOn }, (runtime) => {
    sequentialPhases(runtime, (rt) => machineCase(rt, fixture), [['load', 'load'], ['init', 'init'], ['parameter write', 'param'], ['process', 'process'], ['unload', 'unload'], ['reload', 'reload']]);
  });
}
