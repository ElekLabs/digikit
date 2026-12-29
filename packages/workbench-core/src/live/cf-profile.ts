// The `cf.profile` of one core as an instrument of a live measurement: taken only when no other has it on, read and cleared once per window,
// and switched off when released or taken back.
import type { EmuRpc } from '../host/host.ts';
import { cfPart, type CfAnswer } from '../profile/profile-artifact.ts';
import { errorText } from '@digi/error-text';
import { createTurns } from './turns.ts';
import type { ProfilerLoan } from './profiler-loan.ts';

export interface CfWindow {
  instructions: number;
  idle: number;
  samples: { addr: number; weight: number }[];
}

export type CfRead = { window: CfWindow } | { lost: string } | undefined;

type Answer = CfAnswer & { enabled: boolean };

export function createCfProfile(rpc: EmuRpc, core: 'main' | 'peer', loan?: ProfilerLoan) {
  const inTurn = createTurns();
  let held = false;
  let note: string | undefined;
  let endLoan: (() => void) | undefined;

  const read = () => rpc.call<Answer>('cf.profile', { core });
  const set = (enable: boolean) => rpc.call('cf.profile', { core, enable });

  const drop = async () => {
    if (!held) return;
    held = false;
    endLoan?.();
    await set(false).catch(() => {});
  };

  return {
    held: () => held,
    note: () => note,
    /** `leftover`: a measurement of ours that never ended left it on, so it is ours to take. */
    take: (leftover = false) =>
      inTurn(async () => {
        // lent before the profile is on, so that a recording which starts meanwhile takes it back after this turn
        endLoan = loan?.lend(() =>
          inTurn(async () => {
            await drop();
            note = 'Shares are not measured: a profile recording took the profiler. Start again after it.';
          }),
        );
        try {
          if ((await read()).enabled && !leftover) {
            note = 'Shares are not measured: another profile recording has the emulator’s profiler on.';
          } else {
            await set(true);
            held = true;
            note = undefined;
          }
        } catch (error) {
          note = `Shares are not measured: ${errorText(error)}`;
        }
        if (!held) endLoan?.();
      }),
    /** The window since the last read; undefined when the profile is not held. */
    read: (): Promise<CfRead> =>
      inTurn(async () => {
        if (!held) return undefined;
        const answer = await read();
        if (answer.restarts) return { lost: 'the firmware was reloaded' };
        if (!answer.enabled) {
          held = false;
          endLoan?.();
          note = 'Shares are not measured: the profiler was switched off by another user of the emulator.';
          return undefined;
        }
        await set(true);
        const part = cfPart(undefined, answer);
        const of = (path: string) => part.metrics.find((m) => m.name === `path.${path}.instructions`)?.value ?? 0;
        const rows = part.raw as { addr: number; count: number; series: string }[];
        return {
          window: {
            instructions: part.metrics
              .filter((m) => m.name.endsWith('.instructions'))
              .reduce((sum, m) => sum + (m.value ?? 0), 0),
            idle: of('idle_skip'),
            samples: rows.filter((r) => r.series === 'pc').map((r) => ({ addr: r.addr, weight: r.count })),
          },
        };
      }),
    release: () => inTurn(drop),
  };
}
