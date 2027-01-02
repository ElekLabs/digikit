// One box of the signal path: its name, one number, and a word for what it is when it is not a step of the firmware.
import { Show, type JSX } from 'solid-js';
import type { TopologyNode } from '@digi/devices/topology';
import { percent } from '@digi/workbench-core/path/box-costs.ts';
import { ONE_LINE } from '@digi/workbench-core/path/box-size.ts';
import { wordsOf } from '@digi/workbench-core/path/box-words.ts';
import type { Rect } from '@digi/workbench-core/path/layout.ts';
import { placed } from './placed';

export default function PathBox(props: {
  node: TopologyNode;
  at: Rect;
  small: boolean;
  /** `none`: others have numbers and this box has none. Undefined: no box has one. */
  value?: number | 'shared' | 'none';
  nameOf(id: string): string | undefined;
  /** The modules that run in this place. */
  modules: string[];
  /** The selected box has no edge with this one. */
  dim: boolean;
  selected: boolean;
  tabbable: boolean;
  open(): void;
}): JSX.Element {
  const name = () => props.modules.join(', ') || props.node.name;
  const number = () => {
    const value = props.value;
    if (value === 'none') return 'Not measured';
    return value === 'shared' ? 'Shared' : value !== undefined && percent(value);
  };
  const words = () => (props.modules.length ? '◆ Module' : wordsOf(props.node, props.nameOf));
  return (
    <button
      type="button"
      class="path-box"
      classList={{
        small: props.small,
        'one-line': props.at[3] <= ONE_LINE,
        module: !!props.modules.length,
        dim: props.dim,
        unproven: props.node.proof === 'none',
      }}
      style={placed(props.at)}
      title={name()}
      data-node={props.node.id}
      aria-pressed={props.selected}
      tabindex={props.tabbable ? 0 : -1}
      onClick={() => props.open()}
    >
      <span class="path-name">{name()}</span>
      <Show when={!!words() || !!number()}>
        <span class="path-facts">
          <small>{words()}</small>
          <span class="path-number">{number()}</span>
        </span>
      </Show>
    </button>
  );
}
