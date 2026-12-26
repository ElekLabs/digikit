import { createSignal } from 'solid-js';
import {
  settingValueCodec,
  type AnySettingValue,
  type DynamicSettings,
  type Setting,
  type SettingResult,
} from '@digi/module-ui';

/** The value a setting shows while nothing valid is stored: its default (text and file names show empty). */
export const defaultValue = (setting: Setting): Exclude<AnySettingValue, null> =>
  settingValueCodec.unsetValue(setting) ?? '';

export interface FieldSaved {
  /** The stored display value; null for text that is unset. A refused stored value reads as unset. */
  value: AnySettingValue;
  unset: boolean;
}

/** The state of one generic form field: the saved value, the draft the control edits and the requests that move them. A control only renders it. */
export function createSettingFieldModel(setting: Setting, settings: DynamicSettings) {
  const [saved, setSaved] = createSignal<FieldSaved>();
  const [draft, setDraft] = createSignal<AnySettingValue>(defaultValue(setting));
  const [edited, setEdited] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal('');
  const [refused, setRefused] = createSignal(false);

  /** Takes a stored value as the device answered it: a read's (the field is not being edited) or a change's. */
  function show(next: SettingResult<AnySettingValue>) {
    setError('');
    if (!next.ok) {
      setError(next.error.message);
      return;
    }
    setRefused(false);
    setSaved({ value: next.value, unset: next.unset });
    setDraft(next.value ?? defaultValue(setting));
    setEdited(false);
  }

  /** A read of the field: a stored value the device refuses shows as the default. */
  function read(next: SettingResult<AnySettingValue>) {
    if (next.ok || next.error.code !== 'invalid-stored') return show(next);
    setError('');
    setRefused(true);
    setSaved({ value: defaultValue(setting), unset: true });
    setDraft(defaultValue(setting));
    setEdited(false);
  }

  async function change(action: 'save' | 'reset') {
    setBusy(true);
    setError('');
    try {
      const id = setting.id;
      show(
        action === 'save'
          ? await settings.put(id, draft() as Exclude<AnySettingValue, null>)
          : await settings.reset(id),
      );
    } finally {
      setBusy(false);
    }
  }

  return {
    saved,
    draft,
    busy,
    error,
    /** True while the device refused the stored value on the last read: the form shows the default. */
    storedRefused: refused,
    /** The control edits the draft through this. */
    edit(value: AnySettingValue) {
      setEdited(true);
      setDraft(value);
    },
    canSave: () => !busy() && !!saved() && edited() && (saved()!.unset || draft() !== saved()!.value),
    canReset: () => !busy() && !!saved() && !saved()!.unset,
    /** True while the field holds something of the user's: the device's value must not replace it. */
    editing: () => busy() || (edited() && (!saved() || draft() !== saved()!.value)),
    /** Drops the draft, so that the device's value may replace it. */
    discard() {
      setEdited(false);
      setError('');
    },
    read,
    save: () => change('save'),
    reset: () => change('reset'),
  };
}

export type SettingFieldModel = ReturnType<typeof createSettingFieldModel>;
