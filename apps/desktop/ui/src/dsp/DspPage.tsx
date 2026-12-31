import { For, Show, batch, createEffect, createMemo, createResource, createSignal, on, onCleanup } from 'solid-js';
import { settled } from '@digi/workbench-core/ui/settled.ts';
import { deviceNameOf, registry } from '@digi/workbench-core/data/device-profiles.ts';
import type { FsHost, Host } from '@digi/workbench-core/host/host.ts';
import type { TargetFixtureOutcome } from '@digi/workbench-core/host/target-fixture.ts';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';
import FixtureAudio from './FixtureAudio';
import BaselineSection from './BaselineSection';
import type { BaselineRuns } from './baseline-runs';
import Audition, { createAuditionState, type AuditionTarget } from './Audition';
import { errorText } from '@digi/error-text';
import './dsp-page.css';

const fixtureDevices = registry.devices.filter((profile) => profile.acceptance?.readyDir);
type FixtureSelection = { module: string; device: string };
type FixtureResult = FixtureSelection &
  ({ folder: string; outcome: 'pass' | 'fail'; detail?: string | null } | { error: string });

export default function DspPage(props: {
  active: boolean;
  fs: Pick<FsHost, 'read'>;
  rig?: Host['dspQuality'];
  /** The baseline runs and their results; absent when the host cannot run them. */
  baseline?: BaselineRuns;
  /** Shows the failure that is selected in the baseline report. */
  revealFailure?(): void;
  /** Runs the prepared target fixture; absent when the host has no native fixture port. */
  runFixture?(
    module: string,
    device: string,
    control: { signal: AbortSignal; onProgress(line: string): void },
  ): Promise<TargetFixtureOutcome>;
  audition?: AuditionTarget | string;
  fixtureEmulator?: boolean;
  fixtureDevice?: string;
  workspace?: SavedWorkspace;
  workspaceBusy?: boolean;
  saveDsp?(module: string): Promise<void>;
}) {
  const [moduleId, setModuleId] = createSignal('');
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal('');
  const [savedNote, setSavedNote] = createSignal('');
  const [catalog] = createResource(
    () => (props.active ? props.rig : undefined),
    async (rig) => {
      try {
        return { modules: await rig.listModules() };
      } catch (cause) {
        return { error: `Modules failed to load. ${errorText(cause)}` };
      }
    },
  );
  // a resource read while it loads replaces the page area with "Loading…": read it only once it has a value
  const settledCatalog = () => settled(catalog);
  const choices = () => settledCatalog()?.modules ?? [];
  const moduleChoice = () => choices().find((choice) => choice.id === moduleId());
  const otherChoices = createMemo(() => {
    const ids = new Set([props.workspace?.document.dsp?.module, moduleId()]);
    return [...ids].filter((id): id is string => !!id && !choices().some((choice) => choice.id === id));
  });
  const [chosenFixtureDevice, setChosenFixtureDevice] = createSignal('');
  const [fixtureRun, setFixtureRun] = createSignal<FixtureSelection>();
  const [fixtureResult, setFixtureResult] = createSignal<FixtureResult>();
  const [fixtureProgress, setFixtureProgress] = createSignal<string[]>([]);
  let fixtureAbort: AbortController | undefined;
  const fixtureVisible = () => props.fixtureEmulator && !!props.runFixture;
  const loadedFixtureDevice = () => fixtureDevices.find(({ id }) => id === props.fixtureDevice);
  const fixtureDevice = () => loadedFixtureDevice()?.id ?? chosenFixtureDevice();
  const selectedFixtureResult = () => {
    const result = fixtureResult();
    if (result?.module === moduleId() && result.device === fixtureDevice()) return result;
  };
  const auditionBusy = createSignal(false);
  const audition = createMemo(
    on(
      () => [props.audition, moduleId(), props.workspace] as const,
      ([target, module]) =>
        target && typeof target !== 'string' && module ? createAuditionState(target, module, auditionBusy) : undefined,
    ),
  );
  let request = 0;
  onCleanup(() => ++request);

  createEffect(
    on(
      () => props.workspace,
      (workspace) => {
        ++request;
        batch(() => {
          setModuleId(workspace?.document.dsp?.module ?? '');
          setSaving(false);
          setError('');
          setSavedNote('');
        });
      },
    ),
  );

  onCleanup(() => fixtureAbort?.abort());

  async function runFixture() {
    const run = props.runFixture;
    const module = moduleId();
    const device = fixtureDevice();
    if (!fixtureVisible() || !run || !module || !device || fixtureRun()) return;
    const selection = { module, device };
    const abort = new AbortController();
    fixtureAbort = abort;
    batch(() => {
      setFixtureRun(selection);
      setFixtureResult(undefined);
      setFixtureProgress([]);
    });
    try {
      const outcome = await run(module, device, {
        signal: abort.signal,
        onProgress: (line) => setFixtureProgress((lines) => [...lines.slice(-4), line]),
      });
      setFixtureResult({ ...selection, ...outcome });
    } catch (cause) {
      const message = errorText(cause);
      setFixtureResult({ ...selection, error: `Could not run the target fixture. ${message}` });
    } finally {
      fixtureAbort = undefined;
      setFixtureRun(undefined);
    }
  }

  async function saveToWorkspace() {
    const save = props.saveDsp;
    const module = moduleId();
    if (!save || !module || saving() || props.workspaceBusy) return;
    const id = ++request;
    batch(() => {
      setSaving(true);
      setError('');
      setSavedNote('');
    });
    try {
      await save(module);
      if (id === request && moduleId() === module) setSavedNote('DSP selection saved to the workspace.');
    } catch (cause) {
      if (id === request && moduleId() === module) setError(`DSP save to the workspace failed. ${errorText(cause)}`);
    } finally {
      if (id === request) setSaving(false);
    }
  }

  return (
    <Show when={props.active}>
      <main class="dsp-page" aria-label="DSP quality">
        <header class="dsp-heading">
          <h2>DSP quality</h2>
        </header>
        <Show when={props.rig || props.workspace}>
          <div class="dsp-run dsp-actions">
            <label>
              Module
              <select
                value={moduleId()}
                onChange={(event) => {
                  const module = event.currentTarget.value;
                  batch(() => {
                    setModuleId(module);
                    setError('');
                    setSavedNote('');
                  });
                }}
              >
                <option value="" disabled selected={!moduleId()}>
                  Choose a module
                </option>
                <For each={otherChoices()}>
                  {(id) => (
                    <option value={id} selected={id === moduleId()}>
                      {id}
                      {catalog.state === 'ready' && !catalog()?.error ? ' (unavailable)' : ''}
                    </option>
                  )}
                </For>
                <For each={choices()}>
                  {(choice) => (
                    <option value={choice.id} selected={choice.id === moduleId()}>
                      {choice.name} ({choice.id})
                    </option>
                  )}
                </For>
              </select>
            </label>
            <Show when={props.workspace && props.saveDsp}>
              <button
                type="button"
                class="btn sm"
                disabled={saving() || !!props.workspaceBusy || !moduleId()}
                onClick={() => void saveToWorkspace()}
              >
                Save to Workspace
              </button>
            </Show>
          </div>
        </Show>
        <Show when={props.rig}>
          <Show when={catalog.loading}>
            <p role="status">Loading modules…</p>
          </Show>
          <Show when={!catalog.loading && catalog()?.error}>
            <p class="dsp-fail" role="alert">
              {catalog()?.error}
            </p>
          </Show>
          <Show when={!catalog.loading && catalog()?.modules?.length === 0}>
            <p role="status">No source machines or effects found.</p>
          </Show>
        </Show>
        <Show when={saving()}>
          <p role="status">Saving DSP to workspace…</p>
        </Show>
        <Show when={savedNote()}>
          <p role="status">{savedNote()}</p>
        </Show>
        <Show when={error()}>
          {(message) => (
            <p class="dsp-fail" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={props.baseline} keyed>
          {(runs) => (
            <Show when={moduleId()} fallback={<p role="status">Choose a module to run its baseline.</p>}>
              <BaselineSection
                runs={runs}
                module={moduleId()}
                refusal={
                  settledCatalog()?.modules && !moduleChoice()
                    ? `The rig cannot run ${moduleId()}: it is not a machine or effect in the module library.`
                    : ''
                }
                reveal={() => props.revealFailure?.()}
                choose={setModuleId}
              />
            </Show>
          )}
        </Show>
        <Show when={fixtureVisible()}>
          <section class="dsp-card" aria-label="Target fixture">
            <h3>Target fixture</h3>
            <p>Runs in a separate emulator using the device's acceptance firmware.</p>
            <div class="dsp-actions dsp-run">
              <Show
                when={loadedFixtureDevice()}
                fallback={
                  <label>
                    Device
                    <select
                      value={fixtureDevice()}
                      onChange={(event) => setChosenFixtureDevice(event.currentTarget.value)}
                    >
                      <option value="" disabled selected={!fixtureDevice()}>
                        Choose a device
                      </option>
                      <For each={fixtureDevices}>
                        {({ id, name }) => (
                          <option value={id} selected={fixtureDevice() === id}>
                            {name}
                          </option>
                        )}
                      </For>
                    </select>
                  </label>
                }
              >
                {(profile) => <span>{profile().name}</span>}
              </Show>
              <button
                type="button"
                class="btn sm"
                disabled={!moduleChoice() || !fixtureDevice() || !!fixtureRun()}
                onClick={() => void runFixture()}
              >
                Run Target Test
              </button>
            </div>
            <Show when={fixtureRun()}>
              {(run) => (
                <p role="status">
                  Running {run().module} on {deviceNameOf(run().device)}…
                  <button type="button" class="btn sm" onClick={() => fixtureAbort?.abort()}>
                    Cancel
                  </button>
                </p>
              )}
            </Show>
            <Show when={fixtureRun() && fixtureProgress().length}>
              <ul class="dsp-progress" aria-label="Target test progress">
                <For each={fixtureProgress()}>{(line) => <li>{line}</li>}</For>
              </ul>
            </Show>
            <Show when={selectedFixtureResult()} keyed>
              {(result) =>
                'error' in result ? (
                  <p class="dsp-fail" role="alert">
                    {result.error}
                  </p>
                ) : (
                  <>
                    <p role="status">
                      <strong class={`dsp-${result.outcome}`}>{result.outcome.toUpperCase()}</strong>
                    </p>
                    <Show when={result.detail}>
                      <p class="dsp-fail" role="alert">
                        {result.detail}
                      </p>
                    </Show>
                    <p>
                      Artifacts <code>{result.folder}</code>
                    </p>
                    <FixtureAudio fs={props.fs} folder={result.folder} passed={result.outcome === 'pass'} />
                  </>
                )
              }
            </Show>
          </section>
        </Show>
        <Show when={props.audition}>
          <section class="dsp-card" aria-label="Selected target audition">
            <h3>Selected target audition</h3>
            <Show
              when={audition()}
              keyed
              fallback={<p>{typeof props.audition === 'string' ? props.audition : 'Choose a loaded send effect.'}</p>}
            >
              {(state) => <Audition state={state} showEmulatorTest={!fixtureVisible()} />}
            </Show>
          </section>
        </Show>
      </main>
    </Show>
  );
}
