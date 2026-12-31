// The owner of the project that a target test left on a target: the journal of the run holds it until the user's project
// is loaded again. It is read at the start, with each new reading of the target and after each piece of work, so it is
// named whatever page, module or audio input there is.
import { createSignal, untrack } from 'solid-js';
import { errorText } from '@digi/error-text';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import {
  projectLoadedSince,
  restorePendingProject,
  type TestProjectJournal,
  type TestProjectRecord,
} from '@digi/workbench-core/audition/test-project.ts';
import { registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { Activity } from './activity';
import type { RecordingTarget } from './recording-target';

/** What a restore needs of the selected target; no audio. */
export type ProjectTarget = Pick<RecordingTarget, 'binding' | 'quiet'>;

export const CLOSE_WARNING = 'A target test runs. Your project is not loaded again yet.';

export const originalLabel = (record: TestProjectRecord) =>
  projectLabel(record.originalSlot, record.slots.find((entry) => entry.slot === record.originalSlot)?.name);

export const notLoadedText = (record: TestProjectRecord) =>
  `Did not load your project (${originalLabel(record)}). Load it on the device.`;

export function createLeftProject(
  activity: Activity,
  journal: TestProjectJournal,
  /** Whether the user has loaded a project on this target since. */
  loadedSince = async (target: ProjectTarget, record: TestProjectRecord) =>
    projectLoadedSince(await target.binding.session(), registry, record),
) {
  const [record, setRecord] = createSignal<TestProjectRecord>();
  const [target, setTarget] = createSignal<ProjectTarget>();
  const [error, setError] = createSignal('');
  let revision = 0;

  async function check() {
    // the work that goes on owns the journal
    if (activity.busy()) return;
    const own = ++revision;
    let left = await journal.read();
    const held = target();
    if (left && held) {
      try {
        if ((await loadedSince(held, left)) && own === revision && !activity.busy()) {
          await journal.clear();
          left = undefined;
        }
      } catch {
        // the target does not say: the project is still named
      }
    }
    if (own !== revision) return;
    setRecord(left);
    if (!left) setError('');
  }

  /** Loads the original project again. */
  async function restore() {
    const left = record();
    const held = target();
    if (!left || !held || activity.busy()) return;
    setError('');
    const options = {
      module: left.module,
      label: 'Restore project',
      phase: 'reloading' as const,
      closeWarning: CLOSE_WARNING,
      quiet: () => held.quiet(),
    };
    try {
      await activity.run(options, async (work) => {
        await restorePendingProject(await held.binding.session(), registry, journal, {
          signal: AbortSignal.any([work.signal, work.stopped]),
          onNotice: work.ask,
        });
      });
    } catch (cause) {
      setError(`${notLoadedText(left)} ${errorText(cause)}`);
    } finally {
      await check();
    }
  }

  void untrack(() => check());
  return {
    journal,
    record,
    error,
    /** The target that is there now, or undefined while there is none. */
    watch(next: ProjectTarget | undefined) {
      setTarget(() => next);
      void check();
    },
    canRestore: () => !!record() && !!target() && !activity.busy(),
    check,
    restore,
  };
}

export type LeftProject = ReturnType<typeof createLeftProject>;
