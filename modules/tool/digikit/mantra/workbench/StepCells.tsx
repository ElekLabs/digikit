import { For } from 'solid-js';
import { STEPS_PER_BEAT, plays } from './steps';

/**
 * The cells of some steps of one pass, with a gap after each beat.
 * With `label` it is an image of that name. Without, the row gives the text.
 */
export default function StepCells(props: { steps: readonly number[]; mask: Uint8Array | undefined; size?: 'small'; label?: string }) {
  const beats = () => {
    const out: number[][] = [];
    for (let i = 0; i < props.steps.length; i += STEPS_PER_BEAT) out.push(props.steps.slice(i, i + STEPS_PER_BEAT));
    return out;
  };
  return (
    <span
      class="mt-cells"
      classList={{ small: props.size === 'small' }}
      role={props.label ? 'img' : undefined}
      aria-label={props.label}
      aria-hidden={props.label ? undefined : 'true'}
    >
      <For each={beats()}>
        {(beat) => (
          <span class="mt-beat">
            <For each={beat}>{(step) => <span class="mt-cell" classList={{ on: !!props.mask && plays(props.mask, step) }} />}</For>
          </span>
        )}
      </For>
    </span>
  );
}
