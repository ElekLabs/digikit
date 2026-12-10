import { expect } from 'vitest';
import { expectModuleLoad } from '../../../../tests/conformance/assert-load.ts';
import { epochOf, expectHealthyAfterNote, expectLiveJob, poolsUsed, untilPools } from '../../../../tests/conformance/lifecycle.ts';
import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';

/** The fx surface of a module's life on the firmware (load, init, parameter write, process, unload, reload), one function for each phase, sharing what they carry (the pool before the
 * load, the boot epoch). Per module (`expectFxCase`): load, parameter, unload. */

/** An effect holds one effect slot while it is loaded. */
const POOLS = ['fx.slots'] as const;
/** The raw value written to the first knob of the first page: half the 0x3200 default of the gain fixture, so it differs from the stored one. */
const WRITTEN = 0x1900;

export function fxCase(runtime: TestRuntime, module: RuntimeModule) {
  const { dk, session } = runtime;
  const device = session.options.device;
  const profile = fxProfile(device);
  const kit = pageKit(runtime, profile);
  const state: { baseline?: Record<string, number>; epoch?: number } = {};
  const entry = async () => (await dk.modules()).find((m) => m.name === module.id);

  return {
    /** The module's file goes on the card with the debug module and the firmware restarts onto it (`expectModuleLoad`: bytes, DSP completion, no failure event). */
    async load(): Promise<void> {
      state.baseline = await poolsUsed(runtime, POOLS);
      await expectModuleLoad(runtime, module, moduleArtifact(device, module.id));
      state.epoch = await epochOf(runtime);
    },

    /** The loader published the effect: a row with a page in MODULES and one effect slot more in the pool. */
    async init(): Promise<void> {
      await untilPools(runtime, POOLS, (used) => used['fx.slots'] === state.baseline!['fx.slots']! + 1, `${module.id} claims an effect slot`);
      expect((await entry())?.effects.length, 'the effect has a page row').toBeGreaterThan(0);
    },

    /** The first knob of the effect page is written in the kit's value array and reads back. */
    async param(): Promise<void> {
      expect(await kit.raw(0), 'the written value differs from the stored one').not.toBe(WRITTEN);
      await kit.poke(profile.fx.value_indices[0]!, WRITTEN);
      expect(await kit.raw(0), 'the kit array holds the written value').toBe(WRITTEN);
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

    /** The module is back with its row and its slot, and the knob keeps the written value. */
    async reload(): Promise<void> {
      await expectLiveJob(runtime, 'load', module, state.epoch!);
      await untilPools(runtime, POOLS, (used) => used['fx.slots'] === state.baseline!['fx.slots']! + 1, `${module.id} takes its effect slot again`);
      expect((await entry())?.effects.length, 'the effect has a page row again').toBeGreaterThan(0);
      expect(await kit.raw(0), 'the knob value is kept').toBe(WRITTEN);
    },
  };
}

/** The per-module case: load, write a parameter, unload (reload stays in the fixture suite). Run it on a runtime that has booted and holds no module. */
export async function expectFxCase(runtime: TestRuntime, module: RuntimeModule): Promise<void> {
  const fx = fxCase(runtime, module);
  await fx.load();
  await fx.init();
  await fx.param();
  await fx.unload();
}
