import type { BooleanSetting } from '@digi/module-ui';
import { Switch } from '@digi/module-ui/ui';
import type { SettingFieldModel } from './setting-field-model.ts';

/** The switch of a boolean setting; its label is the row's. */
export default function BooleanControl(props: { field: BooleanSetting; model: SettingFieldModel }) {
  return (
    <Switch
      aria-label={props.field.label}
      checked={props.model.draft() === true}
      disabled={!props.model.saved() || props.model.busy()}
      onChange={(e) => props.model.edit(e.currentTarget.checked)}
    />
  );
}
