import { For, Show } from 'solid-js';
import { Button, Select } from '@digi/module-ui/ui';
import { deviceNameOf } from '@digi/workbench-core/data/device-profiles.ts';
import MenuButton from '@digi/workbench-core/ui/menu/MenuButton.tsx';
import { metaText } from '@digi/workbench-core/ui/dsp-report/result.ts';
import { jobOf, progressText, type BaselineRuns } from './baseline-runs';

export interface ModuleOption {
  id: string;
  /** Not in the module library. */
  unavailable?: boolean;
}

/** The title row of the DSP page and the line below it: which module, what runs and which result shows. */
export default function DspHeader(props: {
  module: string;
  modules: ModuleOption[];
  choose(module: string): void;
  runs?: BaselineRuns;
  /** Why no run can start for this module. */
  refused: boolean;
  /** Opens the recording; absent when the host cannot record. */
  record?(): void;
  recording: boolean;
}) {
  const job = () => props.runs && jobOf(props.runs.run());
  const result = () => props.runs?.result(props.module);
  const cancelled = () => {
    const run = props.runs?.run();
    return run?.phase === 'cancelled' && run.module === props.module;
  };
  const blocked = () => !props.module || props.refused;
  const openResult = async () => {
    const module = await props.runs!.openFile();
    if (module) props.choose(module);
  };
  const exportItems = () =>
    (['html', 'json'] as const).map((format) => ({
      kind: 'action' as const,
      id: format,
      label: format.toUpperCase(),
      run: () => void props.runs!.export(props.module, format),
    }));

  return (
    <header class="dsp-header">
      <div class="dsp-title-row">
        <h2>DSP</h2>
        <Show when={props.modules.length}>
          <Select
            aria-label="Module"
            value={props.module}
            onChange={(event) => props.choose(event.currentTarget.value)}
          >
            <option value="" disabled selected={!props.module}>
              Choose a module
            </option>
            <For each={props.modules}>
              {(option) => (
                <option value={option.id} selected={option.id === props.module}>
                  {option.id}
                  {option.unavailable ? ' (unavailable)' : ''}
                </option>
              )}
            </For>
          </Select>
        </Show>
        <Show when={props.runs}>
          {(runs) => (
            <>
              <Show
                when={job()}
                fallback={
                  <Button
                    class="dsp-run-button"
                    variant="primary"
                    disabled={blocked()}
                    onClick={() => void runs().start(props.module, true)}
                  >
                    Run
                  </Button>
                }
              >
                {(held) => (
                  <Button
                    class="dsp-run-button"
                    variant="primary"
                    disabled={held().phase === 'cancelling'}
                    onClick={() => void runs().cancel()}
                  >
                    {held().phase === 'cancelling' ? 'Cancelling' : 'Cancel'}
                  </Button>
                )}
              </Show>
              <Button disabled={blocked() || !!job()} onClick={() => void runs().start(props.module, false)}>
                Run full
              </Button>
            </>
          )}
        </Show>
        <span class="dsp-space" />
        <Show when={props.record}>
          {(record) => (
            <Button disabled={!props.module} onClick={() => record()()}>
              {props.recording ? 'Recording…' : 'Record from target…'}
            </Button>
          )}
        </Show>
        <Show when={props.runs}>
          <Button onClick={() => void openResult()}>Open…</Button>
          <MenuButton label="Export" as={Button} items={exportItems()} disabled={!result()}>
            Export… <span aria-hidden="true">▾</span>
          </MenuButton>
        </Show>
      </div>
      <div class="dsp-status" role="status">
        <Show
          when={job()}
          fallback={<Show when={result()}>{(shown) => <span>{metaText(shown().report, deviceNameOf)}</span>}</Show>}
        >
          {(held) => (
            <>
              <span>
                {held().module === props.module ? '' : `${held().module} · `}
                {progressText(held(), deviceNameOf)}
              </span>
              <progress
                aria-label="Run progress"
                value={held().progress?.done ?? 0}
                max={Math.max(1, held().progress?.total ?? 1)}
              />
            </>
          )}
        </Show>
        <Show when={!job() && result()}>
          {(shown) => (
            <>
              <Show when={shown().freshness.state === 'outdated'}>
                <strong class="dsp-warn">! Outdated</strong>
              </Show>
              <Show
                when={(() => {
                  const freshness = shown().freshness;
                  return freshness.state === 'unknown' ? freshness.why : undefined;
                })()}
              >
                {(why) => <strong class="dsp-warn">! Cannot compare with the module: {why()}</strong>}
              </Show>
              <Show when={shown().file}>
                {(file) => (
                  <>
                    <span>File: {file()}</span>
                    <Button onClick={() => void props.runs!.closeFile(props.module)}>Close file</Button>
                  </>
                )}
              </Show>
            </>
          )}
        </Show>
        <Show when={cancelled()}>
          <span>Run cancelled.</span>
        </Show>
        <Show when={props.runs?.notice()}>{(notice) => <span>{notice()}</span>}</Show>
      </div>
    </header>
  );
}
