// The running jobs of the app: one signal with the state of jobs-core.ts. One `JobsApp` per app (built by createTransferApp).
import { createSignal } from 'solid-js';
import type { LogLevel } from '../log-level';
import {
  addJob,
  emptyJobs,
  groupBusy,
  removeJob,
  startingPhase,
  syncController,
  updateJob,
  type ControllerJob,
  type Job,
  type JobGroup,
} from './jobs-core';

export class JobBusyError extends Error {}
/** One line a job writes to the app's Log: its start (`<label>…`), a note as it runs, its end (`<label>: done in 0.1 s`, `: failed: <reason>`, `: cancelled`). */
export interface JobLogLine {
  group: JobGroup;
  level: LogLevel;
  text: string;
  detail?: string;
}
export type JobLogger = (line: JobLogLine) => void;
const reported = new WeakSet<object>();
/** The error was written to the Log (its job's failed line, the session executor's line, a notice's): whoever catches it does not log it again. */
export const jobReported = (error: unknown): boolean =>
  typeof error === 'object' && error !== null && reported.has(error);
/** The error is in the Log now: the one place that wrote its line says so. */
export const markReported = (error: unknown): void => {
  if (typeof error === 'object' && error !== null) reported.add(error);
};
export interface JobHandle {
  /** The job's id in `jobs()`: its owner can tell it from the others. */
  id: number;
  progress(fraction?: number, detail?: string): void;
  /** A line in the Log while the job runs (the progress detail is written too, when it changes); `level` and `detail` as in a JobLogLine. */
  note(text: string, extra?: { level?: LogLevel; detail?: string }): void;
  disableCancel?(): void;
  /** The result no longer belongs to anything (the run's session was left): the job writes no end line, neither done nor failed. */
  discard(): void;
}

/** `log`: where the jobs write their start, notes and end (the app's Log); none in a test that does not look. Every job's lifecycle lines are written here and nowhere else. */
export function createJobs(log: JobLogger = () => {}) {
  const [jobs, setJobs] = createSignal(emptyJobs());
  const busy = (group: JobGroup): boolean => groupBusy(jobs(), group);
  /** The job shown in the status bar: the first one (an emulator job before a target job). */
  const currentJob = (): Job | undefined => {
    const list = jobs().list;
    return list.find((j) => j.group === 'emulator') ?? list[0];
  };
  /** Run `work` as a job of `group`; throws JobBusyError when the group has a job. The job ends when `work` settles. */
  async function runJob<T>(
    label: string,
    opts: {
      group: JobGroup;
      cancel?: () => void;
      owner?: string;
      /** How a failure reads in the Log: the reason after `<label>: failed: ` and the detail under it (default: the error's message, its lines as detail). */
      failure?: (e: unknown) => { reason: string; detail?: string };
      /** An error that is the job's stop (the user's cancel, seen as an error) and not a failure: the end line reads `cancelled`. */
      stopped?: (e: unknown) => boolean;
    },
    work: (job: JobHandle) => Promise<T>,
  ): Promise<T> {
    let cancelled = false;
    let discarded = false;
    const began = Date.now();
    const added = addJob(
      jobs(),
      {
        group: opts.group,
        label,
        cancel: opts.cancel && (() => ((cancelled = true), opts.cancel?.())),
        ...(opts.owner && { owner: opts.owner }),
      },
      began,
    );
    if (!added) {
      const running = jobs().list.find((j) => j.group === opts.group);
      throw new JobBusyError(`${opts.group} is busy: ${running?.label ?? ''}`);
    }
    const id = added.id;
    setJobs(added.state);
    const group = opts.group;
    log({ group, level: 'info', text: `${label}…` });
    // a phase that repeats the label is not a second start line
    let last: string | undefined = `${label}…`;
    try {
      const result = await work({
        id,
        progress: (fraction, detail) => {
          setJobs((s) => updateJob(s, id, { progress: fraction, detail }));
          if (detail && detail !== last) log({ group, level: 'info', text: detail });
          last = detail;
        },
        note: (text, extra) =>
          log({ group, level: extra?.level ?? 'info', text, ...(extra?.detail && { detail: extra.detail }) }),
        disableCancel: () => setJobs((s) => updateJob(s, id, { cancel: undefined })),
        discard: () => void (discarded = true),
      });
      if (!discarded)
        log({
          group,
          level: 'info',
          text: cancelled ? `${label}: cancelled` : `${label}: done in ${((Date.now() - began) / 1000).toFixed(1)} s`,
        });
      return result;
    } catch (e) {
      if (!discarded) {
        if (cancelled || opts.stopped?.(e)) log({ group, level: 'info', text: `${label}: cancelled` });
        else {
          const message = e instanceof Error ? e.message : String(e);
          const [first = ''] = message.split('\n');
          const { reason, detail } = opts.failure?.(e) ?? {
            reason: first,
            ...(message !== first && { detail: message }),
          };
          log({ group, level: 'error', text: `${label}: failed: ${reason}`, ...(detail && { detail }) });
        }
      }
      markReported(e);
      throw e;
    } finally {
      setJobs((s) => removeJob(s, id));
    }
  }
  // the emulator is starting (a firmware boot job runs): its phase line, '' without one, undefined otherwise. Status bar, Log and Memory read this.
  const [starting, setStarting] = createSignal<string | undefined>();
  const syncControllerJob = (job: ControllerJob | null | undefined, cancel: () => void): void => {
    setStarting(startingPhase(job));
    setJobs((s) => syncController(s, job, Date.now(), cancel));
  };
  return { jobs, setJobs, busy, currentJob, runJob, syncControllerJob, starting };
}
export type JobsApp = ReturnType<typeof createJobs>;
