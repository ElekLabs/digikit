// The emulator's main processor as a `LiveSource`: coverage says what ran, `cf.profile` where the time goes, the PC probe who calls one
// function. Each instrument is taken only when free; the session goes on with those it got.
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
      await coverage.take();
      // a measurement of ours that left the coverage on left the profile on too
      await profile.take(coverage.leftover());
      const notes = () => [coverage.note(), profile.note(), probe.note()].filter((n): n is string => !!n);
      if (!coverage.held() && !profile.held()) throw new Error(notes().join(' '));
      return {
        measures: () => ({ share: profile.held() && 'sampled', ran: coverage.held(), calls: true }),
        notes,
        async read() {
          const ran = await coverage.read();
          if (ran && 'lost' in ran) return ran;
          const cf = await profile.read();
          if (cf && 'lost' in cf) return cf;
          return {
            ...cf?.window,
            samples: cf?.window.samples ?? [],
            ran: ran?.ran ?? [],
            calls: await probe.read(),
          };
        },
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
