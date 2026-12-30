// Nx plugin: the device-specific inputs of the stock-firmware suite (packages/emulator/tests/firmware/stock). The suite is the oracle of the device that has
// a folder tests/regression/<short>; its files come from the device data (device-files.mjs), so the project file names no device.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DRIVER_SUBJECT_DIRS, DRIVER_SUBJECT_FILES, HARNESS_DIRS, driverSubjectsOf } from './device-test-keys.mjs';
import { deviceShorts, filesOf } from './device-files.mjs';
import { graphNodes } from './graph-build.mjs';

export const createNodesV2 = graphNodes('packages/emulator/tests/firmware/stock/project.json', (files, _opts, ctx) =>
  files.map((f) => {
    const short = deviceShorts(ctx.workspaceRoot).find((s) =>
      existsSync(join(ctx.workspaceRoot, 'tests/regression', s)),
    );
    if (!short) throw new Error('stock-inputs: no device has a stock suite folder tests/regression/<short>');
    const records = JSON.parse(readFileSync(join(ctx.workspaceRoot, f), 'utf8')).metadata?.runtimeAcceptance ?? [];
    return [
      f,
      {
        projects: {
          'packages/emulator/tests/firmware/stock': {
            namedInputs: {
              stockDevice: [
                ...filesOf(short, ctx.workspaceRoot).map((glob) => `{workspaceRoot}/${glob}`),
                // the driver files every key keeps (the protocol, the log layout, the harness folders): the narrow key leaves out the rest of the driver
                ...[
                  ...DRIVER_SUBJECT_FILES,
                  ...DRIVER_SUBJECT_DIRS.map((dir) => `${dir}**/*`),
                  ...HARNESS_DIRS.map((dir) => `${dir}**/*`),
                  ...driverSubjectsOf(records, ctx.workspaceRoot),
                ].map((glob) => `{workspaceRoot}/${glob}`),
                { dependentTasksOutputFiles: `dist/bytes/daemon-test-${short}.key`, transitive: false },
              ],
            },
          },
        },
      },
    ];
  }),
);
