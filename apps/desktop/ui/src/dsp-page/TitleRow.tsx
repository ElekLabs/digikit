import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import type { Baseline } from './baseline/baseline';
import ModuleMenu from './ModuleMenu';
import type { Recording } from './recording/recording';
import RecordingStatus from './recording/RecordingStatus';
import type { ModuleOption } from './module-list';
import ResultButtons from './ResultButtons';
import RunButtons from './RunButtons';

/** "DSP", the module, the runs; on the right the recording and the result files. */
export default function TitleRow(props: {
  module: string;
  options: ModuleOption[];
  choose(module: string): void;
  baseline?: Baseline;
  /** No run can start for this module. */
  refused: boolean;
  /** Opens the recording; absent when the target cannot record. */
  record?(): void;
  /** Its work shows here, with its module, until it is seen. */
  recording?: Recording;
}) {
  return (
    <header class="dsp-title-row">
      <h2>DSP</h2>
      <Show when={props.options.length}>
        <ModuleMenu module={props.module} options={props.options} choose={props.choose} />
      </Show>
      <Show when={props.baseline}>
        {(baseline) => (
          <RunButtons run={baseline().run} module={props.module} blocked={!props.module || props.refused} />
        )}
      </Show>
      <span class="dsp-space" />
      <Show
        when={props.recording?.state().name !== 'idle' && props.recording}
        fallback={
          <Show when={props.record}>
            {(record) => (
              <Button disabled={!props.module} onClick={() => record()()}>
                Record from target…
              </Button>
            )}
          </Show>
        }
      >
        {(recording) => <RecordingStatus recording={recording()} show={() => recording().open()} />}
      </Show>
      <Show when={props.baseline}>
        {(baseline) => <ResultButtons results={baseline().results} module={props.module} opened={props.choose} />}
      </Show>
    </header>
  );
}
