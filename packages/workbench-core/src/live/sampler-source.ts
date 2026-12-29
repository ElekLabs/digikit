// The sampler of the target's debug module as a `LiveSource`: the same on every target that has it, device or emulator. Its samples are both
// what was seen running and where the time went: a function it does not list may have run. The module stops by itself when nothing reads it.
import { DkError } from '@digi/dk-session';
import type { SamplerClient, SamplerStatus } from '@digi/dk-session/sampler';
import { errorText } from '@digi/error-text';
import { COST_SETTINGS, LiveRefusal, type LiveSession, type LiveSource } from './live-source.ts';

const ENDED: Record<Exclude<SamplerStatus, 'running'>, string> = {
  off: 'the sampler stopped',
  lapsed: 'the sampler stopped: it was not read',
  lost: 'the sampler lost its timer',
  unavailable: 'not available on this device',
};

/** The sampler's state, or why this target has none. A debug module from before the sampler refuses its operations like no module at all. */
async function probe(sampler: SamplerClient) {
  const state = await sampler.state().catch((error: unknown) => {
    if (error instanceof DkError && error.status === 'E_PROTO')
      throw new LiveRefusal('Debug is not installed', 'install-debug');
    throw error;
  });
  if (state.status === 'unavailable') throw new LiveRefusal('Not available on this device');
  return state;
}

export function createSamplerSource(connect: () => Promise<SamplerClient>): LiveSource {
  return {
    processor: 'main',
    async open(): Promise<LiveSession> {
      const sampler = await connect();
      if ((await probe(sampler)).status === 'running') throw new Error('Cost not measured: sampler in use');
      let { window, rate } = await sampler.start(COST_SETTINGS.normal.perSecond);
      let note: string | undefined;
      return {
        measures: () => ({ cpus: ['coldfire'], share: 'sampled', ran: false, calls: false }),
        // the rate is said always: with the cost off the sampler still runs
        notes: () => [`${rate.toLocaleString('en-US')} samples/s`, ...(note ? [note] : [])],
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
            rate = (await sampler.start((setting ?? COST_SETTINGS.coarse).perSecond)).rate;
            note = undefined;
          } catch (error) {
            note = `Rate not changed: ${errorText(error)}`;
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
