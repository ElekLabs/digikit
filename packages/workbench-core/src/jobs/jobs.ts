// The running jobs of the app: one signal with the state of jobs-core.ts. One `JobsApp` per app (built by createTransferApp).
import { createSignal } from 'solid-js';
import type { LogLevel } from '../log-level.ts';
import {
  addJob,
  emptyJobs,
  groupBusy,
  removeJob,
  startingPhase,
  syncController,
  updateJob,
  type CloseWarning,
  type ControllerJob,
  type Job,
  type JobGroup,
} from './jobs-core.ts';
import { errorText } from '@digi/error-text';

export class JobBusyError extends Error {}
/** How a job of `runJob` ended; `done` is false for one that failed or was cancelled. */
export interface JobEnd {
  group: JobGroup;
  writesFlash: boolean;
  done: boolean;
}
/** One line a job writes to the app's Log: its start (`<label>…`), a note as it runs, its end (`<label>: done in 0.1 s`, `: failed: <reason>`, `: cancelled`). */
export interface JobLogLine {
  group: JobGroup;
  level: LogLevel;
  text: string;
  detail?: string;
  /** The id of the job that wrote the line: the lines of one run share it. */
  job?: number;
  /** What the line says beyond its text, for a reader that acts on it (a banner's recovery); the log keeps it as is. */
  data?: unknown;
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
  note(text: string, extra?: { level?: LogLevel; detail?: string; data?: unknown }): void;
  disableCancel?(): void;
  /** What closing the app comes to from now on; undefined: nothing to ask. */
  warnOnClose?(warning: CloseWarning | undefined): void;
  /** The result no longer belongs to anything (the run's session was left): the job writes no end line, neither done nor failed. */
  discard(): void;
}

/** `log`: where the jobs write their start, notes and end (the app's Log); none in a test that does not look. Every job's lifecycle lines are written here and nowhere else. */
export function createJobs(log: JobLogger = () => {}, ended: (end: JobEnd) => void = () => {}) {
  const [jobs, setJobs] = createSignal(emptyJobs());
  const busy = (group: JobGroup): boolean => groupBusy(jobs(), group);
  /** The job shown in the status bar: one that writes a flash, else an emulator job, else the oldest. */
  const currentJob = (): Job | undefined => {
    const list = jobs().list;
    return list.find((j) => j.writesFlash) ?? list.find((j) => j.group === 'emulator') ?? list[0];
  };
  /** Run `work` as a job of `group`; throws JobBusyError when the group has a job. The job ends when `work` settles. */
  async function runJob<T>(
    label: string,
    opts: {
      group: JobGroup;
      cancel?: () => void;
      owner?: string;
      writesFlash?: boolean;
      /** How a failure reads in the Log: the reason after `<label>: failed: ` and the detail under it (default: the error's message, its lines as detail). */
      failure?: (e: unknown) => { reason: string; detail?: string; data?: unknown };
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
        ...(opts.writesFlash && { writesFlash: true }),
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
    const line = (level: LogLevel, text: string, extra?: { detail?: string; data?: unknown }) =>
      log({
        group,
        level,
        text,
        job: id,
        ...(extra?.detail && { detail: extra.detail }),
        ...(extra?.data !== undefined && { data: extra.data }),
      });
    line('info', `${label}…`);
    let done = false;
    // a phase that repeats the label is not a second start line
    let last: string | undefined = `${label}…`;
    try {
      const result = await work({
        id,
        progress: (fraction, detail) => {
          setJobs((s) => updateJob(s, id, { progress: fraction, detail }));
          if (detail && detail !== last) line('info', detail);
          last = detail;
        },
        note: (text, extra) => line(extra?.level ?? 'info', text, extra),
        disableCancel: () => setJobs((s) => updateJob(s, id, { cancel: undefined })),
        warnOnClose: (closeWarning) => setJobs((s) => updateJob(s, id, { closeWarning })),
        discard: () => void (discarded = true),
      });
      done = !cancelled;
      if (!discarded)
        line(
          'info',
          cancelled ? `${label}: cancelled` : `${label}: done in ${((Date.now() - began) / 1000).toFixed(1)} s`,
        );
      return result;
    } catch (e) {
      if (!discarded) {
        if (cancelled || opts.stopped?.(e)) line('info', `${label}: cancelled`);
        else {
          const message = errorText(e);
          const [first = ''] = message.split('\n');
          const { reason, detail, data } = opts.failure?.(e) ?? {
            reason: first,
            ...(message !== first && { detail: message }),
          };
          line('error', `${label}: failed: ${reason}`, { detail, data });
        }
      }
      markReported(e);
      throw e;
    } finally {
      // before the job leaves the list: nobody sees it gone with its end not yet taken in
      ended({ group, writesFlash: !!opts.writesFlash, done });
      setJobs((s) => removeJob(s, id));
    }
  }
  /** A line from the running job of `group` (its id on it), for the code that sees an event of the job but not its handle. */
  const noteTo = (
    group: JobGroup,
    text: string,
    extra?: { level?: LogLevel; detail?: string; data?: unknown },
  ): void => {
    const running = jobs().list.find((j) => j.group === group);
    log({
      group,
      level: extra?.level ?? 'info',
      text,
      ...(running && { job: running.id }),
      ...(extra?.detail && { detail: extra.detail }),
      ...(extra?.data !== undefined && { data: extra.data }),
    });
  };
  // the emulator is starting (a firmware boot job runs): its phase line, '' without one, undefined otherwise. Status bar, Log and Memory read this.
  const [starting, setStarting] = createSignal<string | undefined>();
  const syncControllerJob = (job: ControllerJob | null | undefined, cancel: () => void): void => {
    setStarting(startingPhase(job));
    setJobs((s) => syncController(s, job, Date.now(), cancel));
  };
  return { jobs, setJobs, busy, currentJob, runJob, noteTo, syncControllerJob, starting };
}
export type JobsApp = ReturnType<typeof createJobs>;
