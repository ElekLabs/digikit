// One box of the signal path: its name, one number, and a word for what it is when it is not a step of the firmware.
import { Show, type JSX } from 'solid-js';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import type { PathStep } from '@digi/workbench-core/path/columns.ts';

export default function PathBox(props: {
  step: PathStep;
  /** `none`: others have numbers and this box has none. Undefined: no box has one. */
  value?: number | 'shared' | 'none';
  /** The name of the step that it can also run after. */
  orAfter?: string;
  /** The modules that run in this place. */
  modules: string[];
  selected: boolean;
  tabbable: boolean;
  open(): void;
}): JSX.Element {
  const node = () => props.step.node;
  const number = () => {
    const value = props.value;
    if (value === 'none') return 'Not measured';
    return value === 'shared' ? 'Shared' : value !== undefined && percent(value);
  };
  const kind = () => {
    if (node().analog) return 'Analog';
    if (props.modules.length) return '◆ Module';
    if (node().owner === 'modulePlace') return 'Place for a module';
    return props.step.into ?? (props.orAfter && `or after ${props.orAfter}`);
  };
  return (
    <button
      type="button"
      class="path-box"
      classList={{ low: props.step.low, module: !!props.modules.length, unproven: node().proof === 'none' }}
      data-node={node().id}
      aria-pressed={props.selected}
      tabindex={props.tabbable ? 0 : -1}
      onClick={() => props.open()}
    >
      <span class="path-name">{props.modules.join(', ') || node().name}</span>
      <Show when={number()}>
        <span class="path-number">{number()}</span>
      </Show>
      <Show when={kind()}>
        <small>{kind()}</small>
      </Show>
    </button>
  );
}
