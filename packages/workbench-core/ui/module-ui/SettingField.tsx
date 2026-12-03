import { Match, Show, Switch, onMount } from 'solid-js';
import type { DynamicSettings, Setting } from '@digi/module-ui';
import { ErrorLine, SettingRow } from '@digi/module-ui/ui';
import BooleanControl from './BooleanControl';
import ChoiceControl from './ChoiceControl';
import IntegerControl, { integerRange } from './IntegerControl';
import TextControl from './TextControl';
import { createSettingFieldModel } from './setting-field-model';

/** One row of the generic form: label and limits on the left; the control, Save and Reset on the right; what went wrong under the row. File names have their own control. */
export default function SettingField(props: {
  field: Exclude<Setting, { kind: 'file-name' }>;
  settings: DynamicSettings;
}) {
  // oxlint-disable-next-line solid/reactivity -- a row belongs to one setting
  const model = createSettingFieldModel(props.field, props.settings);
  onMount(() => void model.read());
  const as = <K extends Setting['kind']>(kind: K) =>
    props.field.kind === kind ? (props.field as Extract<Setting, { kind: K }>) : undefined;
  const description = () => {
    const text = as('text');
    if (text) return `Up to ${text.maxBytes} bytes`;
    const integer = as('integer');
    return integer ? integerRange(integer) : undefined;
  };
  return (
    <div class="module-field">
      <SettingRow label={props.field.label} description={description()} as="div">
        <Switch>
          <Match when={as('text')}>{(field) => <TextControl field={field()} model={model} />}</Match>
          <Match when={as('integer')}>{(field) => <IntegerControl field={field()} model={model} />}</Match>
          <Match when={as('boolean')}>{(field) => <BooleanControl field={field()} model={model} />}</Match>
          <Match when={as('choice')}>{(field) => <ChoiceControl field={field()} model={model} />}</Match>
        </Switch>
        <button type="button" class="set-btn primary" disabled={!model.canSave()} onClick={() => void model.save()}>
          Save
        </button>
        <button type="button" class="set-btn" disabled={!model.canReset()} onClick={() => void model.reset()}>
          Reset
        </button>
        <Show when={model.error()}>
          <button type="button" class="set-btn" disabled={model.busy()} onClick={() => void model.read()}>
            Read Again
          </button>
        </Show>
      </SettingRow>
      <Show when={model.storedRefused()}>
        <ErrorLine tone="muted" message="Stored value is invalid; showing the default." />
      </Show>
      <Show when={model.error()}>{(error) => <ErrorLine message={error()} />}</Show>
    </div>
  );
}
