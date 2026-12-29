// The emulator's second ColdFire as a `LiveSource`: `cf.profile {core: "peer"}` only. There is no coverage and no PC probe on that core, so
// its samples are also what says which code runs.
import type { EmuRpc } from '../host/host.ts';
import { createCfProfile } from './cf-profile.ts';
import { COST_SETTINGS, type CostSetting, type LiveSession, type LiveSource } from './live-source.ts';

export function createEmulatorPeerSource(rpc: EmuRpc): LiveSource {
  return {
    processor: 'peer',
    async open(): Promise<LiveSession> {
      const profile = createCfProfile(rpc, 'peer');
      const sample = (setting: CostSetting = COST_SETTINGS.coarse) => profile.take(setting.interval);
      const notes = () => [profile.note()].filter((n): n is string => !!n);
      await sample();
      if (profile.held() === undefined) throw new Error(notes().join(' '));
      return {
        measures: () => {
          const interval = profile.held();
          return {
            // the second ColdFire's program is in no database
            cpus: [],
            share: interval !== undefined && (interval === 1 ? 'counted' : 'sampled'),
            ran: false,
            calls: false,
          };
        },
        notes,
        async read() {
          const cf = await profile.read();
          if (cf && 'lost' in cf) return cf;
          return { ...cf?.window, samples: cf?.window.samples ?? [], ran: [] };
        },
        cost: sample,
        watch: async () => {},
        close: () => profile.release(),
      };
    },
  };
}
