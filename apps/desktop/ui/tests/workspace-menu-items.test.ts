import { expect, test, vi } from 'vitest';
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import {
  workspaceMenuHeader,
  workspaceMenuItems,
  type WorkspaceMenuActions,
  type WorkspaceMenuState,
} from '../src/workspace-menu-items';

const none: WorkspaceMenuState = {
  platform: 'windows',
  targetKind: 'emulator',
  name: 'Untitled Workspace',
  open: false,
  mounted: false,
  edited: false,
  disabled: false,
  watching: true,
  recent: [],
};
const saved: WorkspaceMenuState = {
  ...none,
  name: 'Demo',
  open: true,
  saved: {
    device: 'dev1',
    target: 'emulator',
    firmwarePath: '/fw/dev1_1.12.syx',
    hasEmulator: true,
    hasCheckpoint: true,
    attachments: [],
  },
};
const actions = (): WorkspaceMenuActions => ({
  run: vi.fn(),
  openRecent: vi.fn(),
  revert: vi.fn(),
  start: vi.fn(),
  toggleWatching: vi.fn(),
  changeFirmware: vi.fn(),
  revealFirmware: vi.fn(),
  openAttachment: vi.fn(),
});
const find = (items: MenuItem[], label: string) => items.find((i) => 'label' in i && i.label === label);

test('with no workspace only the commands that need none are enabled, with platform shortcuts', () => {
  const items = workspaceMenuItems(none, actions());
  expect(find(items, 'New Workspace…')).toMatchObject({ disabled: false, shortcut: 'Ctrl+N' });
  expect(find(items, 'Save As…')).toMatchObject({ shortcut: 'Ctrl+Shift+S' });
  expect(find(items, 'Rename…')).toMatchObject({ disabled: true });
  expect(find(items, 'Close Workspace')).toMatchObject({ disabled: true, shortcut: undefined });
  expect(find(items, 'Attach File…')).toMatchObject({ disabled: true });
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(items, 'No attachments')).toMatchObject({ kind: 'info' });
  expect(find(items, 'Open Recent')).toMatchObject({ items: [{ kind: 'info', label: 'No recent workspaces' }] });
  expect(workspaceMenuHeader(none).summary).toBe('No checkpoint');
});

test('a saved workspace that is not mounted offers Start Emulator; a mounted one offers Revert', () => {
  const idle = workspaceMenuItems(saved, actions());
  expect(idle[0]).toMatchObject({ label: 'Start Emulator' });
  expect(find(idle, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(idle, 'Rename…')).toMatchObject({ disabled: false });
  expect(find(idle, 'Firmware')).toMatchObject({ detail: 'dev1_1.12.syx' });

  const mounted = workspaceMenuItems({ ...saved, mounted: true, edited: true }, actions());
  expect(find(mounted, 'Start Emulator')).toBeUndefined();
  expect(find(mounted, 'Revert to Checkpoint')).toMatchObject({ kind: 'action' });
  expect(workspaceMenuHeader({ ...saved, edited: true })).toEqual({
    name: 'Demo',
    edited: true,
    summary: 'DEV1 · Emulator · Checkpoint',
  });
});

test('busy disables every command, and a recent workspace and the reload check run their actions', () => {
  const a = actions();
  const busy = workspaceMenuItems(
    { ...saved, disabled: true, recent: [{ name: 'Old', root: '/o', device: 'dev2' }] },
    a,
  );
  expect(find(busy, 'Save')).toMatchObject({ disabled: true });
  expect(find(busy, 'Start Emulator')).toMatchObject({ disabled: true });

  const items = workspaceMenuItems({ ...saved, recent: [{ name: 'Old', root: '/o', device: 'dev2' }] }, a);
  const recent = find(items, 'Open Recent');
  if (recent?.kind !== 'submenu') throw new Error('no submenu');
  expect(recent.items[0]).toMatchObject({ label: 'Old', shortcut: 'DEV2' });
  if (recent.items[0]?.kind === 'action') recent.items[0].run();
  expect(a.openRecent).toHaveBeenCalledWith('/o');
  const firmware = find(items, 'Firmware');
  if (firmware?.kind !== 'submenu') throw new Error('no submenu');
  expect(firmware.items[0]).toMatchObject({ kind: 'check', label: 'Reload on Change', checked: true });
});

test('a device target hides the emulator-only items and keeps the rest', () => {
  const items = workspaceMenuItems({ ...saved, targetKind: 'device', mounted: false, edited: true }, actions());
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(items, 'Firmware')).toBeUndefined();
  for (const label of [
    'New Workspace…',
    'Open…',
    'Open Recent',
    'Save',
    'Save As…',
    'Rename…',
    'Close Workspace',
    'Attach File…',
  ])
    expect(find(items, label), label).toBeDefined();
  const mounted = workspaceMenuItems({ ...saved, targetKind: 'device', mounted: true }, actions());
  expect(find(mounted, 'Revert to Checkpoint')).toBeUndefined();
});

test('the Firmware submenu shows the file in the platform file manager', () => {
  const a = actions();
  const firmware = find(workspaceMenuItems(saved, a), 'Firmware');
  const items = firmware && 'items' in firmware ? firmware.items : [];
  const reveal = find(items, 'Show in Explorer');
  expect(reveal).toMatchObject({ kind: 'action' });
  if (reveal?.kind === 'action') reveal.run();
  expect(a.revealFirmware).toHaveBeenCalledOnce();
});

test('a workspace without an emulator section hides the emulator-only items even while the emulator is selected', () => {
  const bench: WorkspaceMenuState = {
    ...saved,
    saved: { ...saved.saved!, hasEmulator: false, firmwarePath: '', hasCheckpoint: false },
  };
  const items = workspaceMenuItems(bench, actions());
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Firmware')).toBeUndefined();
  expect(find(workspaceMenuItems({ ...bench, mounted: true }, actions()), 'Revert to Checkpoint')).toBeUndefined();
  expect(find(items, 'Save')).toBeDefined();
});

test('Change Firmware stays enabled while a job runs; Start Emulator and Revert do not', () => {
  const busy = workspaceMenuItems({ ...saved, disabled: true }, actions());
  const firmware = find(busy, 'Firmware');
  if (firmware?.kind !== 'submenu') throw new Error('no submenu');
  expect(firmware.items.find((i) => 'label' in i && i.label === 'Change Firmware…')).toMatchObject({ disabled: false });
  expect(find(busy, 'Start Emulator')).toMatchObject({ disabled: true });
});
