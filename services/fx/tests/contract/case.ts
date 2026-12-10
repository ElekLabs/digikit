import { expect } from 'vitest';
import { expectModuleLoad } from '../../../../tests/conformance/assert-load.ts';
import { epochOf, expectHealthyAfterNote, expectLiveJob, poolsBeforeLoad, untilPools } from '../../../../tests/conformance/lifecycle.ts';
import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';

/** The fx surface of a module's life on the firmware (load, init, process, unload, reload), one function for each phase, sharing what they carry (the pool before the
 * load, the boot epoch). Per module (`expectFxCase`): load, init, unload. There is no parameter phase: the firmware reports no event for a write to an effect's knob (the debug module's PARAM_CHANGE watches the Sound words of a machine), and a poke read back is only the emulator's memory. */

/** An effect holds one effect slot while it is loaded. */
const POOLS = ['fx.slots'] as const;

export function fxCase(runtime: TestRuntime, module: RuntimeModule) {
  const { dk, session } = runtime;
  const device = session.options.device;
  const state: { baseline?: Record<string, number>; epoch?: number } = {};
  const entry = async () => (await dk.modules()).find((m) => m.name === module.id);

  return {
    /** The module's file goes on the card with the debug module and the firmware restarts onto it (`expectModuleLoad`: bytes, DSP completion, no failure event). */
    async load(): Promise<void> {
      state.baseline = await poolsBeforeLoad(runtime, POOLS);
      await expectModuleLoad(runtime, module, moduleArtifact(device, module.id));
      state.epoch = await epochOf(runtime);
    },

    /** The loader published the effect: a row with a page in MODULES and one effect slot more in the pool. */
    async init(): Promise<void> {
      await untilPools(runtime, POOLS, (used) => used['fx.slots'] === state.baseline!['fx.slots']! + 1, `${module.id} claims an effect slot`);
      expect((await entry())?.effects.length, 'the effect has a page row').toBeGreaterThan(0);
    },

    /** Under `dsp: 'link'` the DSP runs no module code: this phase asserts only that a note leaves the firmware healthy (see `expectHealthyAfterNote`). */
    async process(): Promise<void> {
      await expectHealthyAfterNote(runtime, module);
    },

    /** The module leaves MODULES and its effect slot goes back to the pool. */
    async unload(): Promise<void> {
      await expectLiveJob(runtime, 'unload', module, state.epoch!);
      expect(await entry(), 'the module is not in MODULES').toBeUndefined();
      await untilPools(runtime, POOLS, (used) => used['fx.slots'] === state.baseline!['fx.slots'], `${module.id} gives its effect slot back`);
    },

    /** The module is back with its row and its slot. */
    async reload(): Promise<void> {
      await expectLiveJob(runtime, 'load', module, state.epoch!);
      await untilPools(runtime, POOLS, (used) => used['fx.slots'] === state.baseline!['fx.slots']! + 1, `${module.id} takes its effect slot again`);
      expect((await entry())?.effects.length, 'the effect has a page row again').toBeGreaterThan(0);
    },
  };
}

/** The per-module case: load, init, unload (reload stays in the fixture suite). Run it on a runtime that has booted and holds no module. */
export async function expectFxCase(runtime: TestRuntime, module: RuntimeModule): Promise<void> {
  const fx = fxCase(runtime, module);
  await fx.load();
  await fx.init();
  await fx.unload();
}
