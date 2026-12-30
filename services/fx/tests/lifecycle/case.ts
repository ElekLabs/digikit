import { expect } from 'vitest';
import { expectModuleLoad } from '../../../../tests/conformance/assert-load.ts';
import { epochOf, expectHealthyAfterNote, expectLiveJob, poolsBeforeLoad, untilPools } from '../../../../tests/conformance/lifecycle.ts';
import type { RuntimeModule } from '../../../../tests/conformance/manifests.ts';
import { matchesParameterChange, withParameterObserver, type ParameterKey } from '@digi/dk-session';
import { fxProfile } from '@digi/regression/runtime/device-data.ts';
import { pageKit } from '@digi/regression/runtime/fx-pages-ui.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/** The fx surface of a module's life on the firmware (load, init, process, unload, reload), one function for each phase, sharing what they carry (the pool before the
 * load, the boot epoch). Per module (`expectFxCase`): load, init, parameter, unload. Parameter phase: the debug module's kit-scope parameter observer reads the knob's word of the kit's FX array on the firmware's UI task and logs VALUE_CHANGED (PARAM_CHANGE watches only a machine's Sound words). */

/** An effect holds one effect slot while it is loaded. */
const POOLS = ['fx.slots'] as const;
/** The raw value written to the first knob of the first page: half the 0x3200 default of the gain fixture, so it differs from the stored one. */
const WRITTEN = 0x1900;

export function fxCase(runtime: TestRuntime, module: RuntimeModule) {
  const { dk, session } = runtime;
  const device = session.options.device;
  const kit = pageKit(runtime, fxProfile(device));
  const knob: ParameterKey = { scope: 'kit', kind: 'fx.knob1', word: fxProfile(device).fx.value_indices[0]! };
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

    /** The first knob of the effect page is written in the kit's value array; the firmware's observer on that word reports the change with the value before and after. */
    async param(): Promise<void> {
      const events = await runtime.listen();
      await withParameterObserver(dk, events, knob, async (initial, generation) => {
        expect(initial, 'the written value differs from the stored one').not.toBe(WRITTEN);
        await kit.poke(knob.word, WRITTEN);
        const change = await events.until('VALUE_CHANGED', (e) => matchesParameterChange(e, knob, generation, (value) => value === WRITTEN), { withinMs: 5000 });
        expect(change.args[2]! | 0, 'VALUE_CHANGED carries the value before').toBe(initial);
      });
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
  await fx.param();
  await fx.unload();
}
