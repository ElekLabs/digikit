// Nx plugin: the device profiles that a card-fed sweep reads. The emulator suites whose project file names `sampleCardProfiles` run the sample-card
// device, so a project file names its profiles through `sampleCardProfiles` and no other device's edit selects them. The devices come from the device
// data (`[acceptance] sample_card`, device-files.mjs), so the project files name no device.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { profileFilesOf, sampleCardShorts } from './device-files.mjs';
import { graphNodes } from './graph-build.mjs';

export const createNodesV2 = graphNodes('packages/emulator/tests/firmware/*/project.json', (files, _opts, ctx) =>
  files
    .filter((f) => readFileSync(join(ctx.workspaceRoot, f), 'utf8').includes('"sampleCardProfiles"'))
    .map((f) => [
      f,
      {
        projects: {
          [dirname(f)]: {
            namedInputs: {
              sampleCardProfiles: profileFilesOf(sampleCardShorts(ctx.workspaceRoot), ctx.workspaceRoot).map(
                (glob) => `{workspaceRoot}/${glob}`,
              ),
            },
          },
        },
      },
    ]),
);
