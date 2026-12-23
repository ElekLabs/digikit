import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { sequentialPhases } from '../../../../tests/conformance/lifecycle.ts';
import { runtimeSuite } from '@digi/regression/runtime/runtime-tests.ts';
import { fxCase } from './case.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the shared lifecycle of a run-time effect on the real firmware: module bytes on the card after the reboot, DSP loader completion, the effect slot and page row of the loader, and the live UNLOAD and LOAD jobs ending without a restart or failure event; the DSP runs no module code under link, so the process phase shows only that a note leaves the firmware healthy',
  dsp: 'link',
  modules: ['digikit/debug', 'test/dyn-fx-gain', 'core/services/fx'],
  sources: ['sdk/decl/imports/fx.toml', 'sdk/decl/fx.toml', 'sdk/decl/services/fx.toml'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its debug service (the log, the events and PARAM_CHANGE the test waits on); its own behaviour is not asserted here',
    },
  ],
});

// The fx surface contract: the shared life of a run-time effect on the firmware, driven by a fixture module (never a shipped one), on one daemon per device.
//   `test/dyn-fx-gain` is the effect with one gain page, on the master route. The send route (`test/dyn-fx-gain-send`) and the routing UI stay with core/services/fx-tests.
// Phases, in order, each on the firmware event or state that ends it:
//   1. load: the module's bytes on the card after the reboot, the DSP loader's MOD_DSP completion, no failure event (`expectModuleLoad`).
//   2. init: one effect slot more in the fx.slots pool, and the effect's page row in MODULES.
//   3. param: the kit-scope parameter observer reports the first knob's word changing to the written value, with the value before (VALUE_CHANGED).
//   4. process: a note, then no fault, no failure event, the module's fault count 0 and its guard on. Under `dsp: 'link'` the DSP runs no module code, so this is all the firmware shows.
//   5. unload: the live job ends with result 0 and no restart; the module is not in MODULES and the slot is back in the pool.
//   6. reload: MODULE_COMMIT of the module, the page row and the slot again.
// The param phase uses the debug module's kit-scope parameter observer (PARAM_CHANGE watches only a machine's Sound words). Reload resetting
// the module's state and rebinding its pointers is asserted below the firmware (`runtime/core/scenarios/src/ping_scenarios.rs`), because no module code runs under link.
// Whether the effect's audio is right is the SHARC rig's (`packages/sharc-rig-kit`), not this suite's. What the loader does below the firmware stays with the host tests
// (`services/fx/tests/*.rs`, `dkrt-lifecycle`, the assembly tests); this suite shows the shared lifecycle on the real firmware.
// The record's `sources` are this surface's declaration files (its imports, its struct file and its service file): an edit to one reruns this suite and no other test (docs/plans/one-to-one-declarations.md, step 4).
const fixture: RuntimeModule = { id: 'test/dyn-fx-gain', type: 'fx', contract: 2, dsp: true };

runtimeSuite(`fx contract: ${fixture.id}`, { dsp: 'link' }, (runtime) => {
  sequentialPhases(runtime, (rt) => fxCase(rt, fixture), [['load', 'load'], ['init', 'init'], ['param', 'param'], ['process', 'process'], ['unload', 'unload'], ['reload', 'reload']]);
});
