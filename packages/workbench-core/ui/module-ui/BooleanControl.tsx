import type { BooleanSetting } from '@digi/module-ui';
import type { SettingFieldModel } from './setting-field-model';

/** The switch of a boolean setting; its label is the row's. */
export default function BooleanControl(props: { field: BooleanSetting; model: SettingFieldModel }) {
  return (
    <input
      class="set-switch"
      type="checkbox"
      role="switch"
      aria-label={props.field.label}
      checked={props.model.draft() === true}
      disabled={!props.model.saved() || props.model.busy()}
      onChange={(e) => props.model.edit(e.currentTarget.checked)}
    />
  );
}
