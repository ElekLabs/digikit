// The files of the stage profile as Vite chunks (the chain files of the devices and the `dsp/stage` concern of each port): no file system at run time.
import { portConcern } from '@digi/devices/ports-vite';
import type { StageFiles } from '@digi/workbench-core/profile/stage-table.ts';

const chains: Record<string, () => Promise<string>> = import.meta.glob('../../../../devices/*-chain.toml', {
  query: '?raw',
  import: 'default',
});

export const stageFiles: StageFiles = {
  chain: (stem) => chains[`../../../../devices/${stem}-chain.toml`]?.(),
  stage: (portId) => portConcern(portId, 'dsp/stage', true),
};
