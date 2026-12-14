// Helpers of the admission tests (planner outcomes of a command in a state): the refusals as the planner words them, and the state of a run.
import type { Command } from '../../src/session/command';
import type { plan } from '../../src/session/planner';
import type { SessionFacts } from '../../src/session/session-state';
import { facts, run } from './session-facts';

export const wait = (reason: string, holder?: string) => ({
  kind: 'refused',
  why: 'wait',
  reason,
  ...(holder && { holder }),
});
export const dropped = (reason: string) => ({ kind: 'refused', why: 'dropped', reason });
/** How the queue takes the command, or why not. */
export const admitted = (outcome: ReturnType<typeof plan>) => (outcome.kind === 'plan' ? outcome.admit : outcome);

/** An open session with `over` as its main run (and `next` waiting behind it). */
export const running = (over: Parameters<typeof run>[0], next?: Command['kind']): SessionFacts =>
  facts({ state: { kind: 'open', run: run(over), ...(next && { next }) } });

/** The startup boot: the run has committed its leave (the workspace is the new one) and is booting its card. */
export const startupBoot = () =>
  facts({
    state: {
      kind: 'open',
      run: run({ command: 'startup', label: 'Starting emulator', booting: true, leaves: true }),
    },
    card: 'starting',
  });

export const edit: Command = { kind: 'rename', name: 'X' };
export const save: Command = { kind: 'save' };
export const autosave: Command = { kind: 'autosave', why: 'edit' };
