import { For, Show } from 'solid-js';
import FailureDetail from './FailureDetail.tsx';
import StatusBadge from './StatusBadge.tsx';
import { limitText, type Outcome, type Report } from './result.ts';
import type { SoundPlayer } from './sound-player.ts';

/** The failures, one row each. A row is open when it is the shown one; with `player` it opens in place. */
export default function FailureList(props: {
  report: Report;
  failed: Outcome[];
  shown?: Outcome;
  show(outcome: Outcome): void;
  player?: SoundPlayer;
}) {
  return (
    <section aria-label="Failures">
      <h3>Failures</h3>
      <ul class="dr-failures">
        <For each={props.failed}>
          {(outcome) => (
            <li>
              <button type="button" aria-expanded={props.shown === outcome} onClick={() => props.show(outcome)}>
                <StatusBadge status="fail" text={outcome.level ?? 'Fail'} />
                <span class="dr-what">
                  {outcome.check}: {outcome.value}, {limitText(outcome)}
                </span>
                <span>{outcome.knob ?? ''}</span>
                <small>{outcome.detail}</small>
              </button>
              <Show when={props.shown === outcome && props.player}>
                {(player) => <FailureDetail report={props.report} outcome={outcome} player={player()} />}
              </Show>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}
