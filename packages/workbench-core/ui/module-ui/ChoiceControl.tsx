import { For } from 'solid-js';
import type { ChoiceSetting } from '@digi/module-ui';
import { Select } from '@digi/module-ui/ui';
import type { SettingFieldModel } from './setting-field-model.ts';

/** The select of a choice setting; its label is the row's. */
export default function ChoiceControl(props: { field: ChoiceSetting; model: SettingFieldModel }) {
  return (
    <Select
      aria-label={props.field.label}
      disabled={!props.model.saved() || props.model.busy()}
      onChange={(e) => props.model.edit(e.currentTarget.value)}
    >
      <For each={props.field.choices}>
        {(choice) => (
          <option value={choice} selected={props.model.draft() === choice}>
            {choice}
          </option>
        )}
      </For>
    </Select>
  );
}
