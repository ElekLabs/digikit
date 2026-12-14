// The session's jobs. Every job the session opens (the steps of a run, a question with its own job, a write) goes through here, so each is tagged
// with the session as its owner: `holds` (holds.ts) leaves out the jobs the session owns by that tag, not by a list of ids that could have a gap.
// A job has a scope: the workspace (the library group), the emulator, or the target (the app's target selection and what runs on it). The jobs core
// takes one job per group, so a Save beside a boot is a job of the workspace beside the job of the emulator, and a target pick beside either.
import type { JobGroup } from '@digi/workbench-core/jobs/jobs-core.ts';
import type { JobHandle, JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import type { Scope } from './plan';

/** The owner tag of the session's jobs. */
export const SESSION = 'workspace-session';

const GROUPS = { workspace: 'library', emulator: 'emulator', target: 'target' } as const satisfies Record<
  Scope,
  JobGroup
>;

export interface JobScope {
  /** `cancel`: the job offers a Cancel (the status bar's button). */
  run<T>(
    scope: Scope,
    label: string,
    work: (job: JobHandle) => Promise<T>,
    options?: { cancel?: () => void },
  ): Promise<T>;
}

export function createSessionJobs(jobs: Pick<JobsApp, 'runJob'>): JobScope {
  return {
    run: (scope, label, work, options) =>
      jobs.runJob(label, { group: GROUPS[scope], owner: SESSION, ...options }, work),
  };
}

export type SessionJobs = JobScope;
