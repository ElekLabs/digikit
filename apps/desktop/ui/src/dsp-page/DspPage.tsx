import { Show, createEffect, on, untrack } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import type { Baseline } from './baseline/baseline';
import { createModuleChoice } from './module-choice';
import { createModuleList } from './module-list';
import ModuleResult from './ModuleResult';
import RecordDialog from './recording/RecordDialog';
import LeftProjectOffer from './recording/LeftProjectOffer';
import type { Recording } from './recording/recording';
import RecordingView from './recording/RecordingView';
import type { RecordingTarget } from './recording/recording-target';
import StatusLine from './StatusLine';
import TitleRow from './TitleRow';
import './dsp-page.css';

export default function DspPage(props: {
  active: boolean;
  rig?: Host['dspQuality'];
  /** The baseline run and its results; absent when the host cannot run them. */
  baseline?: Baseline;
  /** Shows the failure that is selected in the report. */
  revealFailure?(): void;
  /** The selected target, or why it cannot record; absent when the host cannot record. */
  recordingTarget?: RecordingTarget | string;
  /** The app's recording; it goes on whatever this page shows. */
  recording?: Recording;
  workspace?: SavedWorkspace;
  saveDsp?(module: string): Promise<void>;
}) {
  const choice = createModuleChoice(
    () => props.workspace,
    () => props.saveDsp,
  );
  const modules = createModuleList(
    () => (props.active ? props.rig : undefined),
    () => [props.workspace?.document.dsp?.module, choice.module()],
  );

  const ready = () => {
    const target = props.recordingTarget;
    const module = choice.module();
    return target && typeof target !== 'string' && module ? ([target, module] as const) : undefined;
  };
  // an opening or a choice of module shows that module; a new reading of the target is taken over
  createEffect(
    on(
      () => [props.recording?.isOpen(), choice.module()],
      ([open]) => {
        const now = ready();
        if (open && now) props.recording!.show(...now);
      },
    ),
  );
  createEffect(
    on(
      () => props.recordingTarget,
      () => {
        const now = ready();
        if (props.recording?.isOpen() && now) props.recording.follow(...now);
      },
      { defer: true },
    ),
  );
  // the dialog goes with the page
  createEffect(() => {
    if (!props.active) untrack(() => props.recording?.close());
  });
  /** What the dialog shows: the work and its end whatever the target says now, else why the target cannot record. */
  const session = () => {
    const recording = props.recording;
    if (!recording) return;
    return recording.state().name !== 'idle' || typeof props.recordingTarget !== 'string'
      ? recording.session()
      : undefined;
  };
  const noSession = () =>
    typeof props.recordingTarget === 'string' ? props.recordingTarget : 'Choose a loaded send effect.';

  return (
    <Show when={props.active}>
      <main class="dsp-page" aria-label="DSP">
        <TitleRow
          module={choice.module()}
          options={modules.options()}
          choose={choice.choose}
          baseline={props.baseline}
          refused={modules.refuses(choice.module())}
          record={props.recordingTarget ? props.recording?.open : undefined}
          recording={props.recording}
        />
        <Show when={props.baseline} keyed>
          {(baseline) => <StatusLine baseline={baseline} module={choice.module()} />}
        </Show>
        <Show when={choice.error() || modules.error()}>
          {(message) => (
            <p class="dsp-fail" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={modules.loading()}>
          <p role="status">Loading modules…</p>
        </Show>
        <Show when={modules.empty()}>
          <p role="status">No machine or effect found.</p>
        </Show>
        <Show when={props.baseline} keyed>
          {(baseline) => (
            <Show
              when={choice.module()}
              fallback={
                <Show when={modules.some()}>
                  <p>Choose a module.</p>
                </Show>
              }
            >
              <ModuleResult
                baseline={baseline}
                module={choice.module()}
                refused={modules.refuses(choice.module())}
                reveal={() => props.revealFailure?.()}
              />
            </Show>
          )}
        </Show>
        <Show when={props.recording}>
          {(recording) => (
            <RecordDialog open={recording().isOpen()} close={recording().close}>
              <LeftProjectOffer project={recording().project} />
              <Show when={session()} keyed fallback={<p role="status">{noSession()}</p>}>
                {(held) => <RecordingView recording={recording()} session={held} />}
              </Show>
            </RecordDialog>
          )}
        </Show>
      </main>
    </Show>
  );
}
