// A live measurement over a made-up source and made-up names: a real `LiveRun` whose windows end when asked.
import { createFakeExplore } from '@digi/workbench-core/host/fake-firmware-index.ts';
import type { FirmwareFunctionRef } from '@digi/workbench-core/host/firmware-index.ts';
import type { CodeUnit } from '@digi/workbench-core/live/code-names.ts';
import { createLiveRun } from '@digi/workbench-core/live/live-run.ts';
import type { LiveReading, LiveSource } from '@digi/workbench-core/live/live-source.ts';

export function fakeRunning(release: string) {
  const world = {
    release: release as string | undefined,
    refuses: undefined as string | undefined,
    /** What ran in the next window: entry and samples. */
    ran: [] as { entry: number; samples: number }[],
    costs: false,
    watched: undefined as number | undefined,
    subject: 'made-up target',
  };
  let due: (() => void) | undefined;
  const source: LiveSource = {
    processor: 'main',
    async open() {
      if (world.refuses) throw new Error(world.refuses);
      return {
        measures: () => ({ cpus: ['coldfire'], share: world.costs ? 'sampled' : false, ran: true, calls: true }),
        notes: () => [],
        read: async (): Promise<LiveReading> => ({
          instructions: world.costs ? 1000 : undefined,
          samples: world.costs ? world.ran.map(({ entry, samples }) => ({ addr: entry, weight: samples })) : [],
          ran: world.ran.map(({ entry }) => entry),
          calls:
            world.watched === undefined ? undefined : { entry: world.watched, calls: 3, returns: [0x900200, 0x900200] },
        }),
        cost: async (setting) => void (world.costs = !!setting),
        watch: async (entry) => void (world.watched = entry),
        close: async () => {},
      };
    },
  };
  const index = createFakeExplore();
  const unit = async (address: number): Promise<CodeUnit> => {
    const found = await index.function(release, 'coldfire', address);
    const ref: FirmwareFunctionRef | undefined = found ?? undefined;
    return ref
      ? { kind: 'function', id: { release, cpu: ref.cpu, entry: ref.entry }, ref }
      : { kind: 'unknown', address };
  };
  const run = createLiveRun({
    sources: async () => [source],
    names: async () => ({
      get release() {
        return world.release;
      },
      refresh: async () => false,
      identify: (_processor, addresses) => Promise.all(addresses.map(unit)),
    }),
    subject: () => world.subject,
    after: (_ms, work) => {
      due = work;
      return () => void (due = undefined);
    },
  });
  return {
    run,
    world,
    /** Ends the window that is open. */
    elapse: () => due?.(),
  };
}
