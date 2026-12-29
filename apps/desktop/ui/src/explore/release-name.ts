// A release as the page names it.
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import type { FirmwareRelease } from '@digi/workbench-core/host/firmware-index.ts';

export const releaseName = (release: FirmwareRelease) => `${deviceNameOf(release.device)} · OS ${release.firmware}`;
