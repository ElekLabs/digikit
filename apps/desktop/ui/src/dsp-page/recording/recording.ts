// The owner of "Record from target", made with the app and held above the DSP page: its dialog, the work that goes on
// and the module and target that the dialog shows. Views come and go and only show it: work goes on whatever they show.
import { createRoot, createSignal } from 'solid-js';
import type { JobsApp } from '@digi/workbench-core/jobs/jobs.ts';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import type { TestProjectJournal } from '@digi/workbench-core/audition/test-project.ts';
import { STATE_TEXT, createActivity, goingOn } from './activity';
import { createLeftProject } from './left-project';
import { createRecordingSession, type RecordingSession } from './recording-session';
import { sameTarget, type RecordingTarget } from './recording-target';

export function createRecording(jobs: Pick<JobsApp, 'runJob'>, speaker: Speaker, journal: TestProjectJournal) {
  const [open, setOpen] = createSignal(false);
  const [held, setHeld] = createSignal<{ session: RecordingSession; dispose(): void }>();
  /** Work ended while the dialog was closed: it shows first at the next opening. */
  let unseen = false;
  const activity = createActivity(jobs, () => {
    unseen = !open() && activity.state().name !== 'idle';
    void left.check();
  });
  const left = createLeftProject(activity, journal);

  /** What the headers say: the work that goes on, else a project that is not loaded, else how the work ended. */
  function headline() {
    const state = activity.state();
    const record = left.record();
    if (!goingOn(state) && record) {
      const name = record.slots.find((entry) => entry.slot === record.originalSlot)?.name;
      return name
        ? `Your project '${name}' is not loaded`
        : `Your project in slot ${record.originalSlot + 1} is not loaded`;
    }
    return state.name === 'idle' ? undefined : `${STATE_TEXT[state.name]} · ${state.module}`;
  }

  /**
   * The dialog shows this module on this target. It keeps what it has while work goes on, and once for a result that
   * nobody saw.
   */
  function show(target: RecordingTarget, module: string) {
    if (activity.busy()) return;
    const now = held();
    if (unseen) {
      unseen = false;
      return;
    }
    if (now?.session.module === module && sameTarget(now.session.target(), target)) {
      now.session.retarget(target);
      return;
    }
    activity.dismiss();
    now?.dispose();
    createRoot((dispose) =>
      setHeld({ session: createRecordingSession(activity, speaker, left, target, module), dispose: () => dispose() }),
    );
  }

  return {
    state: activity.state,
    headline,
    project: left,
    busy: activity.busy,
    cancel: activity.cancel,
    stopWaiting: activity.stopWaiting,
    isOpen: open,
    open() {
      setOpen(true);
      void left.check();
    },
    /** Closes the dialog: its sound stops, the work does not. */
    close() {
      if (!open()) return;
      setOpen(false);
      speaker.silence('takes');
      activity.dismiss();
    },
    session: () => held()?.session,
    show,
    /** The selected target changed: the same one is taken over, another one gets its own takes and test. */
    follow(target: RecordingTarget, module: string) {
      const now = held()?.session;
      if (now && sameTarget(now.target(), target)) now.retarget(target);
      else show(target, module);
    },
  };
}

export type Recording = ReturnType<typeof createRecording>;
