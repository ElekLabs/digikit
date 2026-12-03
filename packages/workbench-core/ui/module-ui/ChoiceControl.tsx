import { For } from 'solid-js';
import type { ChoiceSetting } from '@digi/module-ui';
import type { SettingFieldModel } from './setting-field-model';

/** The select of a choice setting; its label is the row's. */
export default function ChoiceControl(props: { field: ChoiceSetting; model: SettingFieldModel }) {
  return (
    <select
      class="set-select"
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
    </select>
  );
}
