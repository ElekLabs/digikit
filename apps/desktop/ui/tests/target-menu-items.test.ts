import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { expect, test, vi } from 'vitest';
import { targetMenuItems, type TargetMenuState } from '../src/target-menu-items';

const state: TargetMenuState = {
  current: { kind: 'midi', port: 'A' },
  emulator: true,
  ports: ['A', 'B'],
  labels: { A: 'MIDI: A', B: 'MIDI: B' },
  emulatorDetail: 'Model A 1.12',
  setUp: { visible: false, enabled: false },
};
const actions = () => ({ pick: vi.fn(), setUpEmulator: vi.fn(), rescan: vi.fn() });
const find = (items: MenuItem[], label: string) => items.find((i) => 'label' in i && i.label === label);

test('the Emulator entry switches to the emulator, or sets it up when the workspace has none', () => {
  const a = actions();
  const entry = find(targetMenuItems(state, a), 'Emulator');
  if (entry?.kind !== 'check') throw new Error('no entry');
  entry.toggle();
  expect(a.pick).toHaveBeenCalledWith({ kind: 'emulator' });

  const none = targetMenuItems({ ...state, setUp: { visible: true, enabled: true } }, a);
  expect(find(none, 'Emulator')).toBeUndefined();
  const setUp = find(none, 'Set Up Emulator…');
  if (setUp?.kind !== 'action') throw new Error('no entry');
  setUp.run();
  expect(a.setUpEmulator).toHaveBeenCalled();
});

test('Set Up Emulator is disabled when the workspace cannot act on it', () => {
  const items = targetMenuItems(
    {
      ...state,
      setUp: { visible: true, enabled: false, reason: 'Wait for Uploading to finish', holder: 'Uploading' },
    },
    actions(),
  );
  const setUp = find(items, 'Set Up Emulator…');
  expect(setUp).toMatchObject({ disabled: true, title: 'Wait for Uploading to finish' });
  expect(items[0]).toEqual({ kind: 'info', label: 'Uploading…' });
});

test('the device in use shows what the workspace saw last, and a model warning is listed', () => {
  const items = targetMenuItems(
    { ...state, hardwareDetail: 'OS 1.12 · Runtime 0.5.2', warning: 'Workspace is for Model B.' },
    actions(),
  );
  expect(find(items, 'MIDI: A')).toMatchObject({ checked: true, detail: 'OS 1.12 · Runtime 0.5.2' });
  expect(find(items, 'MIDI: B')).toMatchObject({ checked: false, detail: undefined });
  expect(find(items, 'Workspace is for Model B.')).toMatchObject({ kind: 'info' });
});
