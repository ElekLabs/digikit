import { Show, createEffect, on } from 'solid-js';
import ReportView from '@digi/workbench-core/ui/dsp-report/ReportView.tsx';
import type { Outcome } from '@digi/workbench-core/ui/dsp-report/result.ts';
import type { Baseline } from './baseline/baseline';
import { jobOf } from './baseline/baseline-run';

/** The result of the chosen module, or why there is none. */
export default function ModuleResult(props: {
  baseline: Baseline;
  module: string;
  refused: boolean;
  /** Shows the selected failure in the drawer. */
  reveal(): void;
}) {
  createEffect(
    on(
      () => props.module,
      (module) => {
        if (module) void props.baseline.results.load(module);
      },
    ),
  );
  const result = () => props.baseline.results.of(props.module);
  const failure = () => {
    const run = props.baseline.run.state();
    return run.phase === 'failed' && run.module === props.module ? run : undefined;
  };
  const running = () => jobOf(props.baseline.run.state())?.module === props.module;
  const show = (outcome: Outcome) => {
    props.baseline.results.select(props.module, outcome);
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
            <p>{running() ? 'Running…' : 'No result yet.'}</p>
          </Show>
        }
      >
        {(shown) => {
          const selected = () => {
            const open = props.baseline.results.selected();
            return open?.report === shown.report ? open.outcome : undefined;
          };
          return <ReportView bare report={shown.report} open={show} selected={selected()} />;
        }}
      </Show>
    </>
  );
}
