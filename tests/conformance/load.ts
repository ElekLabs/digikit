import path from 'node:path';
import { repoRoot, type Device } from '@digi/test-support';
import { describe, test } from 'vitest';
import { expectRuntimeBoot } from '@digi/regression/runtime-boot.ts';
import { timePhase, timingContext } from '@digi/regression/timing.ts';
import { FIRMWARE, nothingHere, selectDevices } from '@digi/regression/runtime/devices.ts';
import { runtimeRig } from '@digi/regression/device/runtime-rig.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';

import { loadRuntimeModules, scanRuntimeModules as scanManifests, supportsDevice, type RuntimeModule } from './manifests.ts';

import { expectModuleLoad, expectSeededCard } from './assert-load.ts';
import { loadCard } from './load-card.ts';
import { expectFxCase } from '../../services/fx/tests/lifecycle/case.ts';
import { expectMachineCase } from '../../services/machines/tests/lifecycle/case.ts';

export { expectModuleLoad } from './assert-load.ts';
export type { RuntimeModule } from './manifests.ts';
export function scanRuntimeModules(root = path.join(repoRoot(), 'modules')): RuntimeModule[] {
  return scanManifests(root);
}
export const runtimeModules: readonly RuntimeModule[] = loadRuntimeModules(repoRoot(), {
  manifest: process.env.DIGI_CONFORMANCE_MANIFEST,
  ids: process.env.DIGI_CONFORMANCE_MODULES,
});

// The cell of the module that sets `[conformance] upload = true` (one module, both devices; a small CF-only pack) uploads it over USB. Every other cell starts on a card that
// already holds the module, the debug module and the services, none selected: the install finds the same hashes and skips the upload, then selects, restarts and loads as
// before. The upload costs 8 to 12 minutes of a cell, and the upload protocol does not depend on the module.
// Each cell starts its own daemon. Sessions of a worker reuse one cached run dir (fast boot);
// a cell starts on its seeded card (`expectSeededCard` checks its listing and hashes) or, for the upload cell, on an empty store.
export function conformanceSuite(device: Device): void {
  if (selectDevices([device]).length === 0) return; // the other device of the file's two suites
  const modules = runtimeModules.filter((module) => supportsDevice(module, device));
  if (modules.length === 0) {
    // a module without a port for this device (e.g. a DT2-only machine): nothing to load, but the file must hold a test
    // oxlint-disable-next-line vitest/no-disabled-tests -- a placeholder, not a skipped check: nothing in this run targets the device
    test.skip(nothingHere(`${device}: no module of this run has a ${device} port`), () => {});
    return;
  }
  for (const module of modules) {
    // A machine or effect runs its surface's per-module case (load, parameter write, unload: services/<surface>/tests/lifecycle/case.ts); the fixture suites own the rest of the lifecycle (reload).
    // Tools and LFO shape packs have no surface case: the load alone.
    const surfaceCase = module.type === 'machine' ? expectMachineCase : module.type === 'fx' ? expectFxCase : undefined;
    const surface = surfaceCase ? `${module.type} module` : 'module file';
    const fromCard = !module.upload;
    const claim = !fromCard
      ? `uploads ${module.id} through USB, loads it and registers it without runtime faults`
      : surfaceCase
        ? `loads ${module.id} from the card, takes a parameter write and unloads it without runtime faults`
        : `loads and registers ${module.id} from the card without runtime faults`;
    describe(`${surface} on ${device} ${FIRMWARE[device]}`, () => {
      test(claim, async () => {
        const artifact = moduleArtifact(device, module.id);
        const runtime = await runtimeRig(device, `${surface} ${module.id} ${claim}`, {
          lifecycle: 'fresh',
          image: { kind: 'daemon', patchSet: module.patchSet },
          ...(fromCard ? { cards: { cardImage: loadCard(device, module.id) } } : {}),
          dsp: module.dsp ? 'link' : 'zero',
          safety: { policy: 'off' },
        }).runtime();
        try {
          await expectRuntimeBoot(runtime);
          if (fromCard) await expectSeededCard(runtime, module);
          await timePhase(
            'scenario.body',
            () => (surfaceCase ? surfaceCase(runtime, module) : expectModuleLoad(runtime, module, artifact)),
            timingContext(runtime.session),
          );
        } finally {
          await runtime.close();
        }
      });
    });
  }
}
