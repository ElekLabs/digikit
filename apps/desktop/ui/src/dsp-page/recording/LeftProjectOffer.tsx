import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { originalLabel, type LeftProject } from './left-project';

/** The project that an interrupted run left on the device, and the way to load the user's own again. */
export default function LeftProjectOffer(props: { project: LeftProject }) {
  return (
    <>
      <Show when={props.project.record()}>
        {(left) => (
          <div class="dsp-actions dsp-run">
            <p role="alert" class="dsp-fail">
              An earlier run left{' '}
              {left().testSlot >= 0 ? `the test project (slot ${left().testSlot + 1})` : 'its new test project'} on a{' '}
              {left().device}. Original project: {originalLabel(left())}.
            </p>
            <Button disabled={!props.project.canRestore()} onClick={() => void props.project.restore()}>
              Restore original project {originalLabel(left())}
            </Button>
          </div>
        )}
      </Show>
      <Show when={props.project.error()}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            {reason()}
          </p>
        )}
      </Show>
    </>
  );
}
