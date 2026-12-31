import { For, Show } from 'solid-js';
import type { TargetStep } from '@digi/workbench-core/audition/target-scenario.ts';
import type { TargetTestRun } from './target-test';

const CHECKED: Record<string, string> = { peak: 'peak level', rms: 'level', 'tone-fit': 'tone level' };
/** Checks that compare the take with another one. */
const COMPARISONS = new Set(['differs', 'band-change']);

/** A step in the words of a user of the device. */
export function stepLabel(step: TargetStep): string {
  switch (step.action) {
    case 'verify-effect':
      return 'Check the send effect';
    case 'set-send':
      return `Set send of track 1 to ${step.value}`;
    case 'set-param':
      return `Set a sound value of track ${step.track} to ${step.value}`;
    case 'capture':
      return `Record ${step.take}`;
    case 'check':
      if (COMPARISONS.has(step.kind))
        return `Check that ${step.take} differs from ${typeof step.other === 'string' ? step.other : 'dry'}`;
      return `Check ${CHECKED[step.kind] ?? step.kind} of ${step.take}`;
  }
}

/** The steps of the script, folded, each with its result once it ran. */
export default function TestSteps(props: { test: TargetTestRun }) {
  const failed = () => props.test.results().filter((done) => done.outcome === 'fail').length;
  return (
    <Show when={props.test.scenario()}>
      {(parsed) => (
        <>
          <Show when={props.test.locked() && props.test.results().length}>
            <p role="status">
              Step {Math.min(props.test.results().length + 1, parsed().steps.length)} of {parsed().steps.length}
            </p>
          </Show>
          <details>
            <summary>
              Steps ({parsed().steps.length}){failed() ? `, ${failed()} failed` : ''}
            </summary>
            <ol>
              <For each={parsed().steps}>
                {(step, index) => (
                  <li>
                    {stepLabel(step)}
                    <Show when={props.test.results()[index()]}>
                      {(done) => (
                        <>
                          {' · '}
                          <strong class={`dsp-${done().outcome}`}>{done().outcome.toUpperCase()}</strong>
                          <Show when={done().error}>{(reason) => <p>{reason()}</p>}</Show>
                          <Show when={done().evidence}>
                            {(evidence) => (
                              <details>
                                <summary>Step data</summary>
                                <pre>{JSON.stringify(evidence(), null, 2)}</pre>
                              </details>
                            )}
                          </Show>
                        </>
                      )}
                    </Show>
                  </li>
                )}
              </For>
            </ol>
          </details>
        </>
      )}
    </Show>
  );
}
