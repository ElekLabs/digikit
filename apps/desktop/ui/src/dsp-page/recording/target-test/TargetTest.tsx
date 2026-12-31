import { Show, untrack } from 'solid-js';
import type { CaptureSource } from '@digi/workbench-core/audition/capture.ts';
import type { RecordingSession } from '../recording-session';
import DeviceSetup from './DeviceSetup';
import RunOptions from './RunOptions';
import ScriptPicker from './ScriptPicker';
import { createTargetTest } from './target-test';
import TestReport from './TestReport';
import TestSteps from './TestSteps';

/** The scripted test on the target: it records both takes in a project of its own. */
export default function TargetTest(props: { session: RecordingSession; source: CaptureSource }) {
  // the view is made again for another session
  const test = createTargetTest(
    untrack(() => props.session),
    () => props.source,
  );
  return (
    <section aria-label="Target test">
      <h4>Target test</h4>
      <ScriptPicker test={test} />
      <Show when={test.error()}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            {reason()}
          </p>
        )}
      </Show>
      <DeviceSetup test={test} />
      <RunOptions test={test} />
      <TestSteps test={test} />
      <TestReport test={test} />
    </section>
  );
}
