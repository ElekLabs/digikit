import { For, createEffect } from 'solid-js';
import { Select } from '@digi/module-ui/ui';
import type { ModuleOption } from './module-list';

export default function ModuleMenu(props: { module: string; options: ModuleOption[]; choose(module: string): void }) {
  let select!: HTMLSelectElement;
  // one writer of the selection, after the options are in place: they can come after the module
  createEffect(() => {
    const module = props.module;
    if (props.options.length) select.value = module;
  });
  return (
    <Select ref={select} aria-label="Module" onChange={(event) => props.choose(event.currentTarget.value)}>
      <option value="" disabled>
        Choose a module
      </option>
      <For each={props.options}>
        {(option) => (
          <option value={option.id}>
            {option.id}
            {option.unavailable ? ' (unavailable)' : ''}
          </option>
        )}
      </For>
    </Select>
  );
}
