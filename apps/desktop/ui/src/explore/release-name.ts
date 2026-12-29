// A release as the page names it.
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import type { FirmwareExploreHost } from '@digi/workbench-core/host/firmware-index.ts';

type Release = Awaited<ReturnType<FirmwareExploreHost['releases']>>[number];

export const releaseName = (release: Release) => `${deviceNameOf(release.device)} · OS ${release.firmware}`;
