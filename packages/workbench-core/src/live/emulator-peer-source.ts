// The emulator's second ColdFire as a `LiveSource`: `cf.profile {core: "peer"}` only, which counts every instruction. There is no coverage and
// no PC probe on that core.
import type { EmuRpc } from '../host/host.ts';
import { createCfProfile } from './cf-profile.ts';
import type { LiveSession, LiveSource } from './live-source.ts';

export function createEmulatorPeerSource(rpc: EmuRpc): LiveSource {
  return {
    processor: 'peer',
    async open(): Promise<LiveSession> {
      const profile = createCfProfile(rpc, 'peer');
      await profile.take();
      const notes = () => [profile.note()].filter((n): n is string => !!n);
      if (!profile.held()) throw new Error(notes().join(' '));
      return {
        measures: () => ({ share: profile.held() && 'counted', ran: false, calls: false }),
        notes,
        async read() {
          const cf = await profile.read();
          if (cf && 'lost' in cf) return cf;
          return { ...cf?.window, samples: cf?.window.samples ?? [], ran: [] };
        },
        watch: async () => {},
        close: () => profile.release(),
      };
    },
  };
}
