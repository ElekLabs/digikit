// The one writer of the open workspace: every write of its document (Save, the autosave, the unsaved slot, the quit) is a persist, and the
// Persister runs them. One persist runs at a time. Requests made while it runs collapse into ONE follow-up that writes the latest document
// (what the requests ask for is merged). Each write runs as a job. A failure is the job's: it is in the Log, the document stays changed
// (nothing was marked saved), and no request is kept behind it.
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

/** The job's name in the status bar and the Log. */
export function persistLabel(request: PersistRequest): string {
  if (request.target === 'working') return 'Autosaving workspace';
  return request.capture === 'none' ? 'Saving workspace' : 'Saving checkpoint';
}

/** What running one write as a job came to: it did not start (the app is busy), it failed (the job logged it), or it ran. */
export type JobOutcome = 'busy' | 'failed' | 'done';

export function createPersister(options: {
  /** Write the latest document as `request` says. A rejection is a failed write. */
  write(request: PersistRequest, job: JobHandle): Promise<void>;
  /** Run `work` as a job named `label` (for `request`); the job logs a failure. */
  job(request: PersistRequest, label: string, work: (job: JobHandle) => Promise<void>): Promise<JobOutcome>;
}) {
  let running: Promise<boolean> | undefined;
  let waiting: PersistRequest | undefined;
  /** An exclusive run holds `running`: a persist asked meanwhile answers when its own write is done, so it is kept here. */
  let exclusiveRuns = false;
  let held: ((ok: boolean) => void)[] = [];
  /** The exclusive runs in line: one at a time. */
  let exclusiveTail: Promise<unknown> = Promise.resolve();

  async function drain(first: PersistRequest): Promise<boolean> {
    let next: PersistRequest | undefined = first;
    let ok = true;
    try {
      while (next) {
        const request: PersistRequest = next;
        waiting = undefined;
        const outcome = await options.job(request, persistLabel(request), (job) => options.write(request, job));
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

  async function runExclusive<T>(work: () => Promise<T>): Promise<T> {
    while (running) await running;
    let release!: (ok: boolean) => void;
    running = new Promise<boolean>((resolve) => (release = resolve));
    exclusiveRuns = true;
    waiting = undefined;
    try {
      return await work();
    } finally {
      const follow = waiting;
      const askers = held;
      exclusiveRuns = false;
      running = undefined;
      waiting = undefined;
      held = [];
      release(true);
      if (follow) {
        const done = self.persist(follow);
        for (const resolve of askers) void done.then(resolve);
      }
    }
  }

  const self = {
    /**
     * Persist the latest document. A persist that runs already takes this request as its one follow-up. The answer settles when the write
     * that holds the request is done: true when every write it waited for was made.
     */
    persist(request: PersistRequest): Promise<boolean> {
      if (running) {
        waiting = waiting ? mergeRequests(waiting, request) : request;
        // under an exclusive run `running` ends before the follow-up has written: that answer is the follow-up's
        return exclusiveRuns ? new Promise<boolean>((resolve) => held.push(resolve)) : running;
      }
      // `drain` first yields at its first `await`, after `running` is set
      const started = drain(request);
      running = started;
      return started;
    },
    /**
     * Run `work` alone: after the persist that runs, and with the requests made meanwhile held back as one follow-up (Save As makes the copy
     * from the latest document, and no write of the old workspace lands after it).
     */
    exclusive<T>(work: () => Promise<T>): Promise<T> {
      const turn = exclusiveTail.then(() => runExclusive(work));
      exclusiveTail = turn.catch(() => {});
      return turn;
    },
    /** Whether a persist runs or waits. */
    busy: () => running !== undefined,
    /** Settles when nothing runs or waits (a Close waits for it). */
    async idle(): Promise<void> {
      while (running) await running;
    },
    /** `idle`, for at most `ms`: whether nothing runs or waits by then. The write itself is never stopped. */
    async idleWithin(ms: number): Promise<boolean> {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const late = new Promise<false>((resolve) => (timer = setTimeout(() => resolve(false), ms)));
      try {
        return await Promise.race([self.idle().then(() => true as const), late]);
      } finally {
        clearTimeout(timer);
      }
    },
  };
  return self;
}

export type Persister = ReturnType<typeof createPersister>;
