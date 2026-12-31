import { Show, createEffect, createMemo } from 'solid-js';
import type { CaptureSource } from '@digi/workbench-core/audition/capture.ts';
import ManualTakes from './ManualTakes';
import type { RecordingSession } from './recording-session';
import type { RecordingTarget } from './recording-target';
import TargetTest from './target-test/TargetTest';
import './recording.css';

type UsbSource = Extract<RecordingTarget['source'], { kind: 'usb' }>;

/** Records the selected target, device or emulator: two takes by hand, or a target test. */
export default function RecordingView(props: { session: RecordingSession }) {
  // a session keeps its target: the view is made again for another one
  const source = () => props.session.target.source;
  return (
    <Show
      when={source().kind === 'usb' && (source() as UsbSource)}
      keyed
      fallback={
        <Ways
          session={props.session}
          source={source() as Extract<CaptureSource, { kind: 'emulator' }>}
          from="Emulator master output"
        />
      }
    >
      {(usb) => <UsbInput session={props.session} source={usb} />}
    </Show>
  );
}

/** The USB audio input of a device: the footer's selection, or why there is none. */
function UsbInput(props: { session: RecordingSession; source: UsbSource }) {
  // One audio source per target: the footer's USB audio selection (Auto: the input matching the MIDI port) is what is recorded.
  const monitored = createMemo(() => props.source.selected().input, undefined, { equals: (a, b) => a?.id === b?.id });
  createEffect(() => props.session.chooseInput(monitored()?.id ?? ''));
  const unavailable = () => {
    const { choice, error } = props.source.selected();
    if (error) return error;
    if (choice === 'off') return 'USB audio is off. Choose an input in the footer.';
    const { target } = props.session.target.binding;
    return `No USB audio input for ${target.kind === 'midi' ? target.port : 'the target'}. Choose one in the footer.`;
  };
  return (
    <Show when={monitored()} keyed fallback={<p role="status">{unavailable()}</p>}>
      {(input) => (
        <Ways session={props.session} source={{ kind: 'usb', input: input.id }} from={`USB audio: ${input.name}`} />
      )}
    </Show>
  );
}

function Ways(props: { session: RecordingSession; source: CaptureSource; from: string }) {
  return (
    <>
      <p>
        {props.session.module} · {props.from}
      </p>
      <ManualTakes session={props.session} source={props.source} />
      <TargetTest session={props.session} source={props.source} />
    </>
  );
}
