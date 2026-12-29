// The sources of a target, by what it has. The sampler of its debug module is the standard one of the main processor; an emulator also has a
// view from outside the guest, which adds to it, and the second ColdFire of a board that has one.
import type { SamplerClient } from '@digi/dk-session/sampler';
import type { EmuRpc } from '../host/host.ts';
import { createEmulatorMainSource } from './emulator-main-source.ts';
import { createEmulatorPeerSource } from './emulator-peer-source.ts';
import type { LiveSource } from './live-source.ts';
import type { ProfilerLoan } from './profiler-loan.ts';
import { createSamplerSource } from './sampler-source.ts';
import { withOutsideView } from './with-outside-view.ts';

export interface LiveTarget {
  sampler(): Promise<SamplerClient>;
  /** The controller of an emulator, when the target is one. */
  emulator?: { rpc: EmuRpc; profiler?: ProfilerLoan };
}

export async function liveSources({ sampler, emulator }: LiveTarget): Promise<LiveSource[]> {
  const standard = createSamplerSource(sampler);
  if (!emulator) return [standard];
  const { rpc, profiler } = emulator;
  const { dsp } = await rpc.call<{ dsp?: string }>('status');
  const main = withOutsideView(standard, createEmulatorMainSource(rpc, profiler));
  return dsp === 'peer' ? [main, createEmulatorPeerSource(rpc)] : [main];
}
