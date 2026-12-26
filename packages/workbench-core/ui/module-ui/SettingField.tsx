import { Match, Show, Switch, createEffect, on } from 'solid-js';
import { useQuery, type DynamicSettings, type Setting } from '@digi/module-ui';
import { Button, ErrorLine, SettingRow } from '@digi/module-ui/ui';
import BooleanControl from './BooleanControl.tsx';
import ChoiceControl from './ChoiceControl.tsx';
import IntegerControl, { integerRange } from './IntegerControl.tsx';
import TextControl from './TextControl.tsx';
import { createSettingFieldModel } from './setting-field-model.ts';

/** One row of the generic form: label and limits on the left; the control, Save and Reset on the right; what went wrong under the row. File names have their own control. */
export default function SettingField(props: {
  field: Exclude<Setting, { kind: 'file-name' }>;
  settings: DynamicSettings;
}) {
  // oxlint-disable-next-line solid/reactivity -- a row belongs to one setting
  const model = createSettingFieldModel(props.field, props.settings);
  const stored = useQuery(() => props.settings.get(props.field.id), { paused: () => model.editing() });
  createEffect(on(stored, (next) => next && model.read(next)));
  const readAgain = () => {
    model.discard();
    stored.refresh();
  };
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
        <Button variant="primary" disabled={!model.canSave()} onClick={() => void model.save()}>
          Save
        </Button>
        <Button disabled={!model.canReset()} onClick={() => void model.reset()}>
          Reset
        </Button>
        <Show when={model.error()}>
          <Button disabled={model.busy()} onClick={readAgain}>
            Read Again
          </Button>
        </Show>
      </SettingRow>
      <Show when={model.storedRefused()}>
        <div class="module-error">
          <ErrorLine tone="muted" message="Stored value is invalid; showing the default." />
        </div>
      </Show>
      <Show when={model.error()}>
        {(error) => (
          <div class="module-error">
            <ErrorLine message={error()} />
          </div>
        )}
      </Show>
    </div>
  );
}
