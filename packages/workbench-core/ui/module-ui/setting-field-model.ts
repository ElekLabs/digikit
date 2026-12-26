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
  /** The revision of this value: what a change of the field is checked against. */
  revision: number | undefined;
}

/** The state of one generic form field: the saved value, the draft the control edits and the requests that move them. A control only renders it. */
export function createSettingFieldModel(setting: Setting, settings: DynamicSettings) {
  const [saved, setSaved] = createSignal<FieldSaved>();
  const [draft, setDraft] = createSignal<AnySettingValue>(defaultValue(setting));
  const [edited, setEdited] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  // what went wrong with the user's last change, and with the last read: a good read answers only the second
  const [changeError, setChangeError] = createSignal('');
  const [readError, setReadError] = createSignal('');
  const error = () => changeError() || readError();
  const [refused, setRefused] = createSignal(false);

  /** Takes a stored value as the device answered it: a read's (the field is not being edited) or a change's. */
  function show(next: Extract<SettingResult<AnySettingValue>, { ok: true }>) {
    setRefused(false);
    setSaved({ value: next.value, unset: next.unset, revision: next.revision });
    setDraft(next.value ?? defaultValue(setting));
    setEdited(false);
  }

  /** A read of the field: a stored value the device refuses shows as the default. */
  function read(next: SettingResult<AnySettingValue>) {
    setReadError('');
    if (next.ok) return show(next);
    if (next.error.code !== 'invalid-stored') return void setReadError(next.error.message);
    setRefused(true);
    setSaved({ value: defaultValue(setting), unset: true, revision: next.error.revision });
    setDraft(defaultValue(setting));
    setEdited(false);
  }

  async function change(action: 'save' | 'reset') {
    setBusy(true);
    setChangeError('');
    try {
      const id = setting.id;
      const seen = saved()?.revision;
      const result =
        action === 'save'
          ? await settings.put(id, draft() as Exclude<AnySettingValue, null>, seen)
          : await settings.reset(id, seen);
      if (!result.ok) return void setChangeError(result.error.message);
      setReadError('');
      show(result);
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
      setChangeError('');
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
      setChangeError('');
      setReadError('');
    },
    read,
    save: () => change('save'),
    reset: () => change('reset'),
  };
}

export type SettingFieldModel = ReturnType<typeof createSettingFieldModel>;
