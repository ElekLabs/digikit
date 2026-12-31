import { For } from 'solid-js';
import { Select } from '@digi/module-ui/ui';
import type { ModuleOption } from './module-list';

export default function ModuleMenu(props: { module: string; options: ModuleOption[]; choose(module: string): void }) {
  return (
    <Select aria-label="Module" value={props.module} onChange={(event) => props.choose(event.currentTarget.value)}>
      <option value="" disabled selected={!props.module}>
        Choose a module
      </option>
      <For each={props.options}>
        {(option) => (
          <option value={option.id} selected={option.id === props.module}>
            {option.id}
            {option.unavailable ? ' (unavailable)' : ''}
          </option>
        )}
      </For>
    </Select>
  );
}
