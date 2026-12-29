// The preview's live measurement: a real `LiveRun` over a made-up source. In each window a few of the made-up
// functions of the fake firmware index "ran", a different few each time.
import { createFakeExplore, FAKE_RELEASES } from '@digi/workbench-core/host/fake-firmware-index.ts';
import { createLiveRun, type LiveRun } from '@digi/workbench-core/live/live-run.ts';
import type { CodeUnit } from '@digi/workbench-core/live/code-names.ts';
import type { LiveSource } from '@digi/workbench-core/live/live-source.ts';

const release = FAKE_RELEASES[0]!.sha256;
/** Made-up entries of the fake index's main processor: the two with a page, then some of the filler. */
const ENTRIES = [0x900100, 0x900200, ...Array.from({ length: 160 }, (_, i) => 0xa00000 + i * 0x90)];

export function createWorkbenchLiveRun(_deps: unknown): LiveRun {
  const index = createFakeExplore({ filler: 1500 });
  let windows = 0;
  let watched: number | undefined;
  let costs = false;
  const source: LiveSource = {
    processor: 'main',
    async open() {
      return {
        measures: () => ({ cpus: ['coldfire'], share: costs ? 'sampled' : false, ran: true, calls: true }),
        notes: () => [],
        async read() {
          windows++;
          const ran = ENTRIES.filter((_, i) => i < 2 || (i * 7 + windows * 3) % 9 === 0);
          return {
            instructions: costs ? 100_000 : undefined,
            samples: costs ? ran.map((addr, i) => ({ addr, weight: Math.round(30_000 / (i + 2) ** 1.4) })) : [],
            ran,
            calls: watched === undefined ? undefined : { entry: watched, calls: 12, returns: [0x900200, 0x900200] },
          };
        },
        cost: async (setting) => void (costs = !!setting),
        watch: async (entry) => void (watched = entry),
        close: async () => {},
      };
    },
  };
  const unit = async (address: number): Promise<CodeUnit> => {
    const ref = await index.function(release, 'coldfire', address);
    return ref
      ? { kind: 'function', id: { release, cpu: ref.cpu, entry: ref.entry }, ref }
      : { kind: 'unknown', address };
  };
  return createLiveRun({
    sources: async () => [source],
    names: async () => ({
      release,
      refresh: async () => false,
      identify: (_processor, addresses) => Promise.all(addresses.map(unit)),
    }),
    subject: () => 'preview',
  });
}
