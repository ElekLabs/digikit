// The stage sums of a capture, as dkprof reads them: the same files and calibration as the Profile pane.
import { untrack } from 'solid-js';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { createActiveCalibrations } from '@digi/workbench-core/profile/calibration-active.ts';
import { stageInputOf, type StageFiles, type StageReport } from '@digi/workbench-core/profile/stage-table.ts';
import type { TargetCapture } from '@digi/workbench-core/profile/target-captures.ts';
import type { KeyValue } from '@digi/workbench-core/storage.ts';
import { createDkProfLoader } from '../../dkprof-env';

export function createCaptureStages(deps: { host: Host; stageFiles: StageFiles; storage: KeyValue }) {
  const prof = createDkProfLoader(untrack(() => deps.host));
  const calibrations = createActiveCalibrations(untrack(() => deps.storage));
  return async ({ profile }: TargetCapture): Promise<StageReport> => {
    const { target, firmware_sha256: sha256 } = profile.run ?? {};
    const stages = await stageInputOf({ target, sha256 }, registry.devices, deps.stageFiles);
    const report = (await prof()).profileReport({
      profile,
      stages,
      calibration: calibrations.get(target ?? '')?.doc,
    }) as { stages_unavailable?: string; series: { cpu: string; series: string; stages?: StageReport }[] };
    const found = report.series.find((row) => row.cpu === 'sharc' && row.series === 'pc')?.stages;
    if (!found) throw new Error(report.stages_unavailable ?? 'The capture has no DSP stages.');
    return found;
  };
}
