import { For, Show, createMemo } from 'solid-js';
import { matrix, overText, statusMark, type Outcome, type Report } from './result.ts';

export default function Matrix(props: { report: Report; open(outcome: Outcome): void }) {
  const table = createMemo(() => matrix(props.report));
  return (
    <Show when={table().knobs.length}>
      <section aria-label="Parameters">
        <h3>Parameters</h3>
        <div class="dr-scroll">
          <table class="dr-matrix">
            <thead>
              <tr>
                <th scope="col">
                  <span class="dr-hidden">Parameter</span>
                </th>
                <For each={table().columns}>{(column) => <th scope="col">{column.check ?? column.id}</th>}</For>
              </tr>
            </thead>
            <tbody>
              <For each={table().knobs}>
                {(knob) => (
                  <tr>
                    <th scope="row">{knob}</th>
                    <For each={table().columns}>
                      {(column) => (
                        <Show when={table().cell(knob, column.id)} fallback={<td>–</td>}>
                          {(outcome) => (
                            <td
                              class={`dr-cell dr-${outcome().status}`}
                              title={outcome().value}
                              aria-label={`${knob} ${column.check ?? column.id}: ${outcome().value}`}
                            >
                              <Show
                                when={outcome().status === 'fail'}
                                fallback={
                                  <>
                                    {statusMark[outcome().status].symbol}{' '}
                                    {outcome().status === 'pass' ? '' : statusMark[outcome().status].word}
                                  </>
                                }
                              >
                                <button type="button" onClick={() => props.open(outcome())}>
                                  ✕ {overText(outcome())}
                                </button>
                              </Show>
                            </td>
                          )}
                        </Show>
                      )}
                    </For>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </section>
    </Show>
  );
}
