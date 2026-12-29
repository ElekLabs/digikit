// The sampler service of the target as a `LiveSource`: the same on every target that has it. Its samples are both what was seen
// running and where the time went: a function it does not list may have run. The service stops by itself when nobody reads.
import { errorText } from '@digi/error-text';
import type { SamplerClient, SamplerStatus } from '@digi/dk-session/sampler';
import { COST_SETTINGS, type LiveSession, type LiveSource } from './live-source.ts';

const ENDED: Record<Exclude<SamplerStatus, 'running'>, string> = {
  off: 'the sampler is off on the target',
  lapsed: 'the sampler stopped because nothing read it',
  lost: 'the firmware took the sampler’s timer',
};

export function createSamplerSource(sampler: SamplerClient): LiveSource {
  return {
    processor: 'main',
    async open(): Promise<LiveSession> {
      if ((await sampler.state()).status === 'running')
        throw new Error('Cost is not measured: the sampler is in use by another tool.');
      let { window } = await sampler.start(COST_SETTINGS.coarse.perSecond);
      let note: string | undefined;
      return {
        measures: () => ({ cpus: ['coldfire'], share: 'sampled', ran: false, calls: false }),
        notes: () => (note ? [note] : []),
        async read() {
          const got = await sampler.read(window);
          if (got.status !== 'running') return { lost: ENDED[got.status] };
          window = got.window;
          return {
            instructions: got.taken,
            idle: got.idle,
            samples: got.rows.map(({ addr, count }) => ({ addr, weight: count })),
            ran: [],
          };
        },
        async cost(setting) {
          try {
            await sampler.start((setting ?? COST_SETTINGS.coarse).perSecond);
            note = undefined;
          } catch (error) {
            note = `The rate did not change: ${errorText(error)}`;
          }
        },
        watch: async () => {},
        close: () =>
          sampler.stop().then(
            () => {},
            () => {},
          ),
      };
    },
  };
}
