import type { SamplesSlot } from '@digi/workbench-core/transfer/env.ts';
import SamplesMode from './SamplesMode.tsx';
import type { SamplesApp } from '@digi/workbench-core/transfer/samples/app.ts';

export function createSamplesSlot(samples: SamplesApp): SamplesSlot {
  return { ...samples.transfer, Mode: (props) => <SamplesMode ctx={props.ctx} samples={samples} /> };
}
