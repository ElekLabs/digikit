// The one writer of the open workspace, as the effects use it: the Persister (single flight, one follow-up), what one write does (`write`),
// and the job a write runs in. The caller names the job (a step of a run); a plan with none (a quit, the autosave) writes as a job of
// the workspace's own. A failure is logged here and shows its notice (a failed save), as before; the step that asked then fails without a second line.
import type { WorkspaceCapture, WorkspaceHost, WorkspaceWritten } from '@digi/workbench-core/host/workspace.ts';
import { JobBusyError, markReported } from '@digi/workbench-core/jobs/jobs.ts';
import type { WorkspaceDocumentOwner } from '../workspace/workspace-document';
import { saveFailure } from '../workspace/workspace-failure';
import { createPersister, type JobOutcome, type PersistRequest } from '../workspace/workspace-persister';
import type { Workspaces } from '../workspace/workspaces';
import type { WorkingCopy } from './working-copy';
import type { SessionJobs } from './jobs';
import type { TargetCapture } from './target/target';
import type { SessionView } from './view';
import { errorText } from '@digi/error-text';

export function createWriter(options: {
  host: Pick<WorkspaceHost, 'persist'>;
  document: WorkspaceDocumentOwner;
  workspaces: Pick<Workspaces, 'note'>;
  workingCopy: Pick<WorkingCopy, 'stale'>;
  view: Pick<SessionView, 'fail'>;
  /** The session's jobs: a write that is not asked inside a job runs as one of the workspace's. */
  jobs: Pick<SessionJobs, 'run'>;
  announce(text: string): void;
  /** What a write takes from the target of the document: the card and the capture it can give. */
  capture(mode: WorkspaceCapture): TargetCapture;
}) {
  const { host, document } = options;
  let last: WorkspaceWritten | undefined;
  let failure = '';

  /** One write of the latest document, as the request says (the Persister runs it in a job). */
  async function write(request: PersistRequest) {
    const root = document.root();
    const sent = document.current();
    if (!root || !sent) return;
    const taken: TargetCapture = sent.emulator ? options.capture(request.capture) : { capture: 'none' };
    const input = { root, document: sent, capture: taken.capture, card: taken.card };
    if (request.target === 'working') {
      // the recovery copy: the saved folder does not change, and neither does the document (the copy's card is not the saved card)
      last = await host.persist({ ...input, target: 'working' });
      return;
    }
    const written = await host.persist({ ...input, target: 'folder' });
    last = written;
    document.markSaved(written, sent);
    options.workingCopy.stale();
    const saved = document.workspace();
    if (saved) options.workspaces.note(saved);
    // the job's own line is its completion; the status bar says what the user asked for
    if (!request.quiet) options.announce(taken.card ? 'Checkpoint saved.' : 'Workspace saved.');
  }

  const persister = createPersister({
    write,
    job: async (request, label, work, job): Promise<JobOutcome> => {
      try {
        if (job) await work(job);
        else await options.jobs.run('workspace', label, work);
        return 'done';
      } catch (e) {
        if (e instanceof JobBusyError && !job) return 'busy';
        failure = errorText(e);
        // a write inside the run's job fails the run, and that job writes the line (`persist` throws `Reported`); one of its own job wrote it
        if (job) markReported(e);
        if (!request.background) options.view.fail(saveFailure(e), e);
        return 'failed';
      }
    },
  });

  return {
    persister,
    /** What the last write returned. */
    last: () => last,
    /** Why the last write failed (the job around it logs it). */
    failure: () => failure,
  };
}

export type Writer = ReturnType<typeof createWriter>;
