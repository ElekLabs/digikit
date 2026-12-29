// The `cf.profile` of one core as an instrument of a live measurement: taken only when no other tool has it on (nothing tells whose a profile
// is, so one left on is another's), samples only, read and cleared once per window, and switched off when released or taken back.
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
  /** The interval of the running profile; undefined while it is not ours. */
  let held: number | undefined;
  let note: string | undefined;
  let endLoan: (() => void) | undefined;

  const read = () => rpc.call<Answer>('cf.profile', { core });
  const start = (interval: number) => rpc.call('cf.profile', { core, enable: true, interval, timing: false });
  const forget = () => {
    held = undefined;
    endLoan?.();
    endLoan = undefined;
  };

  const drop = async () => {
    if (held === undefined) return;
    forget();
    await rpc.call('cf.profile', { core, enable: false }).catch(() => {});
  };

  return {
    held: () => held,
    note: () => note,
    /** Sample every `interval` instructions from now on. */
    take: (interval: number) =>
      inTurn(async () => {
        // lent before the profile is on, so that a recording which starts meanwhile takes it back after this turn
        endLoan ??= loan?.lend(() =>
          inTurn(async () => {
            await drop();
            note = 'Cost is not measured: a profile recording took the profiler.';
          }),
        );
        try {
          if (held === undefined && (await read()).enabled) {
            note = 'Cost is not measured: the emulator’s profiler is in use by another tool.';
          } else {
            await start(interval);
            held = interval;
            note = undefined;
          }
        } catch (error) {
          note = `Cost is not measured: ${errorText(error)}`;
        }
        if (held === undefined) forget();
      }),
    /** The window since the last read; undefined when the profile is not held. */
    read: (): Promise<CfRead> =>
      inTurn(async () => {
        if (held === undefined) return undefined;
        const answer = await read();
        if (answer.restarts) return { lost: 'the firmware was reloaded' };
        if (!answer.enabled) {
          forget();
          note = 'Cost is not measured: another tool switched the profiler off.';
          return undefined;
        }
        await start(held);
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
    release: () =>
      inTurn(async () => {
        await drop();
        note = undefined;
      }),
  };
}
