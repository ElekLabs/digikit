import { createRoot } from 'solid-js';
import { describe, expect, it } from 'vitest';
import {
  createMemoryModuleChannel,
  createModuleClient,
  type DynamicSettings,
  type Setting,
  type SettingsSchema,
} from '@digi/module-ui';
import { createSettingFieldModel } from '../ui/module-ui/setting-field-model.ts';

const schema = {
  module: 'test/form',
  name: 'Form',
  version: 2,
  settings: [
    { id: 'name', label: 'Name', kind: 'text', apply: 'immediate', maxBytes: 8 },
    {
      id: 'gain',
      label: 'Gain',
      kind: 'integer',
      apply: 'immediate',
      min: 0,
      max: 100,
      step: 1,
      decimals: 2,
      unit: 'dB',
      default: 50,
    },
    { id: 'on', label: 'On', kind: 'boolean', apply: 'immediate', default: true },
    {
      id: 'mode',
      label: 'Mode',
      kind: 'choice',
      apply: 'immediate',
      choices: ['Off', 'Soft', 'Hard'],
      default: 'Soft',
    },
  ],
} as const satisfies SettingsSchema;

function form(
  id: (typeof schema.settings)[number]['id'],
  options: Parameters<typeof createMemoryModuleChannel>[1] = {},
) {
  const { channel } = createMemoryModuleChannel(schema, options);
  const settings = createModuleClient(channel).settings(schema);
  return field(
    schema.settings.find((s) => s.id === id)!,
    settings,
  );
}

/** A model with the read the form makes for it. */
function field(setting: Setting, settings: DynamicSettings) {
  const model = createRoot(() => createSettingFieldModel(setting, settings));
  return { ...model, readStored: async () => model.read(await settings.get(setting.id)) };
}

describe('a generic form field', () => {
  it('shows the schema default for an unset integer and saves a value of its own', async () => {
    const model = form('gain');
    expect(model.canSave()).toBe(false);
    await model.readStored();
    expect(model.saved()).toMatchObject({ value: 0.5, unset: true });
    expect(model.draft()).toBe(0.5);
    expect(model.canSave()).toBe(false);
    model.edit(0.75);
    expect(model.canSave()).toBe(true);
    await model.save();
    expect(model.saved()).toMatchObject({ value: 0.75, unset: false });
    expect(model.canReset()).toBe(true);
    await model.reset();
    expect(model.saved()).toMatchObject({ value: 0.5, unset: true });
    expect(model.draft()).toBe(0.5);
  });
  it('lets an unset field store its default and an unset text store the empty string once edited', async () => {
    const on = form('on');
    await on.readStored();
    on.edit(true);
    expect(on.canSave()).toBe(true);
    const name = form('name');
    await name.readStored();
    expect(name.saved()).toMatchObject({ value: null, unset: true });
    name.edit('');
    await name.save();
    expect(name.saved()).toMatchObject({ value: '', unset: false });
  });
  it('reads and saves a choice by its label and a boolean as a flag', async () => {
    const mode = form('mode');
    await mode.readStored();
    expect(mode.draft()).toBe('Soft');
    mode.edit('Hard');
    await mode.save();
    expect(mode.saved()).toMatchObject({ value: 'Hard', unset: false });
    const on = form('on');
    await on.readStored();
    on.edit(false);
    await on.save();
    expect(on.saved()).toMatchObject({ value: false, unset: false });
  });
  it('keeps a value the module refuses as an error line and the saved state', async () => {
    const model = form('gain');
    await model.readStored();
    model.edit(2);
    await model.save();
    expect(model.error()).toMatch(/0\.00 to 1\.00/);
    expect(model.saved()).toMatchObject({ value: 0.5, unset: true });
    model.discard();
    expect(model.error()).toBe('');
  });
  it('shows the default and says so when the device refuses the stored value', async () => {
    const { channel } = createMemoryModuleChannel(schema);
    const refusing = {
      ...channel,
      getSetting: async () => ({ ok: false, error: { code: 'invalid-stored', message: 'bad' } }) as const,
    };
    const settings = createModuleClient(refusing).settings(schema);
    const model = field(schema.settings[3], settings);
    await model.readStored();
    expect(model.storedRefused()).toBe(true);
    expect(model.error()).toBe('');
    expect(model.draft()).toBe('Soft');
    expect(model.saved()).toMatchObject({ value: 'Soft', unset: true });
  });
  it('keeps the error of a failed write through later reads, until the user acts or a write succeeds', async () => {
    const { channel } = createMemoryModuleChannel(schema);
    let fail = true;
    const flaky = {
      ...channel,
      resetSetting: async (id: string, revision: number) =>
        fail
          ? ({ ok: false, error: { code: 'busy', message: 'no room' } } as const)
          : channel.resetSetting(id, revision),
    };
    const model = field(schema.settings[1], createModuleClient(flaky).settings(schema));
    await model.readStored();
    model.edit(0.75);
    await model.save();
    await model.reset();
    expect(model.error()).toBe('no room');
    await model.readStored();
    expect(model.error()).toBe('no room');
    fail = false;
    await model.reset();
    expect(model.error()).toBe('');
  });

  it('checks a save against the revision of the value shown, not of a read the field never took', async () => {
    const { channel } = createMemoryModuleChannel(schema);
    const settings = createModuleClient(channel).settings(schema);
    const model = field(schema.settings[1], settings);
    await model.readStored(); // shows the default
    // another writer, and a read of it whose answer is dropped because the user began to edit
    const other = createModuleClient(channel).settings(schema);
    await other.get('gain');
    await other.put('gain', 0.25);
    await settings.get('gain');
    model.edit(0.75);
    await model.save();
    expect(model.error()).not.toBe('');
    expect(model.draft()).toBe(0.75);
    expect(await other.get('gain')).toMatchObject({ value: 0.25 });
  });
});
