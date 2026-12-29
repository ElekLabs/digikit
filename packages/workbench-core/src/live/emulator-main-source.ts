// The emulator's main processor as a `LiveSource`: coverage says what ran; `cf.profile` where the time goes and the PC probe who calls one
// function are turned on only when asked for. Each instrument is left alone while another tool has it.
import type { EmuRpc } from '../host/host.ts';
import { createCallProbe } from './call-probe.ts';
import { createCfProfile } from './cf-profile.ts';
import { createCoverageRecording } from './coverage-recording.ts';
import type { LiveSession, LiveSource } from './live-source.ts';
import type { ProfilerLoan } from './profiler-loan.ts';

export function createEmulatorMainSource(rpc: EmuRpc, profiler?: ProfilerLoan): LiveSource {
  return {
    processor: 'main',
    async open(): Promise<LiveSession> {
      const coverage = createCoverageRecording(rpc);
      const profile = createCfProfile(rpc, 'main', profiler);
      const probe = createCallProbe(rpc);
      await probe.takeBack();
      await profile.takeBack();
      await coverage.take();
      if (!coverage.held()) throw new Error(coverage.note());
      return {
        measures: () => ({
          cpus: ['coldfire'],
          share: profile.held() !== undefined && 'sampled',
          ran: coverage.held(),
          calls: probe.watching(),
        }),
        notes: () => [profile.note(), probe.note()].filter((n): n is string => !!n),
        async read() {
          const ran = await coverage.read();
          if ('lost' in ran) return ran;
          const cf = await profile.read();
          if (cf && 'lost' in cf) return cf;
          return {
            ...cf?.window,
            samples: cf?.window.samples ?? [],
            ran: ran.ran,
            calls: await probe.read(),
          };
        },
        cost: (setting) => (setting ? profile.take(setting.interval) : profile.release()),
        watch: (entry) => probe.watch(entry),
        async close() {
          await probe.release();
          await profile.release();
          await coverage.release();
        },
      };
    },
  };
}
