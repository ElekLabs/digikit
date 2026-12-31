// The owner of the recording of one module on one target: the takes made by hand and the target test.
import { createSignal } from 'solid-js';
import type { Speaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import type { Activity } from './activity';
import type { LeftProject } from './left-project';
import type { RecordingTarget } from './recording-target';
import { createTakes } from './takes';
import { createTargetTest } from './target-test/target-test';

export function createRecordingSession(
  activity: Activity,
  speaker: Speaker,
  project: LeftProject,
  initial: RecordingTarget,
  module: string,
) {
  const [target, setTarget] = createSignal(initial);
  const takes = createTakes(activity, target, module);
  const test = createTargetTest(activity, project, target, module);
  return {
    module,
    speaker,
    target,
    takes,
    test,
    /** The same target, read again: what the test read of it may have changed. */
    retarget(next: RecordingTarget) {
      if (next === target()) return;
      setTarget(() => next);
      test.recheck();
    },
  };
}

export type RecordingSession = ReturnType<typeof createRecordingSession>;
