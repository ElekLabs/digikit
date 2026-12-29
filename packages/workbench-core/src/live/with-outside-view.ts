// The sampler of the target with what a view from outside the guest adds to it: which instructions ran, and the calls of one function. The
// sampler measures the cost; the outside view measures it only where the sampler cannot.
import type { LiveSession, LiveSource } from './live-source.ts';

export function withOutsideView(sampler: LiveSource, outside: LiveSource): LiveSource {
  return {
    processor: sampler.processor,
    async open(): Promise<LiveSession> {
      const view = await outside.open();
      let sampling: LiveSession | undefined;
      let note: string | undefined;
      const stopSampling = async () => {
        await sampling?.close();
        sampling = undefined;
      };
      return {
        measures: () => ({ ...view.measures(), ...(sampling && { share: sampling.measures().share }) }),
        notes: () => [...view.notes(), ...(sampling?.notes() ?? []), ...(note ? [note] : [])],
        async read() {
          const seen = await view.read();
          if ('lost' in seen || !sampling) return seen;
          const sampled = await sampling.read();
          if ('lost' in sampled) {
            note = `Cost is not measured: ${sampled.lost}.`;
            await stopSampling();
            return seen;
          }
          const { instructions, idle, samples } = sampled;
          return { ...seen, instructions, idle, samples };
        },
        async cost(setting) {
          note = undefined;
          if (!setting) {
            await stopSampling();
            return view.cost(undefined);
          }
          sampling ??= await sampler.open().catch(() => undefined);
          return (sampling ?? view).cost(setting);
        },
        watch: (entry) => view.watch(entry),
        async close() {
          await stopSampling();
          await view.close();
        },
      };
    },
  };
}
