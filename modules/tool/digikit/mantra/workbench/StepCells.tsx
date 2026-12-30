import { For, type JSX } from 'solid-js';
import { STEPS_PER_BEAT, inMask, stepState, type StepState } from './steps';

/**
 * The cells of some steps of one pass, with a gap after each beat.
 * With `label` it is an image of that name. Without, the row gives the text.
 * With `cell`, the caller draws each step, and `mask` and `trigs` have no effect.
 * Without `mask` or `trigs`, each cell is dark.
 */
export default function StepCells(props: {
  steps: readonly number[];
  /** the picked steps */
  mask?: Uint8Array;
  /** the trigs that are not muted */
  trigs?: Uint8Array;
  size?: 'small';
  label?: string;
  cell?: (step: number) => JSX.Element;
}) {
  const beats = () => {
    const out: number[][] = [];
    for (let i = 0; i < props.steps.length; i += STEPS_PER_BEAT) out.push(props.steps.slice(i, i + STEPS_PER_BEAT));
    return out;
  };
  const state = (step: number): StepState =>
    props.mask && props.trigs ? stepState(inMask(props.trigs, step), inMask(props.mask, step)) : 'empty';
  return (
    <span
      class="mt-cells"
      classList={{ small: props.size === 'small' }}
      role={props.label ? 'img' : undefined}
      aria-label={props.label}
      aria-hidden={props.label || props.cell ? undefined : 'true'}
    >
      <For each={beats()}>
        {(beat) => (
          <span class="mt-beat">
            <For each={beat}>
              {(step) =>
                props.cell ? (
                  props.cell(step)
                ) : (
                  <span class="mt-cell" classList={{ on: state(step) === 'plays', rests: state(step) === 'rests' }} />
                )
              }
            </For>
          </span>
        )}
      </For>
    </span>
  );
}
