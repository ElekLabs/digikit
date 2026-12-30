import type { Device } from '@digi/test-support';
import { runtimeRig as packageRig, type RigSteps, type RuntimeRig } from '@digi/test-support/device/runtime-rig';
import { coverageRecorder } from '../runtime/coverage-recorder.ts';
import { replayRuntime } from '../runtime/trace-replay.ts';
import type { RigOptions } from '../runtime/rig/rig-options.ts';

export * from '@digi/test-support/device/runtime-rig';

/** The rig of the package with the trace replay and the guest coverage of tests/regression (`DIGI_COVERAGE=1`), which the package cannot import. */
export function runtimeRig(device: Device, scope: string, o: RigOptions = {}, steps?: RigSteps): RuntimeRig {
  const coverage = process.env.DIGI_COVERAGE === '1' ? coverageRecorder(device) : undefined;
  return packageRig(device, scope, o, steps, { replayRuntime, coverage });
}
