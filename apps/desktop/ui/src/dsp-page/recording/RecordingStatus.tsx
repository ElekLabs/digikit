import { Button } from '@digi/module-ui/ui';
import { STATE_TEXT } from './activity';
import type { Recording } from './recording';

/** The state of the recording and its module, in a header; it opens the dialog again. */
export default function RecordingStatus(props: { recording: Recording; show(): void }) {
  const text = () => {
    const state = props.recording.state();
    return state.name === 'idle' ? '' : `${STATE_TEXT[state.name]} · ${state.module}`;
  };
  return <Button onClick={() => props.show()}>{text()}</Button>;
}
