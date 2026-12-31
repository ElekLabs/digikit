import { Button } from '@digi/module-ui/ui';
import type { Recording } from './recording';

/** The recording's state and module, or the project that is not loaded, in a header; it opens the dialog. */
export default function RecordingStatus(props: { recording: Recording; show(): void }) {
  return <Button onClick={() => props.show()}>{props.recording.headline()}</Button>;
}
