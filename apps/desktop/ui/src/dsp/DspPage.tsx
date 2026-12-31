import { Show, createEffect, createMemo, createResource, createSignal, on } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { Host } from '@digi/workbench-core/host/host.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import Audition, { createAuditionState, type AuditionTarget } from './Audition';
import type { BaselineRuns } from './baseline-runs';
import DspHeader, { type ModuleOption } from './DspHeader';
import DspResult from './DspResult';
import { createModuleChoice } from './module-choice';
import RecordDialog from './RecordDialog';
import './dsp-page.css';

export default function DspPage(props: {
  active: boolean;
  rig?: Host['dspQuality'];
  /** The baseline runs and their results; absent when the host cannot run them. */
  baseline?: BaselineRuns;
  /** Shows the failure that is selected in the report. */
  revealFailure?(): void;
  /** The selected target, or why it cannot record; absent when the host cannot record. */
  audition?: AuditionTarget | string;
  workspace?: SavedWorkspace;
  saveDsp?(module: string): Promise<void>;
}) {
  const choice = createModuleChoice(
    () => props.workspace,
    () => props.saveDsp,
  );
  const [catalog] = createResource(
    () => (props.active ? props.rig : undefined),
    async (rig) => {
      try {
        return { modules: await rig.listModules() };
      } catch (cause) {
        return { error: `Modules did not load. ${errorText(cause)}` };
      }
    },
  );
  // a resource read while it loads replaces the page area with "Loading…": read it only once it has a value
  const listed = () => settled(catalog)?.modules;
  const options = createMemo<ModuleOption[]>(() => {
    const known = listed();
    const ids = new Set(known?.map((module) => module.id));
    const others = [...new Set([props.workspace?.document.dsp?.module, choice.module()])]
      .filter((id): id is string => !!id && !ids.has(id))
      .map((id) => ({ id, unavailable: !!known }));
    return [...others, ...(known ?? []).map(({ id }) => ({ id }))];
  });
  const refused = () => {
    const known = listed();
    return !!known && !!choice.module() && !known.some((module) => module.id === choice.module());
  };

  const [recording, setRecording] = createSignal(false);
  const auditionBusy = createSignal(false);
  // kept while the dialog is closed: the takes are still there when it opens again
  const audition = createMemo(
    on(
      () => [props.audition, choice.module(), props.workspace] as const,
      ([target, module]) =>
        target && typeof target !== 'string' && module ? createAuditionState(target, module, auditionBusy) : undefined,
    ),
  );
  const closeRecording = () => setRecording(false);
  // the dialog goes with the page
  createEffect(() => {
    if (!props.active) closeRecording();
  });

  return (
    <Show when={props.active}>
      <main class="dsp-page" aria-label="DSP">
        <DspHeader
          module={choice.module()}
          modules={options()}
          choose={choice.choose}
          runs={props.baseline}
          refused={refused()}
          record={props.audition ? () => setRecording(true) : undefined}
          recording={auditionBusy[0]()}
        />
        <Show when={choice.error()}>
          {(message) => (
            <p class="dsp-fail" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={props.rig && catalog.loading}>
          <p role="status">Loading modules…</p>
        </Show>
        <Show when={!catalog.loading && catalog()?.error}>
          <p class="dsp-fail" role="alert">
            {catalog()?.error}
          </p>
        </Show>
        <Show when={listed()?.length === 0}>
          <p role="status">No machine or effect found.</p>
        </Show>
        <Show when={props.baseline} keyed>
          {(runs) => (
            <Show
              when={choice.module()}
              fallback={
                <Show when={listed()?.length}>
                  <p>Choose a module.</p>
                </Show>
              }
            >
              <DspResult
                runs={runs}
                module={choice.module()}
                refused={refused()}
                reveal={() => props.revealFailure?.()}
              />
            </Show>
          )}
        </Show>
        <Show when={props.audition}>
          <RecordDialog open={recording()} close={closeRecording}>
            <Show
              when={audition()}
              keyed
              fallback={
                <p role="status">
                  {typeof props.audition === 'string' ? props.audition : 'Choose a loaded send effect.'}
                </p>
              }
            >
              {(state) => <Audition state={state} />}
            </Show>
          </RecordDialog>
        </Show>
      </main>
    </Show>
  );
}
