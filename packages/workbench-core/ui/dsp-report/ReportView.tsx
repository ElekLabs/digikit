// One result, the same on the Workbench's DSP page and in the exported page: verdict first, then the failures, the parameter
// matrix and what passed.
import { For, Show, createSignal } from 'solid-js';
import FailureDetail from './FailureDetail.tsx';
import Matrix from './Matrix.tsx';
import ModuleTests from './ModuleTests.tsx';
import StatusBadge from './StatusBadge.tsx';
import VerdictPanel from './VerdictPanel.tsx';
import { failures, limitText, metaText, type Outcome, type Report } from './result.ts';
import type { SoundPlayer } from './sound-player.ts';
import { deviceNameOf } from '../../src/data/device-profiles.ts';
import './report.css';

export default function ReportView(
  props: {
    report: Report;
    /** Leaves out the module and run: the page around the view shows them. */
    bare?: boolean;
    selected?: Outcome;
  } & (
    | { /** Shows a failure somewhere else (the Workbench's drawer). */ open(outcome: Outcome): void }
    | { /** A failure opens in place, and this plays its sounds. */ player: SoundPlayer }
  ),
) {
  const [expanded, setExpanded] = createSignal<Outcome>();
  const shown = () => props.selected ?? expanded();
  const show = (outcome: Outcome) => {
    if ('open' in props) props.open(outcome);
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
    <article class="dr-report" aria-label={`Result of ${props.report.module}`}>
      <Show when={!props.bare}>
        <header class="dr-head">
          <h2>{props.report.module}</h2>
          <small>{metaText(props.report, deviceNameOf)}</small>
        </header>
      </Show>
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
                  <Show when={'player' in props && shown() === outcome && props.player}>
                    {(player) => <FailureDetail report={props.report} outcome={outcome} player={player()} />}
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>
      <Show when={tests().length}>
        <ModuleTests tests={tests()} deviceName={deviceNameOf} />
      </Show>
      <Matrix report={props.report} open={show} />
      <Checks title="Other checks" rows={checks()} />
      <Checks title="Measured values" rows={values()} />
    </article>
  );
}
