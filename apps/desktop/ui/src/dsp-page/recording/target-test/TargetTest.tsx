import { Show } from 'solid-js';
import type { RecordingSession } from '../recording-session';
import DeviceSetup from './DeviceSetup';
import RunOptions from './RunOptions';
import ScriptPicker from './ScriptPicker';
import TestReport from './TestReport';
import TestSteps from './TestSteps';

/** The scripted test on the target: it records both takes in a project of its own. */
export default function TargetTest(props: { session: RecordingSession }) {
  const test = () => props.session.test;
  return (
    <section aria-label="Target test">
      <h4>Target test</h4>
      <ScriptPicker test={test()} />
      <Show when={test().error()}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            {reason()}
          </p>
        )}
      </Show>
      <DeviceSetup test={test()} />
      <RunOptions test={test()} />
      <TestSteps test={test()} />
      <TestReport session={props.session} />
    </section>
  );
}
