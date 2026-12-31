import { Show, createEffect, createSignal, on } from 'solid-js';
import { Select } from '@digi/module-ui/ui';
import ReportView from '@digi/workbench-core/ui/dsp-report/ReportView.tsx';
import type { Outcome } from '@digi/workbench-core/ui/dsp-report/result.ts';
import { jobOf, type BaselineRuns, type ExportFormat } from './baseline-runs';

/** The baseline of the chosen module: run, progress, export and the report. */
export default function BaselineSection(props: {
  runs: BaselineRuns;
  module: string;
  /** Why no run can start; '' when one can. */
  refusal: string;
  /** Shows the selected failure in the drawer. */
  reveal(): void;
  choose(module: string): void;
}) {
  const [format, setFormat] = createSignal<ExportFormat>('html');
  createEffect(
    on(
      () => props.module,
      (module) => {
        if (module) void props.runs.load(module);
      },
    ),
  );
  const result = () => props.runs.result(props.module);
  const run = () => props.runs.run();
  const running = () => !!jobOf(run());
  const here = () => {
    const held = run();
    return held.phase !== 'idle' && held.module === props.module ? held : undefined;
  };
  const openResult = async () => {
    const module = await props.runs.openFile();
    if (module) props.choose(module);
  };
  const show = (outcome: Outcome) => {
    props.runs.select(props.module, outcome);
    props.reveal();
  };

  return (
    <section class="dsp-card" aria-label="Baseline">
      <div class="dsp-heading">
        <h3>Baseline</h3>
        <div class="dsp-actions">
          <button
            type="button"
            class="btn primary sm"
            disabled={running() || !!props.refusal}
            onClick={() => void props.runs.start(props.module, true)}
          >
            Run baseline (quick)
          </button>
          <button
            type="button"
            class="btn sm"
            disabled={running() || !!props.refusal}
            onClick={() => void props.runs.start(props.module, false)}
          >
            Run baseline (full)
          </button>
          <button type="button" class="btn sm" onClick={() => void openResult()}>
            Open result…
          </button>
          <Show when={result()}>
            <Select
              aria-label="Export format"
              value={format()}
              onChange={(event) => setFormat(event.currentTarget.value as ExportFormat)}
            >
              <option value="html">HTML</option>
              <option value="json">JSON</option>
            </Select>
            <button type="button" class="btn sm" onClick={() => void props.runs.export(props.module, format())}>
              Export…
            </button>
          </Show>
        </div>
      </div>
      <Show when={props.refusal}>
        <p role="status">{props.refusal}</p>
      </Show>
      <Show when={jobOf(run())}>
        {(held) => (
          <div class="dsp-baseline-progress" role="status">
            <span>
              {{ declaring: 'Preparing', running: 'Running', cancelling: 'Cancelling' }[held().phase]} {held().module}
              <Show when={held().progress}>
                {(step) => (
                  <>
                    {' '}
                    · {step().device} · {step().stage} {step().done} / {step().total}
                  </>
                )}
              </Show>
            </span>
            <progress value={held().progress?.done ?? 0} max={Math.max(1, held().progress?.total ?? 1)} />
            <button
              type="button"
              class="btn sm"
              disabled={held().phase === 'cancelling'}
              onClick={() => void props.runs.cancel()}
            >
              Cancel
            </button>
          </div>
        )}
      </Show>
      <Show when={here()?.phase === 'cancelled'}>
        <p role="status">Run cancelled.</p>
      </Show>
      <Show
        when={(() => {
          const held = here();
          return held?.phase === 'failed' ? held.message : undefined;
        })()}
      >
        {(message) => (
          <p class="dsp-fail" role="alert">
            Run failed: {message()}
          </p>
        )}
      </Show>
      <Show when={props.runs.notice()}>
        <p role="status">{props.runs.notice()}</p>
      </Show>
      <Show when={result()} keyed fallback={<p>No result. Run the baseline.</p>}>
        {(shown) => (
          <>
            <Show when={shown.file}>
              <p class="dsp-baseline-file" role="status">
                <span>File: {shown.file}</span>
                <button type="button" class="btn sm" onClick={() => void props.runs.closeFile(props.module)}>
                  Close file
                </button>
              </p>
            </Show>
            <Show when={shown.freshness.state === 'outdated'}>
              <p class="dsp-outdated" role="alert">
                ! Outdated: the module changed after this run.
              </p>
            </Show>
            <Show when={shown.freshness.state === 'unknown' && shown.freshness.why}>
              {(why) => (
                <p class="dsp-outdated" role="alert">
                  ! Cannot compare with the module: {why()}
                </p>
              )}
            </Show>
            <ReportView
              report={shown.report}
              open={show}
              selected={props.runs.selected()?.report === shown.report ? props.runs.selected()?.outcome : undefined}
            />
          </>
        )}
      </Show>
    </section>
  );
}
