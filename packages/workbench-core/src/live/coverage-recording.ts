// The emulator's ColdFire coverage as an instrument of a live measurement: which instructions ran in the window. The recording holds these
// ranges while it is ours, which is also how one left on by a measurement that never ended is known and taken back.
import type { EmuRpc } from '../host/host.ts';
import { errorText } from '@digi/error-text';

/** The DDR window (the firmware and the modules) and the on-chip SRAM of the MCF5441x. */
export const LIVE_RANGES: [number, number][] = [
  [0x4000_0000, 0x4800_0000],
  [0x8000_0000, 0x8001_0000],
];

export type CoverageRead = { ran: number[] } | { lost: string };

interface Dump {
  generation: number;
  ranges: [number, number][];
  hits: number[];
}

const same = (ranges: [number, number][]) => JSON.stringify(ranges) === JSON.stringify(LIVE_RANGES);

export function createCoverageRecording(rpc: EmuRpc) {
  let held: { generation: number } | undefined;
  let note: string | undefined;

  const dump = (reset = false) => rpc.call<Dump>('coverage.dump', { reset });
  /** Why a dump is not of our recording; undefined when it is. */
  const lostBy = (answer: Dump): string | undefined => {
    if (answer.generation !== held!.generation) return 'the firmware was reloaded';
    if (!same(answer.ranges)) return 'another tool took over the coverage recording';
  };
  const release = async () => {
    if (!held) return;
    held = undefined;
    try {
      if (same((await dump()).ranges)) await rpc.call('coverage.stop');
    } catch {
      // the emulator is gone, and its recording with it
    }
  };

  return {
    held: () => !!held,
    note: () => note,
    async take(): Promise<void> {
      try {
        const before = await dump();
        if (before.ranges.length && !same(before.ranges)) {
          note = 'What runs cannot be measured: the emulator’s coverage is in use by another tool.';
          return;
        }
        await rpc.call('coverage.start', { ranges: LIVE_RANGES });
        try {
          held = { generation: (await dump()).generation };
        } catch (error) {
          await rpc.call('coverage.stop').catch(() => {});
          throw error;
        }
        note = undefined;
      } catch (error) {
        note = `What runs cannot be measured: ${errorText(error)}`;
      }
    },
    /** What ran since the last read. A recording that is no longer ours is left as it is. */
    async read(): Promise<CoverageRead> {
      if (!held) return { lost: 'the coverage recording is off' };
      // looked at without a reset first: the hits of another's recording are not ours to drop
      let lost = lostBy(await dump());
      if (lost) return { lost };
      const answer = await dump(true);
      lost = lostBy(answer);
      return lost ? { lost } : { ran: answer.hits };
    },
    release,
  };
}
