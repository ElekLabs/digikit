// A made-up code map small enough to reason about: two DSP blocks and one of the main processor.
import type { FirmwareCodeMap, FirmwareCpu, FirmwareMapFunction } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import { codeAtlas } from '../../src/explore/map/code-atlas';

const found = (entry: number, size: number, name: string | null = null): FirmwareMapFunction => ({
  entry,
  size,
  name,
  label: null,
  mark: name ? 'sure' : null,
});

export const names: Record<FirmwareCpu, string> = { sharc: 'DSP', coldfire: 'Main processor' };

export const dsp: FirmwareCodeMap = {
  cpu: 'sharc',
  functions: [found(0x10, 400, 'Demo filter'), found(0x20, 100), found(0x30, 200, 'Demo knob'), found(0x40, 50)],
  blocks: [
    { name: 'around Demo filter', functions: [0, 1, 2] },
    { name: 'near 40', functions: [3] },
  ],
  calls: [
    [0, 1],
    [2, 0],
    [0, 3],
  ],
  measured: [{ id: 'Demo/Amount@1', page: 'Demo', name: 'Amount', scope: 'track' }],
};

export const main: FirmwareCodeMap = {
  cpu: 'coldfire',
  functions: [found(0x100, 900, 'Card::open'), found(0x200, 300)],
  blocks: [{ name: 'Card', functions: [0, 1] }],
  calls: [[0, 1]],
  measured: [],
};

// the main processor first: the atlas puts the DSP first itself
export const atlas = () => codeAtlas('demo', [main, dsp]);

/** The key of a function of the fixture's release. */
export const key = (cpu: FirmwareCpu, entry: number) => functionKey({ release: 'demo', cpu, entry });
