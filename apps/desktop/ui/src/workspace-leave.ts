// Leaving the open workspace (Close, Open, New, Quit): the question Save, Don't Save or Cancel, the wait for the writes that run, and the
// quit the app asks of the page. The decisions are pure (`workspace-decisions.ts`, `settleWrites`); the owner runs them on the workspace.
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import { closePrompt, leaveVerdict, slowPrompt, type LeaveAction, type LeaveChoice } from './workspace-decisions';
import type { Persister, PersistRequest } from './workspace-persister';

/** How long a Close or a quit waits for the writes that run before it asks. */
export const WRITES_WAIT_MS = 30_000;

/** The answer to the question of a slow write: leave without it, wait again, or stay (Cancel). */
export type SlowChoice = 'leave' | 'wait' | 'cancel';

/**
 * Wait for the writes that run, at most `ms` at a time. A write that is still running then is asked about: Keep Waiting waits again, the
 * other button goes on without it, Cancel stays. The write itself is never stopped (a big base copy takes the time it takes).
 */
export async function settleWrites(options: {
  idleWithin(ms: number): Promise<boolean>;
  ask(): Promise<SlowChoice>;
  ms?: number;
}): Promise<'idle' | 'anyway' | 'cancel'> {
  for (;;) {
    if (await options.idleWithin(options.ms ?? WRITES_WAIT_MS)) return 'idle';
    const choice = await options.ask();
    if (choice === 'leave') return 'anyway';
    if (choice === 'cancel') return 'cancel';
  }
}

export function createLeave(options: {
  persister: Pick<Persister, 'persist' | 'idleWithin'>;
  document: { root(): string | undefined; current(): WorkspaceDocument | undefined; changed(): boolean };
  card(): string | undefined;
  isSlot(): boolean;
  name(): string;
  /** What Save asks of a persist. */
  saveRequest(quiet: boolean): PersistRequest;
  /** Keep the unsaved slot (with the running state, when it is asked for). */
  checkpointSlot(snapshot: boolean): Promise<void>;
  /** The question of leaving a workspace with changes: Save, Don't Save or Cancel. */
  decide(prompt: { message: string; save: string; discard: string }): Promise<LeaveChoice>;
  /** The question of a write that takes too long. */
  slow(prompt: { message: string; leave: string; wait: string }): Promise<SlowChoice>;
  /** Delete the working folder of document `id`. */
  discardWorking(id: string): Promise<void>;
  logFailure(text: string): (e: unknown) => void;
}) {
  /** The unsaved changes are being deleted: the autosave must not write them back. */
  let leaving = false;

  /** Wait for the writes that run (an autosave, a Save): after they ended nothing writes the workspace until the user asks again. */
  const settle = (action: LeaveAction) =>
    settleWrites({
      idleWithin: (ms) => options.persister.idleWithin(ms),
      ask: () => options.slow(slowPrompt(action)),
    });

  /**
   * Leaving the open workspace: asks Save, Don't Save or Cancel when it has changes or a live card. Save leaves only when it worked; Don't
   * Save deletes the working folder, after the autosave is off and the writes that run have ended (so none writes it back).
   */
  async function mayLeave(action: LeaveAction): Promise<boolean> {
    const prompt = closePrompt(
      { mounted: !!options.card(), slot: options.isSlot(), changed: options.document.changed(), name: options.name() },
      action,
    );
    let discard = false;
    if (prompt) {
      const choice = await options.decide(prompt);
      const saved = choice === 'save' && (await options.persister.persist(options.saveRequest(false)));
      const verdict = leaveVerdict(choice, saved);
      if (!verdict.leave) return false;
      discard = verdict.discardWorking;
    }
    const id = options.document.current()?.id;
    if (discard) leaving = true;
    if ((await settle(action)) === 'cancel') {
      leaving = false;
      return false;
    }
    if (discard && id) await options.discardWorking(id);
    return true;
  }

  return {
    mayLeave,
    settle,
    /** The autosave is off: the unsaved changes are being deleted. */
    leaving: () => leaving,
    /** A workspace is open (again): the autosave may run. */
    resume: () => {
      leaving = false;
    },
    /**
     * The app is asked to close or quit: whether it may now. The unsaved workspace is persisted to the slot with its running state, with no
     * question; a saved workspace with changes or a live card asks Save, Don't Save or Cancel (Don't Save deletes the working folder). A write
     * that takes more than `WRITES_WAIT_MS` is asked about.
     */
    quit: async (): Promise<boolean> => {
      if (!options.document.root()) return true;
      if (options.isSlot()) {
        const settled = await settle('quit');
        if (settled === 'cancel') return false;
        // a slot that cannot be written is kept by the host's own fallback at quit
        if (settled === 'idle')
          await options.checkpointSlot(true).catch(options.logFailure('Saving the unsaved workspace failed'));
        return true;
      }
      return mayLeave('quit');
    },
  };
}
