// The `patchkit` targets that make the acceptance images: `device-images--<device>` for each device with an acceptance cell, and `device-images`, the
// merge of the three that writes the aggregate dist/bytes/images.sha256 (docs/TESTING.md "Device images"). A device task depends on the target of its
// own device only (device-tests.mjs), so an image of another device is never built for it. Each target keys on its own device's firmware, device
// file and ports; the module manifests, the objects and the patchkit binary are shared.
import { BUILD_DEP_OUTPUTS } from './not-build-inputs.mjs';
import { cellShorts, otherFiles } from './device-files.mjs';

/** The target that makes the images of `device`. */
export const deviceImagesTarget = (device) => `device-images--${device}`;
/** The outputs of that target: its digests and the files they are of; no other target writes one of them. */
const outputsOf = (device) => [
  `{workspaceRoot}/dist/bytes/images-${device}.sha256`,
  `{workspaceRoot}/dist/bytes/images-${device}-set-*.sha256`,
  `{workspaceRoot}/dist/bytes/images-${device}-roots.sha256`,
  `{workspaceRoot}/dist/bytes/images/${device}`,
];
const SCRIPTS = [
  '{workspaceRoot}/tools/nx/device-images.mjs',
  '{workspaceRoot}/tools/nx/image-jobs.mjs',
  '{workspaceRoot}/tools/nx/device-inputs.mjs',
  '{workspaceRoot}/tools/nx/device-files.mjs',
  '{workspaceRoot}/tools/nx/graph-build.mjs',
  '{workspaceRoot}/tools/nx/port-entries.mjs',
  '{workspaceRoot}/tools/nx/module-manifests.mjs',
];

const perDevice = (device) => ({
  executor: 'nx:run-commands',
  cache: true, // a hit restores the digests and dist/bytes/images/<device>; the key holds the firmware bytes and everything patchkit apply reads
  parallelism: true,
  description: `Writes dist/bytes/images-${device}.sha256 and the split digests images-${device}-set-<set>.sha256 and images-${device}-roots.sha256, and dist/bytes/images/${device}/: the hash of the image \`patchkit apply\` makes from the acceptance firmware of ${device} with each patch set and each static root set (image-roots.json), and the files they are of.`,
  inputs: [
    ...SCRIPTS,
    '{workspaceRoot}/tests/regression/runtime/image-roots.json',
    // patchkit apply reads these at run time (the binary embeds only some of them): the device files, the ports and the manifests. The files
    // of the other devices are no input: an edit of them cannot change an image of this one (device-files.mjs).
    '{workspaceRoot}/devices/**/*',
    '{workspaceRoot}/ports/*-*/**/*.toml',
    ...otherFiles(device).map((glob) => `!{workspaceRoot}/${glob}`),
    '{workspaceRoot}/ports/fw/**/*',
    '{workspaceRoot}/{modules,runtime,services}/**/module.toml',
    '{workspaceRoot}/tests/fixtures/modules/**/module.toml',
    // the stock image is untracked: hash its bytes and the environment overrides (a module root override refuses reuse)
    // the files the loader opens besides module.toml (payloads, registry index tables): derived from the manifests
    { runtime: `node tools/nx/firmware-hash.mjs --syx --device ${device} --overrides --module-files` },
    BUILD_DEP_OUTPUTS,
    { externalDependencies: ['smol-toml'] },
  ],
  // the objects of the image modules, and of the system package's projects: apply reads them all, though they are no image modules (a fresh lane lacks their objects)
  dependsOn: [
    'cli',
    {
      target: 'build-objects',
      projects: ['tag:acceptance-image', 'core/digikit-menu', 'core/ui-components', 'core/package-shared'],
    },
  ],
  outputs: outputsOf(device),
  options: { command: `node tools/nx/device-images.mjs --device ${device}`, cwd: '.' },
});

/** The targets of the patchkit project: one per acceptance device, and the merge. */
export const deviceImageTargets = () => {
  const devices = cellShorts();
  return {
    ...Object.fromEntries(devices.map((device) => [deviceImagesTarget(device), perDevice(device)])),
    'device-images': {
      executor: 'nx:run-commands',
      cache: true,
      parallelism: true,
      description:
        'Writes dist/bytes/images.sha256: the lines of dist/bytes/images-<device>.sha256 of every acceptance device, in the order of the device files. It builds no image: the device-images--<device> targets it depends on do. Depend on this one for the images of every device, on a device-images--<device> for one.',
      inputs: [
        '{workspaceRoot}/tools/nx/device-images.mjs',
        '{workspaceRoot}/tools/nx/device-inputs.mjs',
        '{workspaceRoot}/tools/nx/device-files.mjs',
        '{workspaceRoot}/tools/nx/graph-build.mjs',
        { dependentTasksOutputFiles: 'dist/bytes/images-*.sha256', transitive: false },
        { externalDependencies: ['smol-toml'] },
      ],
      dependsOn: devices.map(deviceImagesTarget),
      outputs: ['{workspaceRoot}/dist/bytes/images.sha256'],
      options: { command: 'node tools/nx/device-images.mjs --merge', cwd: '.' },
    },
  };
};
