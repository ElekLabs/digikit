import { For, Show, createEffect, createMemo, createSignal, on } from 'solid-js';
import { Button, ErrorLine, Select, SettingRow, SettingsGroup } from '@digi/module-ui/ui';
import { useQuery, type DynamicSettings, type FileNameSetting } from '@digi/module-ui';
import { moduleFilePath } from '../../src/modules/dktransfer.ts';
import type { PageCtx } from '../transfer/TransferParts.tsx';

/** The stored name shown, with the revision a change of it is checked against. */
type Saved = { value: string | null; revision: number };

export default function FileChoice(props: {
  ctx: PageCtx;
  id: string;
  field: FileNameSetting;
  settings: DynamicSettings;
  files: () => { name: string; size: number }[];
}) {
  const [saved, setSaved] = createSignal<Saved>();
  const [choice, setChoice] = createSignal('');
  const dirty = () => choice() !== (saved()?.value ?? '');
  const take = (next: Saved) => {
    setSaved(next);
    setChoice(next.value ?? '');
  };
  // the stored name as the device has it, held while another one is picked and not yet saved
  const stored = useQuery(() => props.settings.get(props.field.id), {
    paused: () => !!props.ctx.busy() || dirty(),
  });
  createEffect(
    on(stored, (read) => {
      if (read?.ok) take(read as Saved);
    }),
  );
  const failure = () => {
    const read = stored();
    return read && !read.ok ? read.error.message : undefined;
  };
  const [notice, setNotice] = createSignal('');
  const choices = createMemo(() =>
    props
      .files()
      .filter(({ name, size }) => {
        if (
          !size ||
          !name.toLowerCase().endsWith(`.${props.field.extension}`) ||
          name.length <= props.field.extension.length + 1 ||
          name.length > props.field.maxBytes ||
          !/^[!-~ ]+$/.test(name) ||
          name.includes('\\')
        )
          return false;
        try {
          moduleFilePath(props.id, name);
          return true;
        } catch {
          return false;
        }
      })
      .map(({ name }) => name),
  );
  const missing = () => {
    const value = saved()?.value;
    return value && !choices().includes(value) ? value : undefined;
  };
  const save = () =>
    props.ctx.run('Saving', async () => {
      if (!saved()) return;
      setNotice('');
      const selected = choice();
      const next = selected
        ? await props.settings.put(props.field.id, selected, saved()!.revision)
        : await props.settings.reset(props.field.id, saved()!.revision);
      if (!next.ok) {
        // the pick is dropped and the stored value read again
        setChoice(saved()?.value ?? '');
        stored.refresh();
        throw new Error(next.error.message);
      }
      take(next as Saved);
      setNotice(props.field.apply === 'next-restart' ? 'Saved. Applies on next restart.' : 'Saved.');
    });

  const blocked = () => !!props.ctx.busy() || !!failure() || !saved();
  const description = () => notice() || (props.field.apply === 'next-restart' ? 'Applies on next restart.' : undefined);
  return (
    <div class="module-file-choice">
      <SettingsGroup title="Settings">
        <SettingRow label={props.field.label} description={description()}>
          <Select
            value={choice()}
            disabled={blocked()}
            onChange={(event) => {
              setChoice(event.currentTarget.value);
              setNotice('');
            }}
          >
            <option value="" selected={choice() === ''}>
              {props.field.resetLabel}
            </option>
            <Show when={missing()}>
              {(name) => (
                <option value={name()} selected={choice() === name()} disabled>
                  {name()} (missing)
                </option>
              )}
            </Show>
            <For each={choices()}>
              {(name) => (
                <option value={name} selected={choice() === name}>
                  {name}
                </option>
              )}
            </For>
          </Select>
          <Button variant="primary" disabled={blocked() || !dirty()} onClick={() => void save()}>
            Save
          </Button>
          <Show when={failure()}>
            <Button onClick={stored.refresh}>Read Again</Button>
          </Show>
        </SettingRow>
        <Show when={failure()}>
          {(message) => (
            <div class="module-error">
              <ErrorLine message={message()} />
            </div>
          )}
        </Show>
      </SettingsGroup>
    </div>
  );
}
