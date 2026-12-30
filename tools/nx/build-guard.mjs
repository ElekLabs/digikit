// The guard set of device runs: the one smallest set per device that follows the build of the daemon (PGO profile, rustc, flags, build recipe), which no other
// device test key holds (docs/TESTING.md "Device test keys and the build guard"). It is the basic device check, the fixed set `gate-device-check-basic:device`
// depends on (tools/gate/device-check-basic/project.json): each of its device runs on a device with a SHARC DSP lists `dist/bytes/daemon-build-<device>.key`
// (written by `verify_build daemons`, `emud-key.mjs build-key`) as a dependent task output, so a retrain or a flag edit reruns those runs and nothing else.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { noDspShorts } from './device-files.mjs';

export const BUILD_KEY = 'dist/bytes/daemon-build-{device}.key';
const CHECK_PROJECT = 'tools/gate/device-check-basic/project.json';

/** The `project:target` of the device runs the basic device check waits for (the target names carry the device). */
export const guardRuns = (workspaceRoot) => {
  const project = JSON.parse(readFileSync(join(workspaceRoot, CHECK_PROJECT), 'utf8'));
  return new Set(
    (project.targets.device.dependsOn ?? [])
      .filter(({ target }) => target.startsWith('test-device')) // the smoke matrix is no device run
      .flatMap(({ projects, target }) => projects.map((name) => `${name}:${target}`)),
  );
};

/** The extra input of the device run `device` of a guard target: the build key of its device; none for a device without a SHARC DSP (no daemon build key). */
export const buildKeyInputs = (device) =>
  noDspShorts().includes(device)
    ? []
    : [{ dependentTasksOutputFiles: BUILD_KEY.replaceAll('{device}', device), transitive: true }];
