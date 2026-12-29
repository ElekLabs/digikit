// The emulator's ColdFire coverage as an instrument of a live measurement: which instructions ran in the window. The recording holds these
// ranges while it is ours, which is also how one left on by a measurement that never ended is known and taken back.
import type { EmuRpc } from '../host/host.ts';
import { errorText } from '@digi/error-text';

/** The DDR window (the firmware and the modules) and the on-chip SRAM of the MCF5441x. */
export const LIVE_RANGES: [number, number][] = [
  [0x4000_0000, 0x4800_0000],
  [0x8000_0000, 0x8001_0000],
];

export type CoverageRead = { ran: number[] } | { lost: string } | undefined;

interface Dump {
  generation: number;
  ranges: [number, number][];
  hits: number[];
}

const same = (ranges: [number, number][]) => JSON.stringify(ranges) === JSON.stringify(LIVE_RANGES);

export function createCoverageRecording(rpc: EmuRpc) {
  let held: { generation: number } | undefined;
  let leftover = false;
  let note: string | undefined;

  const dump = (reset = false) => rpc.call<Dump>('coverage.dump', { reset });

  return {
    held: () => !!held,
    /** The last take found the recording of a measurement of ours that never ended. */
    leftover: () => leftover,
    note: () => note,
    async take(): Promise<void> {
      try {
        const before = await dump();
        leftover = same(before.ranges);
        if (before.ranges.length && !leftover) {
          note = 'Whether a function ran is not measured: another client records coverage.';
          return;
        }
        await rpc.call('coverage.start', { ranges: LIVE_RANGES });
        held = { generation: (await dump()).generation };
        note = undefined;
      } catch (error) {
        note = `Whether a function ran is not measured: ${errorText(error)}`;
      }
    },
    async read(): Promise<CoverageRead> {
      if (!held) return undefined;
      const answer = await dump(true);
      if (answer.generation !== held.generation) return { lost: 'the firmware was reloaded' };
      if (!same(answer.ranges)) {
        held = undefined;
        note = 'Whether a function ran is not measured: the recording was changed by another user of the emulator.';
        return undefined;
      }
      return { ran: answer.hits };
    },
    async release(): Promise<void> {
      if (!held) return;
      held = undefined;
      try {
        if (same((await dump()).ranges)) await rpc.call('coverage.stop');
      } catch {
        // the emulator is gone, and its recording with it
      }
    },
  };
}
