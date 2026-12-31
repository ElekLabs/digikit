import { For, Show, createMemo } from 'solid-js';
import type { EditorDiagnostic } from './editor-diagnostics';

/** The errors and warnings of the script. A click on one goes to its place. */
export default function Problems(props: { problems: readonly EditorDiagnostic[]; onGoTo: (at: number) => void }) {
  // a problem that stays keeps its key and so its line, and a screen reader does not read it again
  const byKey = createMemo(() => {
    const seen = new Map<string, number>();
    return new Map(
      props.problems.map((problem) => {
        const text = `${problem.severity} ${problem.message}`;
        const n = seen.get(text) ?? 0;
        seen.set(text, n + 1);
        return [`${text} ${n}`, problem];
      }),
    );
  });
  return (
    <section class="mt-problems" aria-label="Problems">
      <div aria-live="polite" aria-relevant="additions">
        <Show when={props.problems.length === 0}>
          <p class="mt-hint">No problems found.</p>
        </Show>
        <ul>
          <For each={[...byKey().keys()]}>
            {(key) => {
              // the last value stays while the line leaves the list
              const problem = createMemo<EditorDiagnostic>((last) => byKey().get(key) ?? last!);
              return (
                <li>
                  <button type="button" class="mt-problem" onClick={() => props.onGoTo(problem().from)}>
                    <span class={`mt-severity ${problem().severity}`}>
                      {problem().severity === 'error' ? 'Error' : 'Warning'}
                    </span>
                    <span class="mt-where">
                      line {problem().line}, column {problem().column}
                    </span>
                    <span class="mt-message">{problem().message}</span>
                  </button>
                </li>
              );
            }}
          </For>
        </ul>
      </div>
    </section>
  );
}
