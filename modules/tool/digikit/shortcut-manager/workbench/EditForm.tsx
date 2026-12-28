import { For, Show, createSignal, createUniqueId, onCleanup } from 'solid-js';
import { useQuery } from '@digi/module-ui';
import { Button, ErrorLine, Select } from '@digi/module-ui/ui';
import { keyOf } from './actions';
import { Refusal, Scope, type Action, type Key } from './gen/shortcuts_pb.js';
import { moduleName, queryErrorText, refusalText } from './shortcut-text';
import type { ShortcutsService } from './shortcuts-service';
import { writeResult, type WriteResult } from './write-result';

export interface EditFormProps {
  service: ShortcutsService;
  action: Action;
  keys: readonly Key[];
  /** The device does not answer: nothing can be saved. */
  lost: boolean;
  onSaved(result: WriteResult): void;
  onCancel(): void;
}

/** New keys for one action: two lists, what the device says about the pair, and where to save it. */
export default function EditForm(props: EditFormProps) {
  const start = () => ({
    hold: keyOf(props.keys, props.action.hold, 1)?.code ?? 0,
    press: keyOf(props.keys, props.action.press, props.action.pressCount)?.code ?? 0,
  });
  // the lists start on the action's keys and then belong to the user
  const [hold, setHold] = createSignal(start().hold);
  const [press, setPress] = createSignal(start().press);
  const [scope, setScope] = createSignal(Scope.EVERY_PROJECT);
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal('');
  let open = true;
  onCleanup(() => {
    open = false;
  });
  const radio = createUniqueId();

  const check = useQuery(() => {
    const request = { module: props.action.module, action: props.action.action, hold: hold(), press: press() };
    return request.hold && request.press ? props.service.check(request) : Promise.resolve(undefined);
  });
  const answer = () => {
    const out = check();
    return out?.ok ? out.value : undefined;
  };
  const failure = () => {
    const out = check();
    return out && !out.ok ? queryErrorText(out.error) : '';
  };
  const blocked = () => answer()?.refusal !== Refusal.NONE;
  const choose = (set: (code: number) => void, code: number) => {
    set(code);
    setError('');
  };

  async function save() {
    const project = answer()?.project ?? false;
    setSaving(true);
    setError('');
    const out = await props.service.save({
      module: props.action.module,
      action: props.action.action,
      hold: hold(),
      press: press(),
      scope: project ? scope() : Scope.EVERY_PROJECT,
    });
    if (!open) return;
    setSaving(false);
    const result = writeResult(out);
    if (result.saved) props.onSaved(result);
    else setError(result.text);
  }

  const list = (label: string, value: () => number, set: (code: number) => void, wanted: (key: Key) => boolean) => (
    <label class="sm-key-list">
      <span>{label}</span>
      <Select value={String(value())} onChange={(event) => choose(set, Number(event.currentTarget.value))}>
        <Show when={!value()}>
          <option value="0">Choose a key</option>
        </Show>
        <For each={props.keys.filter(wanted)}>
          {(key) => (
            <option value={String(key.code)} selected={key.code === value()}>
              {key.name}
            </option>
          )}
        </For>
      </Select>
    </label>
  );

  return (
    <form
      class="sm-edit"
      aria-label={`Edit ${props.action.label}`}
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div class="sm-key-lists">
        {list('Hold', hold, setHold, (key) => key.hold)}
        {/* an action takes a key group or one key, as its keys are */}
        {list('Press', press, setPress, (key) => key.press && key.count > 1 === props.action.pressCount > 1)}
      </div>
      <Show when={answer()}>
        {(said) => (
          <>
            <Show when={said().clash}>
              <p class="sm-warning" role="status">
                Keys already mapped to {moduleName(said().clashModuleId)}
              </p>
            </Show>
            <Show when={said().stockName}>
              <p class="sm-warning" role="status">
                The instrument uses these keys: {said().stockName}
              </p>
            </Show>
            <Show when={said().inactive}>
              <p class="sm-warning" role="status">
                This instrument does not have one of these keys.
              </p>
            </Show>
            <Show when={said().refusal !== Refusal.NONE}>
              <ErrorLine message={refusalText(said().refusal)} />
            </Show>
          </>
        )}
      </Show>
      <Show when={failure()}>
        <ErrorLine message={failure()} />
      </Show>
      <Show when={error()}>
        <ErrorLine message={error()} />
      </Show>
      <div class="sm-edit-foot">
        <Show when={answer()?.project}>
          <div class="sm-scope" role="radiogroup" aria-label="Save for">
            <span class="sm-scope-title">Save for</span>
            <span class="sm-scope-choices">
              <label>
                <input
                  type="radio"
                  name={radio}
                  checked={scope() === Scope.EVERY_PROJECT}
                  onChange={() => setScope(Scope.EVERY_PROJECT)}
                />
                every project
              </label>
              <label>
                <input
                  type="radio"
                  name={radio}
                  checked={scope() === Scope.THIS_PROJECT}
                  onChange={() => setScope(Scope.THIS_PROJECT)}
                />
                this project
              </label>
            </span>
          </div>
        </Show>
        <div class="sm-edit-buttons">
          <Button onClick={() => props.onCancel()}>Cancel</Button>
          <Button type="submit" variant="primary" disabled={!answer() || blocked() || saving() || props.lost}>
            {answer()?.stockName ? 'Use anyway' : 'Save'}
          </Button>
        </div>
      </div>
    </form>
  );
}
