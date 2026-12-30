// One result, the same in the Workbench's DSP tab and in the exported page: verdict first, then the failures, the parameter
// matrix and what passed.
import { For, Show, createSignal } from 'solid-js';
import FailureDetail from './FailureDetail.tsx';
import Matrix from './Matrix.tsx';
import StatusBadge from './StatusBadge.tsx';
import VerdictPanel from './VerdictPanel.tsx';
import { failures, limitText, type Outcome, type Report } from './result.ts';
import './report.css';

export default function ReportView(props: {
  report: Report;
  /** Shows a failure somewhere else (the Workbench's drawer); without it a failure opens in place. */
  open?(outcome: Outcome): void;
  selected?: Outcome;
}) {
  const [expanded, setExpanded] = createSignal<Outcome>();
  const shown = () => props.selected ?? expanded();
  const show = (outcome: Outcome) => {
    if (props.open) props.open(outcome);
    else setExpanded((held) => (held === outcome ? undefined : outcome));
  };
  const failed = () => failures(props.report);
  const tests = () => props.report.tests ?? [];
  const rest = (status: (outcome: Outcome) => boolean) =>
    props.report.outcomes.filter((outcome) => !outcome.knob && status(outcome));
  const checks = () => rest((outcome) => outcome.level !== null && outcome.status !== 'fail');
  const values = () => rest((outcome) => outcome.status === 'info');
  const Checks = (list: { title: string; rows: Outcome[] }) => (
    <Show when={list.rows.length}>
      <details>
        <summary>
          {list.title} ({list.rows.length})
        </summary>
        <ul class="dr-checks">
          <For each={list.rows}>
            {(outcome) => (
              <li>
                <StatusBadge status={outcome.status} />
                <span>{outcome.check}</span>
                <span>{outcome.value}</span>
                <small>{outcome.detail}</small>
              </li>
            )}
          </For>
        </ul>
      </details>
    </Show>
  );

  return (
    <article class="dr-report" aria-label={`Baseline of ${props.report.module}`}>
      <header class="dr-head">
        <h2>{props.report.module}</h2>
        <small>
          {[
            props.report.version,
            new Date(props.report.dateMs).toLocaleString(),
            props.report.quick ? 'quick run' : 'full run',
            props.report.devices.join(', '),
            props.report.path,
          ]
            .filter(Boolean)
            .join(' · ')}
        </small>
      </header>
      <VerdictPanel report={props.report} />
      <Show when={failed().length}>
        <section aria-label="Failures">
          <h3>Failures</h3>
          <ul class="dr-failures">
            <For each={failed()}>
              {(outcome) => (
                <li>
                  <button type="button" aria-expanded={shown() === outcome} onClick={() => show(outcome)}>
                    <StatusBadge status="fail" text={outcome.level ?? 'Fail'} />
                    <span class="dr-what">
                      {outcome.check}: {outcome.value}, {limitText(outcome)}
                    </span>
                    <span>{outcome.knob ?? ''}</span>
                    <small>{outcome.detail}</small>
                  </button>
                  <Show when={!props.open && shown() === outcome}>
                    <FailureDetail report={props.report} outcome={outcome} />
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>
      <Show when={tests().length}>
        <section aria-label="Module tests">
          <h3>Module tests</h3>
          <ul class="dr-checks">
            <For each={tests()}>
              {(test) => (
                <li>
                  <StatusBadge status={test.status} />
                  <span>{test.name}</span>
                  <span>
                    <For each={test.notes}>{(note) => <div>{note}</div>}</For>
                  </span>
                  <small>
                    {test.test}, {test.device}
                  </small>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>
      <Matrix report={props.report} open={show} />
      <Checks title="Other checks" rows={checks()} />
      <Checks title="Measured values" rows={values()} />
    </article>
  );
}
