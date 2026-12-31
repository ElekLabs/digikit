import { For, Show } from 'solid-js';
import StatusBadge from './StatusBadge.tsx';
import { testFiles, type TestResult } from './result.ts';

/** One line for the passed cases of each test, and one for each case that did not pass. */
export default function ModuleTests(props: { tests: TestResult[]; deviceName(id: string): string }) {
  return (
    <section aria-label="Module tests">
      <h3>Module tests</h3>
      <ul class="dr-tests">
        <For each={testFiles(props.tests)}>
          {(file) => (
            <>
              <Show when={file.passed}>
                <li>
                  <StatusBadge status="pass" text={`${file.passed} passed`} />
                  <span>{file.test}</span>
                  <small>{props.deviceName(file.device)}</small>
                </li>
              </Show>
              <For each={file.others}>
                {(result) => (
                  <li>
                    <StatusBadge status={result.status} />
                    <span>
                      {file.test}: {result.name}
                      <For each={result.notes}>{(note) => <small class="dr-note">{note}</small>}</For>
                    </span>
                    <small>{props.deviceName(file.device)}</small>
                  </li>
                )}
              </For>
            </>
          )}
        </For>
      </ul>
    </section>
  );
}
