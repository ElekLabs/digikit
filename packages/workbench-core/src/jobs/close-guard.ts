// "May the app close now?": the one owner. A running job says by itself whether leaving needs a question (`Job.closeWarning`: the text, the label
// of staying, whether it is to be stopped first); this asks the jobs and joins their answer with the unsaved changes into one question. No dialog
// and no window here: the desktop's quit (session/planner/leave.ts) and the site's `beforeunload` (ask-while-warned.ts) are its adapters.
import { createEffect, createRoot, untrack } from 'solid-js';
import type { CloseWarning, JobsState } from './jobs-core.ts';
import type { JobsApp } from './jobs.ts';

/** How long a job that is to be stopped gets to end before the app goes anyway. */
export const STOP_LIMIT_MS = 3000;

/** The question of the unsaved changes, when the app has one to ask. */
export interface UnsavedQuestion {
  message: string;
  save: string;
  discard: string;
}

/** The one question before the app closes. `stay`: the label of the answer that keeps it open, the default one (none: Cancel). */
export type CloseQuestion =
  | { kind: 'confirm'; message: string; quit: string; stay: string }
  | ({ kind: 'save'; stay?: string } & UnsavedQuestion);

/** What the running jobs say about closing: the first one's warning, undefined when none has one. */
export const pendingWarning = (jobs: JobsState): CloseWarning | undefined =>
  jobs.list.find((job) => job.closeWarning)?.closeWarning;

/** The question to ask before the app closes; undefined: close without one. */
export function closeQuestion(
  warning: CloseWarning | undefined,
  unsaved: UnsavedQuestion | undefined,
): CloseQuestion | undefined {
  if (!warning) return unsaved && { kind: 'save', ...unsaved };
  if (!unsaved) return { kind: 'confirm', message: warning.message, quit: 'Quit', stay: warning.stay };
  return {
    kind: 'save',
    message: `${warning.message} ${unsaved.message}`,
    save: 'Save and Quit',
    discard: 'Quit Without Saving',
    stay: warning.stay,
  };
}

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

export function createCloseGuard(jobs: Pick<JobsApp, 'jobs'>, limit: (ms: number) => Promise<void> = sleep) {
  const warning = (): CloseWarning | undefined => pendingWarning(jobs.jobs());

  /**
   * Stop the jobs that are to be stopped before the app goes: settles when they have ended, or after `STOP_LIMIT_MS`. False, and nothing is
   * stopped, when the jobs warn of something else than `asked` by now: what the user agreed to no longer holds.
   */
  async function stopWork(asked: string): Promise<boolean> {
    const now = untrack(warning);
    if (now && now.message !== asked) return false;
    const stopping = untrack(() => jobs.jobs().list.filter((job) => job.closeWarning?.stop && job.cancel));
    if (!stopping.length) return true;
    const ids = new Set(stopping.map((job) => job.id));
    let dispose = () => {};
    const ended = new Promise<void>((resolve) =>
      createRoot((end) => {
        dispose = end;
        createEffect(() => {
          if (!jobs.jobs().list.some((job) => ids.has(job.id))) resolve();
        });
      }),
    );
    for (const job of stopping) job.cancel?.();
    try {
      await Promise.race([ended, limit(STOP_LIMIT_MS)]);
    } finally {
      dispose();
    }
    return true;
  }

  return { warning, stopWork };
}
export type CloseGuard = ReturnType<typeof createCloseGuard>;
