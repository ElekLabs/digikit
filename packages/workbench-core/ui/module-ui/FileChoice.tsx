import { For, Show, createEffect, createMemo, createResource, createSignal } from 'solid-js';
import { ErrorLine, SettingRow, SettingsGroup } from '@digi/module-ui/ui';
import { settled } from '../settled.ts';
import type { DynamicSettings, FileNameSetting } from '@digi/module-ui';
import { moduleFilePath } from '../../src/modules/dktransfer';
import { errorLine } from '../../src/modules/backend';
import type { PageCtx } from '../transfer/TransferParts';

type Saved = { value: string | null; revision: number };

export default function FileChoice(props: {
  ctx: PageCtx;
  id: string;
  field: FileNameSetting;
  settings: DynamicSettings;
  files: () => { name: string; size: number }[];
  refresh: () => unknown;
}) {
  const [saved, { mutate, refetch }] = createResource(
    () => [props.field.id, props.refresh()] as const,
    async ([key]) => {
      const read = await props.settings.get(key);
      if (!read.ok) throw new Error(read.error.message);
      return read as Saved;
    },
  );
  const [choice, setChoice] = createSignal('');
  const [notice, setNotice] = createSignal('');
  createEffect(() => {
    if (!saved.loading && !saved.error) setChoice(saved()?.value ?? '');
  });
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
  const snapshot = () => (saved.error ? undefined : settled(saved));
  const missing = () => {
    const value = snapshot()?.value;
    return value && !choices().includes(value) ? value : undefined;
  };
  const dirty = () => choice() !== (snapshot()?.value ?? '');
  const save = () =>
    props.ctx.run('Saving', async () => {
      if (!snapshot()) return;
      setNotice('');
      const selected = choice();
      const next = selected
        ? await props.settings.put(props.field.id, selected)
        : await props.settings.reset(props.field.id);
      if (!next.ok) throw new Error(next.error.message);
      mutate(next as Saved);
      setNotice(props.field.apply === 'next-restart' ? 'Saved. Applies on next restart.' : 'Saved.');
    });

  const blocked = () => !!props.ctx.busy() || saved.loading || !!saved.error || !snapshot();
  const description = () =>
    notice() || (props.field.apply === 'next-restart' ? 'Applies on next restart.' : undefined);
  return (
    <div class="module-file-choice">
      <SettingsGroup title="Settings">
        <SettingRow label={props.field.label} description={description()}>
          <select
            class="set-select"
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
          </select>
          <button
            type="button"
            class="set-btn primary"
            disabled={blocked() || saved.loading || !!saved.error || !dirty()}
            onClick={() => void save()}
          >
            Save
          </button>
          <Show when={saved.error}>
            <button type="button" class="set-btn" onClick={() => void refetch()}>
              Read Again
            </button>
          </Show>
        </SettingRow>
        <Show when={saved.error}>
          <div class="module-file-error">
            <ErrorLine message={errorLine(saved.error)} />
          </div>
        </Show>
      </SettingsGroup>
    </div>
  );
}
