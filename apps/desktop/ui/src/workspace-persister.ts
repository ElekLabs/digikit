// The one writer of the open workspace: every write of its document (Save, the autosave, the unsaved slot, the quit) is a persist, and the
// Persister runs them. One persist runs at a time. Requests made while it runs collapse into ONE follow-up that writes the latest document
// (what the requests ask for is merged). Each write runs in a job: the job the caller names, or a job of its own. A failure is the job's: it is in
// the Log, the document stays changed (nothing was marked saved), and no request is kept behind it.
import type { WorkspaceCapture, WorkspacePersistTarget } from '@digi/workbench-core/host/workspace.ts';
import type { JobHandle } from '@digi/workbench-core/jobs/jobs.ts';

export interface PersistRequest {
  /** The workspace folder (or the slot), or the working folder. */
  target: WorkspacePersistTarget;
  /** What the mounted card gives the write. */
  capture: WorkspaceCapture;
  /** The write says nothing in the status bar. */
  quiet: boolean;
  /** The autosave: it never runs beside another job. Any other write is asked by a user action or a step of one, and may run inside it. */
  background: boolean;
}

const CAPTURES: WorkspaceCapture[] = ['none', 'overlay', 'snapshot'];

/** Two requests as one write: a write to the folder covers one to the working folder, and the larger capture covers the smaller. */
export function mergeRequests(a: PersistRequest, b: PersistRequest): PersistRequest {
  return {
    target: a.target === 'folder' || b.target === 'folder' ? 'folder' : 'working',
    capture: CAPTURES[Math.max(CAPTURES.indexOf(a.capture), CAPTURES.indexOf(b.capture))]!,
    quiet: a.quiet && b.quiet,
    background: a.background && b.background,
  };
}

/** What a write is called in the status bar and the Log: by what it writes (the document alone, with the card, or with the running state). */
const LABELS: Record<WorkspaceCapture, string> = {
  none: 'Saving workspace',
  overlay: 'Saving workspace and card',
  snapshot: 'Saving checkpoint',
};

/** The job's name in the status bar and the Log. */
export const persistLabel = (request: PersistRequest): string => LABELS[request.capture];

/** What running one write as a job came to: it did not start (the app is busy), it failed (the job logged it), or it ran. */
export type JobOutcome = 'busy' | 'failed' | 'done';

export function createPersister(options: {
  /** Write the latest document as `request` says. A rejection is a failed write. */
  write(request: PersistRequest, job: JobHandle): Promise<void>;
  /** Run `work` as a job named `label` (for `request`), or inside `job` when the caller has one; the job logs a failure. */
  job(
    request: PersistRequest,
    label: string,
    work: (job: JobHandle) => Promise<void>,
    job: JobHandle | undefined,
  ): Promise<JobOutcome>;
}) {
  let running: Promise<boolean> | undefined;
  let waiting: PersistRequest | undefined;

  async function drain(first: PersistRequest, job: JobHandle | undefined): Promise<boolean> {
    let next: PersistRequest | undefined = first;
    let ok = true;
    try {
      while (next) {
        const request: PersistRequest = next;
        waiting = undefined;
        const outcome = await options.job(request, persistLabel(request), (held) => options.write(request, held), job);
        if (outcome !== 'done') {
          ok = false;
          break;
        }
        next = waiting;
      }
    } finally {
      // set before the answer settles, so a request made at that moment starts a persist of its own; a failure leaves no hidden request
      running = undefined;
      waiting = undefined;
    }
    return ok;
  }

  return {
    /**
     * Persist the latest document, inside `job` when the caller runs in one (the step of a run, the boot) and otherwise as a job of its own. A persist
     * that runs already takes this request as its one follow-up. The answer settles when the write that holds the request is done: true when every
     * write it waited for was made.
     */
    persist(request: PersistRequest, job?: JobHandle): Promise<boolean> {
      if (running) {
        waiting = waiting ? mergeRequests(waiting, request) : request;
        return running;
      }
      // `drain` first yields at its first `await`, after `running` is set
      const started = drain(request, job);
      running = started;
      return started;
    },
    /** Whether a persist runs or waits. */
    busy: () => running !== undefined,
  };
}

export type Persister = ReturnType<typeof createPersister>;
