import { For, Show } from 'solid-js';
import type { Report } from './result.ts';
import StatusBadge from './StatusBadge.tsx';

export default function VerdictPanel(props: { report: Report }) {
  const total = () => props.report.verdict.levels.reduce((sum, level) => sum + level.failures, 0);
  return (
    <section class="dr-verdict" classList={{ failed: total() > 0 }} aria-label="Verdict">
      <p class="dr-reached">
        Level reached <strong>{props.report.verdict.reached ?? 'None'}</strong>
        <Show when={total()}>
          <span class="dr-fail">
            {total()} {total() === 1 ? 'failure' : 'failures'}
          </span>
        </Show>
      </p>
      <ul class="dr-levels">
        <For each={props.report.verdict.levels}>
          {(level) => (
            <li class={`dr-level dr-edge-${level.status}`}>
              <strong>{level.level}</strong>
              <StatusBadge status={level.status} />
              <small>
                {[
                  level.failures ? `${level.failures} failed` : '',
                  level.passed ? `${level.passed} passed` : '',
                  level.notJudged ? `${level.notJudged} not judged` : '',
                ]
                  .filter(Boolean)
                  .join(', ')}
              </small>
              <Show when={level.provisional}>
                <small class="dr-provisional">! Provisional limits</small>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <For each={props.report.notRun}>{(line) => <p class="dr-fail">Not run: {line}</p>}</For>
    </section>
  );
}
