import { For, Show } from 'solid-js';
import type { TargetStep } from '@digi/workbench-core/audition/target-scenario.ts';
import type { TargetTestRun } from './target-test';

function stepLabel(step: TargetStep): string {
  switch (step.action) {
    case 'verify-effect':
      return 'Verify active send effect';
    case 'set-send':
      return `Set Track 1 send to ${step.value}`;
    case 'set-param':
      return `Set Track ${step.track} word ${step.word} to ${step.value}`;
    case 'capture':
      return `Capture ${step.take}`;
    case 'check':
      return `Check ${step.kind} of ${step.take}`;
  }
}

/** The steps of the script, each with its result once it ran. */
export default function TestSteps(props: { test: TargetTestRun }) {
  return (
    <Show when={props.test.scenario()}>
      {(parsed) => (
        <>
          <Show when={props.test.phase() === 'running'}>
            <p role="status">
              Running step {Math.min(props.test.results().length + 1, parsed().steps.length)} of {parsed().steps.length}{' '}
              · {parsed().name}
            </p>
          </Show>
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
                              <summary>Step evidence</summary>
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
        </>
      )}
    </Show>
  );
}
