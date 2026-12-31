// The owner of the one piece of work that a recording does on a target: a take, a module install, a target test or a
// restore of the user's project. It is a job on the target, so nothing else goes there meanwhile, and it has its own
// state: idle, preparing, recording, running, restoring, waiting (for the user), reloading and asking (the same two for
// the restore that the user starts), cancelling, done or failed. What a state allows is in the two sets below: the
// restore that follows a test has no cancel.
import { createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { JobsApp } from '@digi/workbench-core/jobs/jobs.ts';

export type Phase = 'preparing' | 'recording' | 'running' | 'restoring' | 'waiting' | 'reloading' | 'asking';

/** Work that goes on. `notice`: what the user is asked to do while it waits. */
export interface Going {
  name: Phase | 'cancelling';
  module: string;
  notice?: string;
}

export type ActivityState = { name: 'idle' } | Going | { name: 'done' | 'failed'; module: string };

export const STATE_TEXT: Record<Exclude<ActivityState['name'], 'idle'>, string> = {
  preparing: 'Preparing…',
  recording: 'Recording…',
  running: 'Running test…',
  restoring: 'Restoring project…',
  waiting: 'Load your project on the device',
  reloading: 'Restoring project…',
  asking: 'Load your project on the device',
  cancelling: 'Cancelling…',
  done: 'Finished',
  failed: 'Failed',
};

/** What the work is given. */
export interface Work {
  /** The user cancelled. */
  signal: AbortSignal;
  /** The user stopped a wait: for a restore of the project. */
  stopped: AbortSignal;
  say(phase: Exclude<Phase, 'waiting' | 'asking'>): void;
  /** Waits for the user with this request; undefined: the wait is over. */
  ask(notice: string | undefined): void;
}

export interface WorkOptions {
  module: string;
  /** The job's name in the status bar and the Log. */
  label: string;
  phase: Exclude<Phase, 'waiting' | 'asking'>;
  /** What closing the app comes to while this work goes on. */
  closeWarning?: string;
  /** Keeps others' MIDI off the target until the returned call. */
  quiet(): (failed?: boolean) => void;
}

/** Whether work goes on in this state. */
export const goingOn = (state: ActivityState): state is Going =>
  state.name !== 'idle' && state.name !== 'done' && state.name !== 'failed';

/** The states that a cancel ends. */
const CANCELS: ReadonlySet<ActivityState['name']> = new Set([
  'preparing',
  'recording',
  'running',
  'reloading',
  'asking',
]);
/** The states that wait for the user to load a project. */
const WAITS: ReadonlySet<ActivityState['name']> = new Set(['waiting', 'asking']);

export const canCancel = (state: ActivityState) => CANCELS.has(state.name);
export const waitsForUser = (state: ActivityState) => WAITS.has(state.name);

export function createActivity(jobs: Pick<JobsApp, 'runJob'>, ended: () => void = () => {}) {
  const [state, setState] = createSignal<ActivityState>({ name: 'idle' });
  let held: { cancel: AbortController; stop: AbortController } | undefined;

  function cancel() {
    const now = state();
    if (!held || !goingOn(now) || !canCancel(now)) return;
    setState({ name: 'cancelling', module: now.module });
    held.cancel.abort(new Error('Cancelled.'));
  }

  function stopWaiting() {
    if (waitsForUser(state())) held?.stop.abort();
  }

  /**
   * Runs `work` as the one job on the target. It rejects with the work's error, and without a change of state when the
   * target has a job already.
   */
  async function run({ module, label, phase, closeWarning, quiet }: WorkOptions, work: (work: Work) => Promise<void>) {
    if (held) return;
    await jobs.runJob(label, { group: 'target', cancel }, async (job) => {
      const own = (held = { cancel: new AbortController(), stop: new AbortController() });
      /** The restore that the user started: all of it can be cancelled. */
      const reload = phase === 'reloading';
      setState({ name: phase, module });
      if (closeWarning) job.warnOnClose?.({ message: closeWarning, stay: 'Keep open', stop: true });
      const release = quiet();
      let failed = true;
      const enter = (next: ActivityState) => {
        if (held !== own) return;
        // the status bar's cancel goes where the state has none
        if (next.name === 'restoring' || next.name === 'waiting') job.disableCancel?.();
        setState(next);
      };
      try {
        await work({
          signal: own.cancel.signal,
          stopped: own.stop.signal,
          say(next) {
            // a cancelled run still restores: that is what it does now
            if (state().name !== 'cancelling' || next === 'restoring') enter({ name: next, module });
          },
          ask(notice) {
            if (reload && state().name === 'cancelling') return;
            const name = notice ? (reload ? 'asking' : 'waiting') : reload ? 'reloading' : 'restoring';
            enter({ name, module, ...(notice ? { notice } : {}) });
          },
        });
        failed = false;
      } catch (cause) {
        // the job's own line reads "cancelled": what went wrong besides is not lost
        if (own.cancel.signal.aborted) job.note(errorText(cause), { level: 'error' });
        throw cause;
      } finally {
        held = undefined;
        release(failed);
        setState(
          failed ? { name: 'failed', module } : own.cancel.signal.aborted ? { name: 'idle' } : { name: 'done', module },
        );
        ended();
      }
    });
  }

  return {
    state,
    busy: () => goingOn(state()),
    run,
    cancel,
    stopWaiting,
    /** The user saw the end of the work. */
    dismiss() {
      const { name } = state();
      if (name === 'done' || name === 'failed') setState({ name: 'idle' });
    },
  };
}

export type Activity = ReturnType<typeof createActivity>;
