import { type Device, renderShots } from '@digi/test-support';
import { aggregate } from '../aggregate-error.ts';
import { record } from './artifacts.ts';
import { evidence, evidenceCollector, type RequireAudible } from './fx-evidence.ts';
import { fxProfile, type FxProfile } from './device-data.ts';
import { expectProjectSaveReport, expectSafetyReport, fileSectors } from './lifetime-safety.ts';
import { runtimeRig } from '../device/runtime-rig.ts';
import type { FxCardPreset } from '@digi/test-support/rig/fx-card-preset';

export type { FxProfile, FxCardPreset };
// The helpers moved to files of their own; importers still reach them here.
export { dropsService } from './fx-service-drop.ts';
export { drainInputs } from './input-drain.ts';
export { shot } from './fx-shot.ts';
export { readTextRows } from './text-rows.ts';
export { withPausedFxProtocol } from './paused-fx-protocol.ts';
export { inspectFxBoot } from './fx-boot-inspection.ts';
export { selectSine } from './sine-selection.ts';

export interface PreparedFxSessionOptions {
  image: {
    name: string;
    modules: string[];
    inventory: string[];
    symbols: string[];
    policy: 'default' | 'fx-kit' | 'fx-routes';
  };
  initial: string;
  presets: Record<string, FxCardPreset>;
  requireAudible?: RequireAudible;
  /** The test saves the project, so the project service adds its file to the module store: the store sectors are checked against the files of the case's card. */
  savesProject?: boolean;
  /**
   * The rig's default (`link`) applies when omitted. A test that reads audio, frames or a word the DSP writes declares `'sharc'`.
   */
  dsp?: 'sharc' | 'link';
}

/** One exact image/plan/write-watch policy per owned fixture. Independent cards reload in the same daemon. */
export function withPreparedFxSession(device: Device, scope: string, config: PreparedFxSessionOptions) {
  if (!Object.hasOwn(config.presets, config.initial)) throw new Error(`unknown initial route preset ${config.initial}`);
  const { inventory, modules, symbols, policy } = config.image;
  if (policy !== 'default' && policy !== 'fx-kit' && policy !== 'fx-routes')
    throw new Error('prepared FX image requires an explicit safety policy');
  let profile: FxProfile;
  const parts = () => reusable.parts();
  const rig = runtimeRig(device, scope, {
    image: { kind: 'listed', roots: modules, symbols: [...symbols, 'DKRT_MEM'] },
    dsp: config.dsp,
    cards: {
      presets: config.presets,
      inventory: { modules: inventory, kind: 'fx-route-preset', pinImage: true },
      initialPreset: config.initial,
    },
    safety: { policy },
    evidence: {
      caseEnd: (runtime, tag) => collectEvidence(runtime, tag),
      afterClose: async () => {
        const { artifacts, watch } = parts();
        const results = await Promise.allSettled([
          (async () => {
            const report = watch!.afterClose();
            if (!config.savesProject) return expectSafetyReport(report);
            const cards = await Promise.all(
              Object.keys(config.presets).map((name) => reusable.baseline(name).cardImage),
            );
            expectProjectSaveReport(report, await fileSectors(cards, device));
          })(),
          (async () => record(artifacts, 'rendered-shots', renderShots(artifacts)))(),
        ]);
        const errors = results.filter((result) => result.status === 'rejected').map((result) => result.reason);
        if (errors.length === 1) throw errors[0];
        if (errors.length > 1) throw aggregate(errors, 'route lifetime safety and screenshot rendering failed');
      },
    },
  });
  const collectEvidence = evidenceCollector(config, () => parts().artifacts, rig.overlays, evidence);
  const reusable = rig.reusable({
    afterPrepare: ({ artifacts }) => {
      profile = fxProfile(device);
      record(artifacts, 'profile', profile);
    },
  });
  return {
    fixture: reusable.fixture,
    get plan() {
      return parts().prepared!.plan;
    },
    get artifacts() {
      return parts().artifacts;
    },
    get profile() {
      return profile;
    },
    get slots() {
      return profile.fx_slots;
    },
    get sendSlots() {
      return profile.send_slots;
    },
    baseline: reusable.baseline,
    evidence: collectEvidence,
  };
}
