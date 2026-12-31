import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { STATE_TEXT, canCancel, goingOn, waitsForUser } from './activity';
import type { Recording } from './recording';

/** What goes on, what the user is asked to do, and the way to end it. */
export default function ActivityLine(props: { recording: Recording }) {
  const going = () => {
    const state = props.recording.state();
    return goingOn(state) ? state : undefined;
  };
  return (
    <Show when={going()}>
      {(state) => (
        <div class="dsp-actions dsp-run">
          <p role="status">{state().notice ?? STATE_TEXT[state().name]}</p>
          <Show when={waitsForUser(state())}>
            <Button onClick={() => props.recording.stopWaiting()}>Stop waiting</Button>
          </Show>
          <Show when={!waitsForUser(state()) && (canCancel(state()) || state().name === 'cancelling')}>
            <Button disabled={state().name === 'cancelling'} onClick={() => props.recording.cancel()}>
              Cancel
            </Button>
          </Show>
        </div>
      )}
    </Show>
  );
}
