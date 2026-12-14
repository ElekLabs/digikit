import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { expect, test, vi } from 'vitest';
import { targetMenuItems, type TargetMenuState } from '../../src/target/target-menu-items';

const state: TargetMenuState = {
  current: { kind: 'midi', port: 'A' },
  emulator: true,
  ports: ['A', 'B'],
  labels: { A: 'MIDI: A', B: 'MIDI: B' },
  emulatorDetail: 'Model A 1.12',
  emulatorLifecycle: 'running',
  pick: () => ({ visible: true, enabled: true }),
  stop: { visible: true, enabled: true },
  setUp: { visible: false, enabled: false },
};
const actions = () => ({ pick: vi.fn(), stopEmulator: vi.fn(), setUpEmulator: vi.fn(), rescan: vi.fn() });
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

test('the Emulator row says where the emulator is in its own life, whichever target is selected', () => {
  const detail = (emulatorLifecycle: TargetMenuState['emulatorLifecycle']) =>
    find(targetMenuItems({ ...state, emulatorLifecycle }, actions()), 'Emulator');
  expect(detail('starting')).toMatchObject({ detail: 'Starting… · Model A 1.12' });
  expect(detail('running')).toMatchObject({ detail: 'Running · Model A 1.12' });
  expect(detail('stopped')).toMatchObject({ detail: 'Stopped · Model A 1.12' });
});

test('Stop Emulator runs the command; it is grey with the reason where the planner refuses it, and absent where the workspace has no emulator', () => {
  const a = actions();
  const stop = find(targetMenuItems(state, a), 'Stop Emulator');
  if (stop?.kind !== 'action') throw new Error('no entry');
  stop.run();
  expect(a.stopEmulator).toHaveBeenCalled();
  const stopped = { visible: true, enabled: false, reason: 'The emulator is not running.' };
  expect(find(targetMenuItems({ ...state, stop: stopped }, a), 'Stop Emulator')).toMatchObject({
    disabled: true,
    title: 'The emulator is not running.',
  });
  expect(
    find(targetMenuItems({ ...state, stop: { visible: false, enabled: false } }, a), 'Stop Emulator'),
  ).toBeUndefined();
});

test('a pick that waits is grey on its row and says what it waits for', () => {
  const waiting = { visible: true, enabled: false, reason: 'Wait for Opening workspace to finish' };
  const items = targetMenuItems({ ...state, pick: () => waiting }, actions());
  for (const label of ['Emulator', 'MIDI: B']) {
    expect(find(items, label)).toMatchObject({
      disabled: true,
      title: waiting.reason,
      detail: waiting.reason,
    });
  }
});
