import { Show, createEffect, createMemo, createSignal, on } from 'solid-js';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import type { Baseline } from './baseline/baseline';
import { createModuleChoice } from './module-choice';
import { createModuleList } from './module-list';
import ModuleResult from './ModuleResult';
import RecordDialog from './recording/RecordDialog';
import RecordingView from './recording/RecordingView';
import { createRecordingSession } from './recording/recording-session';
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

  const [dialogOpen, setDialogOpen] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  // kept while the dialog is closed: the takes are still there when it opens again
  const session = createMemo(
    on(
      () => [props.recordingTarget, choice.module(), props.workspace] as const,
      ([target, module]) =>
        target && typeof target !== 'string' && module
          ? createRecordingSession(target, module, [busy, setBusy])
          : undefined,
    ),
  );
  const closeDialog = () => setDialogOpen(false);
  // the dialog goes with the page
  createEffect(() => {
    if (!props.active) closeDialog();
  });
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
          record={props.recordingTarget ? () => setDialogOpen(true) : undefined}
          recording={busy()}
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
        <Show when={props.recordingTarget}>
          <RecordDialog open={dialogOpen()} close={closeDialog}>
            <Show when={session()} keyed fallback={<p role="status">{noSession()}</p>}>
              {(held) => <RecordingView session={held} />}
            </Show>
          </RecordDialog>
        </Show>
      </main>
    </Show>
  );
}
