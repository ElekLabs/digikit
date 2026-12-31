import { Show, createEffect, on } from 'solid-js';
import ReportView from '@digi/workbench-core/ui/dsp-report/ReportView.tsx';
import type { Outcome } from '@digi/workbench-core/ui/dsp-report/result.ts';
import { jobOf, type BaselineRuns } from './baseline-runs';

/** The result of the chosen module, or why there is none. */
export default function DspResult(props: {
  runs: BaselineRuns;
  module: string;
  refused: boolean;
  /** Shows the selected failure in the drawer. */
  reveal(): void;
}) {
  createEffect(
    on(
      () => props.module,
      (module) => {
        if (module) void props.runs.load(module);
      },
    ),
  );
  const result = () => props.runs.result(props.module);
  const failure = () => {
    const run = props.runs.run();
    return run.phase === 'failed' && run.module === props.module ? run : undefined;
  };
  const running = () => jobOf(props.runs.run())?.module === props.module;
  const show = (outcome: Outcome) => {
    props.runs.select(props.module, outcome);
    props.reveal();
  };

  return (
    <>
      <Show when={props.refused}>
        <p role="status">{props.module} is not a machine or effect in the module library.</p>
      </Show>
      <Show when={failure()}>
        {(failed) => (
          <div class="dsp-failure" role="alert">
            <strong>{failed().stage === 'load' ? 'Module did not load.' : 'Run failed.'}</strong>
            <pre>{failed().message}</pre>
          </div>
        )}
      </Show>
      <Show
        when={result()}
        keyed
        fallback={
          <Show when={!props.refused && !failure()}>
            <p>{running() ? 'Running…' : 'No result.'}</p>
          </Show>
        }
      >
        {(shown) => (
          <ReportView
            bare
            report={shown.report}
            open={show}
            selected={props.runs.selected()?.report === shown.report ? props.runs.selected()?.outcome : undefined}
          />
        )}
      </Show>
    </>
  );
}
