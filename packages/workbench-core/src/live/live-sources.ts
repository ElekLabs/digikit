// The sources of the running emulator, by what it says it runs.
import type { EmuRpc } from '../host/host.ts';
import { createEmulatorMainSource } from './emulator-main-source.ts';
import { createEmulatorPeerSource } from './emulator-peer-source.ts';
import type { LiveSource } from './live-source.ts';
import type { ProfilerLoan } from './profiler-loan.ts';

export async function emulatorLiveSources(rpc: EmuRpc, profiler?: ProfilerLoan): Promise<LiveSource[]> {
  const { dsp } = await rpc.call<{ dsp?: string }>('status');
  const main = createEmulatorMainSource(rpc, profiler);
  return dsp === 'peer' ? [main, createEmulatorPeerSource(rpc)] : [main];
}
