// The running jobs of the workbench: one per group at a time. Pure state; jobs.ts holds the signal.
// `target`: work bound to the selected target and its connection (the device side of Transfer, firmware, the emulator view). `library`: local work
// that never depends on the target (the library side of Transfer: import, compile, remove). docs/DEVELOPMENT.md "Target-bound and local operations".
export type JobGroup = 'emulator' | 'target' | 'library';
/** The controller's `status.job` (docs/CONTROL.md). */
export interface ControllerJob {
  kind: string;
  wall_seconds: number;
  phase?: string | null;
  progress?: number | null;
  icount?: number;
  /** A boot that waits for another process's boot: how far that boot has advanced. */
  holder_advance?: number;
  /** A boot: the card it loads (a path), or none. */
  card?: string | null;
}
/** What closing the app while a job runs comes to, as the job says it for its present phase (close-guard.ts asks). */
export interface CloseWarning {
  /** The question: what runs and what closing does to it. */
  message: string;
  /** The label of the answer that keeps the app open. */
  stay: string;
  /** The job is to be cancelled, and waited for, before the app goes. */
  stop?: true;
}
export interface Job {
  id: number;
  group: JobGroup;
  label: string;
  /** Date.now() at start. */
  started: number;
  /** 0..1, an estimate; undefined: unknown. */
  progress?: number;
  /** A short line under the label (a phase, "3/12"). */
  detail?: string;
  cancel?: () => void;
  /** Started by the controller, not by this page (a device RESTART's cold boot). */
  external?: boolean;
  /** The job writes a device's flash: it ranks above every other job where one is shown, and its page is the Firmware page. */
  writesFlash?: boolean;
  /** Set while leaving the app needs a question. */
  closeWarning?: CloseWarning;
  /** The owner that opened the job, when it is one that must tell its own jobs from the others' (the workspace session's). */
  owner?: string;
}
export interface JobsState {
  next: number;
  list: Job[];
}
export const emptyJobs = (): JobsState => ({ next: 1, list: [] });
/**
 * Whether a job of `group` has the selected target to itself: nothing else may go to the target while it runs. A job of the emulator has it when
 * the emulator is the target. The one rule for what waits (the target's MIDI) and for what the target owes afterwards.
 */
export const holdsTarget = (group: JobGroup, emulatorSelected: boolean): boolean =>
  group === 'target' || (group === 'emulator' && emulatorSelected);

export const groupBusy = (s: JobsState, group: JobGroup): boolean => s.list.some((j) => j.group === group);

/** Add a job; undefined when its group already has one. */
export function addJob(
  s: JobsState,
  job: Omit<Job, 'id' | 'started'>,
  now: number,
): { state: JobsState; id: number } | undefined {
  if (groupBusy(s, job.group)) return undefined;
  const id = s.next;
  return { state: { next: id + 1, list: [...s.list, { ...job, id, started: now }] }, id };
}

export function updateJob(
  s: JobsState,
  id: number,
  patch: Pick<Partial<Job>, 'progress' | 'detail' | 'label' | 'cancel' | 'closeWarning'>,
): JobsState {
  // An update that changes nothing returns the same state, so no reader is notified.
  const job = s.list.find((j) => j.id === id);
  if (!job) return s;
  const keys = Object.keys(patch) as (keyof typeof patch)[];
  if (keys.every((k) => job[k] === patch[k])) return s;
  return { ...s, list: s.list.map((j) => (j.id === id ? { ...j, ...patch } : j)) };
}

export function removeJob(s: JobsState, id: number): JobsState {
  return { ...s, list: s.list.filter((j) => j.id !== id) };
}

/** The controller job is a firmware boot: the emulated CPU runs but the status has no CPU figures and the guest answers nothing yet. */
export const isFirmwareBoot = (job: ControllerJob | null | undefined): boolean =>
  job?.kind === 'boot' || job?.kind === 'firmware.load';

/** The phase line of a running firmware boot ('' when it has none); undefined when no boot runs. The one reading of "the emulator is starting". */
export const startingPhase = (job: ControllerJob | null | undefined): string | undefined =>
  job && isFirmwareBoot(job) ? (job.phase ?? '') : undefined;

/** The label of a controller job the page did not start. */
export function controllerLabel(job: ControllerJob): string {
  if (isFirmwareBoot(job)) return 'Booting firmware';
  switch (job.kind) {
    case 'card':
      return 'Loading the card';
    case 'step':
    case 'run_until':
      return 'Running the emulator';
    default:
      return job.kind;
  }
}

/** Mirror the controller's job (status poll, once a second): an emulator-group job of the page gets the controller's progress and phase;
 * with none, the controller job shows as an external job (cancel: `cancel`); with no controller job, the external job goes. */
export function syncController(
  s: JobsState,
  job: ControllerJob | null | undefined,
  now: number,
  cancel: () => void,
): JobsState {
  const own = s.list.find((j) => j.group === 'emulator' && !j.external);
  const ext = s.list.find((j) => j.external);
  if (!job) return ext ? removeJob(s, ext.id) : s;
  const progress = job.progress ?? undefined,
    detail = job.phase ?? undefined;
  if (own) {
    const next = updateJob(s, own.id, { progress, detail });
    return ext ? removeJob(next, ext.id) : next;
  }
  if (ext) return updateJob(s, ext.id, { label: controllerLabel(job), progress, detail });
  const id = s.next;
  const added: Job = {
    id,
    group: 'emulator',
    label: controllerLabel(job),
    started: now,
    progress,
    detail,
    cancel,
    external: true,
  };
  return { next: id + 1, list: [...s.list, added] };
}
