import type { TextSetting } from '@digi/module-ui';
import { TextInput } from '@digi/module-ui/ui';
import type { SettingFieldModel } from './setting-field-model.ts';

/** The input of a text setting; its label and limit are the row's. */
export default function TextControl(props: { field: TextSetting; model: SettingFieldModel }) {
  return (
    <TextInput
      aria-label={props.field.label}
      value={String(props.model.draft() ?? '')}
      placeholder={props.model.saved()?.unset ? 'Unset' : undefined}
      disabled={!props.model.saved() || props.model.busy()}
      onInput={(e) => props.model.edit(e.currentTarget.value)}
    />
  );
}
