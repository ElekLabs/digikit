import { For, Show, createMemo, createSignal } from 'solid-js';
import StepCells from '../StepCells';
import { rowsOf } from '../steps';
import type { ShownStep, StepState } from './shown-steps';
import './step-sequencer.css';

const STATE_TEXT: Record<StepState, string> = { plays: 'plays', rests: 'rests', empty: 'no trig' };

/**
 * A large button for each step, in rows of a bar. It shows the state of the step and the position. A click adds or
 * removes the trig. Tab enters the group once. The arrow keys move by one step or one bar.
 */
export default function StepSequencer(props: {
  steps: readonly ShownStep[];
  /** true when the steps are those of an older script */
  old: boolean;
  /** the step that plays now */
  at: number | undefined;
  onToggle: (step: number) => void;
}) {
  let group!: HTMLDivElement;
  const [current, setCurrent] = createSignal(0);
  // only a new length may make buttons again
  const length = createMemo(() => props.steps.length);
  const rows = createMemo(() => rowsOf(length()));
  // the track can be shorter than it was
  const stop = () => Math.min(current(), length() - 1);
  const move = (event: KeyboardEvent) => {
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -16, ArrowDown: 16, Home: -length(), End: length() }[event.key];
    if (by === undefined) return;
    event.preventDefault();
    const to = Math.min(Math.max(stop() + by, 0), length() - 1);
    setCurrent(to);
    group.querySelectorAll('button')[to]?.focus();
  };
  return (
    <div class="mt-sequencer">
      <div
        ref={group}
        class="mt-steps"
        classList={{ 'mt-old': props.old }}
        role="group"
        aria-label="Trigs"
        onKeyDown={move}
      >
        <For each={rows()}>
          {(row) => (
            <StepCells
              steps={row}
              mask={undefined}
              cell={(step) => {
                // a button of a step that the track just lost can update once more
                const shown = () => props.steps[step] ?? { state: 'empty', trig: false, changed: false };
                const label = () =>
                  `Step ${step + 1}, ${STATE_TEXT[shown().state]}` +
                  (shown().changed ? `, trig ${shown().trig ? 'added' : 'removed'} for the next pass` : '');
                return (
                  <button
                    type="button"
                    class="mt-step"
                    classList={{ at: props.at === step, changed: shown().changed }}
                    aria-label={label()}
                    aria-pressed={shown().trig ? 'true' : 'false'}
                    aria-current={props.at === step ? 'step' : undefined}
                    tabIndex={step === stop() ? 0 : -1}
                    onFocus={() => setCurrent(step)}
                    onClick={() => props.onToggle(step)}
                  >
                    <span class="mt-step-number">{step + 1}</span>
                    <span class="mt-cell" classList={{ on: shown().state === 'plays', rests: shown().state === 'rests' }} />
                  </button>
                );
              }}
            />
          )}
        </For>
      </div>
      <p class="mt-legend" aria-hidden="true">
        <span>
          <span class="mt-cell on" /> Plays
        </span>
        <span>
          <span class="mt-cell rests" /> Trig rests
        </span>
        <span>
          <span class="mt-cell" /> No trig
        </span>
        <Show when={props.at !== undefined}>
          <span>
            <span class="mt-cell changed" /> Changes next pass
          </span>
        </Show>
      </p>
    </div>
  );
}
