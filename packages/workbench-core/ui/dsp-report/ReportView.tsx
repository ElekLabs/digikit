// One result, the same on the Workbench's DSP page and in the exported page: verdict first, then the failures, the
// module tests, the parameter matrix and the folded checks.
import { Show, createSignal } from 'solid-js';
import CheckList from './CheckList.tsx';
import FailureList from './FailureList.tsx';
import Matrix from './Matrix.tsx';
import ModuleTests from './ModuleTests.tsx';
import VerdictPanel from './VerdictPanel.tsx';
import { failures, metaText, otherChecks, measuredValues, type Outcome, type Report } from './result.ts';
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
        <FailureList
          report={props.report}
          failed={failed()}
          shown={shown()}
          show={show}
          player={'player' in props ? props.player : undefined}
        />
      </Show>
      <Show when={tests().length}>
        <ModuleTests tests={tests()} deviceName={deviceNameOf} />
      </Show>
      <Matrix report={props.report} open={show} />
      <CheckList title="Other checks" rows={otherChecks(props.report)} />
      <CheckList title="Measured values" rows={measuredValues(props.report)} />
    </article>
  );
}
