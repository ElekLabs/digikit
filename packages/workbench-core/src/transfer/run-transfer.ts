import { isCancelled, isNoRuntime, isTimeout } from '../modules/backend.ts';
import { jobReported } from '../jobs/jobs.ts';
import { noteActivity } from './activity.ts';
import type { TransferApp } from './app.ts';
import { readTransfer } from './read-transfer.ts';
import { targetLabel } from './target.ts';
import { failureLine } from './wait-core.ts';
import { runSummary } from './run-summary.ts';
import { NothingInstalledError } from './transfer-core.ts';

/** A stopped job reports what it completed to the Log. */
export interface CancelledRun {
  cancelled: string;
}

const haltOn = (app: TransferApp, e: unknown): void => {
  app.state.setHalted(isTimeout(e) || isNoRuntime(e));
  app.state.setNoRuntime(isNoRuntime(e));
};

/** The binding of the run to its session, and whether it still holds (the target may change while a run goes on). */
const bindRun = (app: TransferApp) => {
  const binding = app.target.bindSession();
  const current = () => {
    try {
      binding.check();
      return true;
    } catch {
      return false;
    }
  };
  return { binding, current, samples: app.state.activeMode() === 'samples' };
};
type RunBinding = ReturnType<typeof bindRun>;

/** What follows a run: the device is read (unless the run says it is not to be asked again), then the next waiting job, or a read asked for in
 * the meantime, starts. */
const endRun = async (app: TransferApp, { binding, current, samples }: RunBinding, readBack: () => boolean) => {
  const { state } = app;
  const label = () => targetLabel(app.target.target());
  if (readBack()) {
    try {
      await readTransfer(app);
    } catch (e) {
      if (!samples || current()) {
        haltOn(app, e);
        if (!state.error()) state.setError(failureLine(e, label()));
      }
    }
  }
  // The target may have changed while Transfer was unmounted and unable to request a read.
  const again = state.endRead();
  const next = state.takeWaiting('target');
  if (next) next.start();
  else if (again || (samples && binding.target !== app.target.target() && state.activeMode() === 'samples'))
    void runTransfer(app, 'Reading', async () => {});
  app.env.extras?.onJobEnd?.();
};

/** A run failed: reading halts after "no reply" or "no runtime". The page says why itself only for a read; a write's failure is its job's error
 * line in the Log, which the banner shows (`say`). True when the device is not asked again at once (that would wait the whole time a second time). */
const failRun = (app: TransferApp, { current, samples }: RunBinding, e: unknown, say: boolean): boolean => {
  if (samples && !current()) return false;
  haltOn(app, e);
  if (say) app.state.setError(failureLine(e, targetLabel(app.target.target())));
  return isCancelled(e) || isTimeout(e) || isNoRuntime(e);
};

/** The page's read of the device: no job, no Log line (the page reads by itself). Its work `f` is what runs before the read. */
const runRead = async (app: TransferApp, f: () => Promise<unknown>) => {
  const { state } = app;
  if (!state.beginRead()) return;
  const run = bindRun(app);
  noteActivity();
  state.clearBanner();
  let skipRead = false;
  try {
    await f();
    if (!run.samples || run.current()) {
      state.setHalted(false);
      state.setNoRuntime(false);
    }
  } catch (e) {
    skipRead = failRun(app, run, e, true);
  }
  await endRun(app, run, () => !skipRead && (!run.samples || run.current()));
};

/**
 * The one busy action. It is not made by the page: a job goes on when the page is left, and the old and the new page share it. A write is a
 * `target` job of the shared store, run by the one job lifecycle (`runJob`: its start, done, failed and cancelled lines are the Log's) and
 * followed by a read of the device. An action asked for during a job waits, in sight, and starts after it; a read ('Reading') asked for then
 * is remembered and runs once at its end.
 */
export const runTransfer = async (app: TransferApp, what: string, f: () => Promise<void | CancelledRun>) => {
  if (what === 'Reading') return runRead(app, f);
  const { state } = app;
  const behind = state.busy();
  if (behind) {
    app.backend.stopRead();
    state.queueJob({ group: 'target', what, behind, start: () => void runTransfer(app, what, f) });
    return;
  }
  const run = bindRun(app);
  const { current, samples } = run;
  const label = targetLabel(app.target.target());
  const modules = () => state.activeMode() === 'modules';
  const lines = () => (modules() ? state.log() : (app.env.extras?.samples?.lines?.() ?? []));
  noteActivity();
  state.clearBanner();
  state.beginStopWindow();
  // after a cancel or a "no reply" the device is not asked again at once (that would wait the whole time a second time)
  let skipRead = false;
  const readBack = () => !skipRead && (!samples || current());
  try {
    await app.jobs.runJob(
      what,
      {
        group: 'target',
        cancel: cancellable(what) ? () => cancelJob(app) : undefined,
        stopped: isCancelled,
        // a failed run keeps the run's own lines and the page's wording
        failure: (e) => ({
          reason: failureLine(e, label),
          // the warnings of a refused install already carry the run's lines: the error refers to them and does not repeat them
          ...(e instanceof NothingInstalledError
            ? { data: { kind: 'install-failed', modules: e.modules } }
            : lines().length && { detail: lines().join('\n') }),
        }),
      },
      async (job) => {
        state.holdJob(job.id);
        state.banner.begin(job.id);
        try {
          // a job that the user stopped is not a failure: no error line, the log says so, and both sides are read again
          const result = await f();
          if (samples && !current()) return job.discard();
          state.setHalted(false);
          state.setNoRuntime(false);
          const summary = runSummary({
            what,
            target: label,
            lines: lines(),
            message: modules() ? state.progress()?.message : undefined,
            ...(result && { cancelled: result.cancelled }),
          });
          job.note(summary.text, { level: summary.level, detail: summary.detail });
        } catch (e) {
          // a run of a session that was left says nothing; a stopped run keeps its per-file lines
          if (samples && !current()) job.discard();
          else if (isCancelled(e)) {
            const stopped = runSummary({ what, target: label, lines: lines(), cancelled: '' });
            job.note(stopped.text, { level: stopped.level, detail: stopped.detail });
          }
          skipRead = failRun(app, run, e, false);
          throw e;
        } finally {
          // taken inside the job, so the page never sees a moment with no busy action between the job and its read
          if (readBack()) state.beginReadback();
        }
      },
    );
  } catch (e) {
    // a run that failed is in the Log (its job's line) and on the page; anything else (a busy group) is a bug and is thrown on
    if (!jobReported(e)) throw e;
  }
  await endRun(app, run, readBack);
};

/** The jobs whose Cancel is safe: a file is atomic on the card (the store changes at END only, and a cut-off upload is ABORTed), so a cancel
 * leaves the files that were verified and none half done. Delete and Restart are short and have nothing to stop in the middle. */
export const cancellable = (what: string): boolean => what === 'Uploading' || what === 'Installing';

/** Stop the running job: a compile ends at once, no later file starts, and every request that waits on the session ends as cancelled. */
export const cancelJob = (app: TransferApp): void => {
  app.state.askStop();
  app.target.cancelPending();
};
