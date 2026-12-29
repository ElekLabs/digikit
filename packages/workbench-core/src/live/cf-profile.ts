// The `cf.profile` of one core as an instrument of a live measurement: ours while it answers with our owner label, so another tool's is left
// alone and one that a measurement which never ended left on is taken back. Samples only, read and cleared once per window.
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

type Answer = CfAnswer & { enabled: boolean; owner?: string | null };

const OWNER = 'live-run';
const IN_USE = 'Cost is not measured: the emulator’s profiler is in use by another tool.';

export function createCfProfile(rpc: EmuRpc, core: 'main' | 'peer', loan?: ProfilerLoan) {
  const inTurn = createTurns();
  /** The interval of the running profile; undefined while it is not ours. */
  let held: number | undefined;
  let note: string | undefined;
  let endLoan: (() => void) | undefined;

  const read = () => rpc.call<Answer>('cf.profile', { core });
  const start = (interval: number) =>
    rpc.call('cf.profile', { core, enable: true, interval, timing: false, owner: OWNER });
  const stop = () => rpc.call('cf.profile', { core, enable: false });
  const forget = () => {
    held = undefined;
    endLoan?.();
    endLoan = undefined;
  };

  const drop = async () => {
    if (held === undefined) return;
    forget();
    try {
      if ((await read()).owner === OWNER) await stop();
    } catch {
      // the emulator is gone, and its profile with it
    }
  };

  return {
    held: () => held,
    note: () => note,
    /** Switch off a profile of ours that a measurement which never ended left on. */
    takeBack: () =>
      inTurn(async () => {
        try {
          if (held === undefined && (await read()).owner === OWNER) await stop();
        } catch {
          // nothing is loaded that could record one
        }
      }),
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
          const now = await read();
          if (now.enabled && now.owner !== OWNER) {
            held = undefined;
            note = IN_USE;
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
        if (!answer.enabled || answer.owner !== OWNER) {
          forget();
          note = answer.enabled ? IN_USE : 'Cost is not measured: another tool switched the profiler off.';
          return undefined;
        }
        if (answer.restarts) return { lost: 'the firmware was reloaded' };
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
