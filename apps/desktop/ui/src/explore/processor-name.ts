import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';

export const processorName: Record<FirmwareCpu, string> = { sharc: 'DSP', coldfire: 'Main processor' };
