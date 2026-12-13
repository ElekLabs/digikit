// What else holds the workspace's emulator and target: every running job, a target switch and a span recording. The one list that tells a
// command to wait (the planner's admission reads it as `facts.holds`). The emulator's own job comes first, so the reason names it.
import { createEffect, createRoot, untrack } from 'solid-js';
import type { JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import type { Job } from '@digi/workbench-core/jobs/jobs-core.ts';
import { SESSION } from './jobs';
import type { Hold } from './session-state';

/** What a hold with no job of its own is called in "Wait for LABEL to finish". */
const RUNNING = 'the running job';

export interface HoldDeps {
  /** The app's target is switching: the workspace's card and target are settling. */
  switching(): boolean;
  jobs: Pick<JobsApp, 'jobs'>;
  /** A span recording is running. */
  recording(): boolean;
}

export function holds(deps: HoldDeps): Hold[] {
  // the session's own jobs are the state of its runs, not another owner's hold
  const list = deps.jobs.jobs().list.filter((job) => job.owner !== SESSION);
  const first = (job: Job) => (job.group === 'emulator' ? 0 : 1);
  const jobs = [...list].sort((a, b) => first(a) - first(b));
  return [
    // an emulator job busies the emulator and leaves the document alone; a job on the target also busies the target; any other job holds the workspace
    ...jobs.map((job): Hold => ({
      label: job.label,
      job: job.id,
      cancellable: !!job.cancel,
      blocks: job.group === 'emulator' ? 'emulator' : job.group === 'target' ? 'target' : 'workspace',
    })),
    // neither is a job: a switch settles and a recording ends by itself, so nothing can be asked to stop; a recording leaves the emulator alone
    ...(deps.switching() ? [{ label: RUNNING, cancellable: false, blocks: 'all' } satisfies Hold] : []),
    ...(deps.recording() ? [{ label: RUNNING, cancellable: false, blocks: 'workspace' } satisfies Hold] : []),
  ];
}

/** Ask the library or emulator jobs that can stop to stop, and settle once none runs. A job that cannot be asked to stop is waited for. */
export function stopHolds(deps: { jobs: Pick<JobsApp, 'jobs' | 'busy'> }): Promise<void> {
  const running = untrack(() =>
    deps.jobs
      .jobs()
      .list.filter(
        (job) => job.owner !== SESSION && (job.group === 'library' || job.group === 'emulator') && job.cancel,
      ),
  );
  for (const job of running) job.cancel?.();
  const idle = () => !deps.jobs.busy('library') && !deps.jobs.busy('emulator');
  if (untrack(idle)) return Promise.resolve();
  return new Promise<void>((resolve) =>
    createRoot((dispose) =>
      createEffect(() => {
        if (!idle()) return;
        dispose();
        resolve();
      }),
    ),
  );
}
