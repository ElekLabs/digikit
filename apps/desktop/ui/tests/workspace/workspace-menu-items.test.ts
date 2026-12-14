import { expect, test, vi } from 'vitest';
import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { createCommandRouter } from '../../src/commands/command-router';
import { renameAction } from '../../src/commands/rename-action';
import type { Command } from '../../src/session/command';
import { explain } from '../../src/session/planner';
import type { SessionFacts } from '../../src/session/session-state';
import { documentFacts, facts, savedDoc, situations as s } from '../fixtures/session-facts';
import {
  workspaceMenuHeader,
  workspaceMenuItems,
  type WorkspaceMenuActions,
  type WorkspaceMenuState,
} from '../../src/workspace/workspace-menu-items';
import { EMULATOR_JOB, LIBRARY_JOB } from '../../src/session/resources';

/** The menu state of the session as the planner sees it: every row's visibility, enabled state and reason are `explain` of these facts. */
const menu = (session: SessionFacts, patch: Partial<WorkspaceMenuState> = {}): WorkspaceMenuState => {
  const planner = { explain: (command: Command) => explain(session, command), submit: async () => ({}) };
  return {
    platform: 'windows',
    explain: planner.explain,
    command: createCommandRouter({
      session: planner,
      owners: { rename: renameAction(planner, () => {}) },
      announce: () => {},
    }).state,
    name: 'Demo',
    empty: false,
    saved: {
      device: 'dev1',
      target: 'emulator',
      firmwarePath: '/fw/dev1_1.12.syx',
      hasCheckpoint: true,
    },
    edited: false,
    watching: true,
    recent: [],
    ...patch,
  };
};
// the app always has a workspace open: a fresh start has the empty one (no device, no target, no emulator section)
const empty = menu(s.emptySlot(), {
  name: 'Untitled Workspace',
  empty: true,
  saved: { target: 'emulator', firmwarePath: '', hasCheckpoint: false },
});
const saved = menu(s.saved());
const running = menu(s.savedRunning());
const held = menu(s.savedHeld());
/** The emulator is the selected target but the workspace has no emulator section. */
const bench = facts({ document: documentFacts({ doc: savedDoc({ emulator: undefined }) }) });
/** A device is the selected target. */
const onDevice = (session: SessionFacts) => facts({ ...session, appTarget: { kind: 'midi', port: 'USB' } });
const actions = (): WorkspaceMenuActions => ({
  run: vi.fn(),
  revert: vi.fn(),
  start: vi.fn(),
  toggleWatching: vi.fn(),
  changeFirmware: vi.fn(),
  revealFirmware: vi.fn(),
  replaceCard: vi.fn(),
  exportCard: vi.fn(),
  revealCard: vi.fn(),
});
const find = (items: MenuItem[], label: string) => items.find((i) => 'label' in i && i.label === label);

test('the empty workspace has every command enabled, with platform shortcuts, and no device text', () => {
  const items = workspaceMenuItems(empty, actions());
  expect(find(items, 'New Workspace…')).toMatchObject({ disabled: false, shortcut: 'Ctrl+N' });
  expect(find(items, 'Save As…')).toMatchObject({ shortcut: 'Ctrl+Shift+S' });
  expect(find(items, 'Rename…')).toMatchObject({ disabled: false });
  expect(find(items, 'Close Workspace')).toMatchObject({ disabled: false, shortcut: undefined });
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(items, 'Open Recent')).toMatchObject({ items: [{ kind: 'info', label: 'No recent workspaces' }] });
  expect(workspaceMenuHeader(empty).summary).toBe('Empty');
});

test('a saved workspace that is not mounted offers Start Emulator; a mounted one offers Revert', () => {
  const idle = workspaceMenuItems(saved, actions());
  expect(idle[0]).toMatchObject({ label: 'Start Emulator' });
  expect(find(idle, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(idle, 'Rename…')).toMatchObject({ disabled: false });
  expect(find(idle, 'Firmware')).toMatchObject({ detail: 'dev1_1.12.syx' });

  const mounted = workspaceMenuItems({ ...running, edited: true }, actions());
  expect(find(mounted, 'Start Emulator')).toBeUndefined();
  expect(find(mounted, 'Revert to Checkpoint')).toMatchObject({ kind: 'action' });
  expect(workspaceMenuHeader({ ...saved, edited: true })).toEqual({
    name: 'Demo',
    edited: true,
    summary: 'DEV1 · Emulator · Checkpoint',
  });
});

test('a holder greys every user command with a tooltip and no description, names itself once over the rows, and a recent workspace and the reload check run their actions', () => {
  const a = actions();
  const busy = workspaceMenuItems({ ...held, recent: [{ name: 'Old', root: '/o', device: 'dev2' }] }, a);
  expect(find(busy, 'Save')).toMatchObject({
    disabled: true,
    detail: undefined,
    title: 'Wait for Uploading to finish',
  });
  expect(find(busy, 'Start Emulator')).toMatchObject({ disabled: true, title: 'Wait for Uploading to finish' });
  expect(busy.filter((i) => i.kind === 'info')).toEqual([{ kind: 'info', label: 'Uploading…' }]);
  expect(busy[0]).toEqual({ kind: 'info', label: 'Uploading…' });
  const recentRows = find(busy, 'Open Recent');
  expect(recentRows?.kind === 'submenu' && recentRows.items[0]).toMatchObject({ disabled: true });

  const items = workspaceMenuItems({ ...saved, recent: [{ name: 'Old', root: '/o', device: 'dev2' }] }, a);
  const recent = find(items, 'Open Recent');
  if (recent?.kind !== 'submenu') throw new Error('no submenu');
  expect(recent.items[0]).toMatchObject({ label: 'Old', shortcut: 'DEV2' });
  if (recent.items[0]?.kind === 'action') recent.items[0].run();
  expect(a.run).toHaveBeenCalledWith('open', '/o');
  const firmware = find(items, 'Firmware');
  if (firmware?.kind !== 'submenu') throw new Error('no submenu');
  expect(firmware.items[0]).toMatchObject({ kind: 'check', label: 'Reload on Change', checked: true });
});

test('a device target hides the emulator-only items and keeps the rest', () => {
  const items = workspaceMenuItems(menu(onDevice(s.saved()), { edited: true }), actions());
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Revert to Checkpoint')).toBeUndefined();
  expect(find(items, 'Firmware')).toBeUndefined();
  for (const label of ['New Workspace…', 'Open…', 'Open Recent', 'Save', 'Save As…', 'Rename…', 'Close Workspace'])
    expect(find(items, label), label).toBeDefined();
  const mounted = workspaceMenuItems(menu(onDevice(s.savedRunning())), actions());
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
  const benchMenu = menu(bench, { saved: { ...saved.saved!, firmwarePath: '', hasCheckpoint: false } });
  const items = workspaceMenuItems(benchMenu, actions());
  expect(find(items, 'Start Emulator')).toBeUndefined();
  expect(find(items, 'Firmware')).toBeUndefined();
  expect(
    find(workspaceMenuItems(menu(facts({ ...bench, card: 'mounted' })), actions()), 'Revert to Checkpoint'),
  ).toBeUndefined();
  expect(find(items, 'Save')).toBeDefined();
});

test('Change Firmware stays enabled while a job runs, however full the queue; Start Emulator does not', () => {
  const busy = workspaceMenuItems(held, actions());
  const firmware = find(busy, 'Firmware');
  if (firmware?.kind !== 'submenu') throw new Error('no submenu');
  expect(firmware.items.find((i) => 'label' in i && i.label === 'Change Firmware…')).toMatchObject({ disabled: false });
  expect(find(busy, 'Start Emulator')).toMatchObject({ disabled: true });
});

const submenu = (items: MenuItem[], label: string) => {
  const found = find(items, label);
  return found?.kind === 'submenu' ? found.items : undefined;
};

test('the Card submenu is for an open emulator workspace; Load Sample Folder only where the device and runtime build one', () => {
  expect(find(workspaceMenuItems(empty, actions()), 'Card')).toBeUndefined();
  // a hardware-only workspace has no card
  expect(find(workspaceMenuItems(menu(bench), actions()), 'Card')).toBeUndefined();
  expect(find(workspaceMenuItems(menu(onDevice(s.saved())), actions()), 'Card')).toBeUndefined();

  const without = submenu(workspaceMenuItems(saved, actions()), 'Card')!;
  expect(without.map((i) => 'label' in i && i.label)).toEqual([
    'Replace with Card Image…',
    false,
    'Export Card Image…',
    'Show Card in Explorer',
  ]);
  const withFolder = submenu(workspaceMenuItems({ ...saved, canLoadSampleFolder: true }, actions()), 'Card')!;
  expect(find(withFolder, 'Load Sample Folder…')).toMatchObject({
    detail: 'New card from a folder of WAV files. File N plays on track N.',
  });
});

test('the Card items run their actions and the file manager word follows the platform', () => {
  const a = actions();
  const items = submenu(workspaceMenuItems({ ...saved, platform: 'macos', canLoadSampleFolder: true }, a), 'Card')!;
  for (const label of [
    'Replace with Card Image…',
    'Load Sample Folder…',
    'Export Card Image…',
    'Show Card in Finder',
  ]) {
    const item = find(items, label);
    expect(item?.kind === 'action' && item.disabled, label).toBeFalsy();
    if (item?.kind === 'action') item.run();
  }
  expect(a.replaceCard).toHaveBeenNthCalledWith(1, 'image');
  expect(a.replaceCard).toHaveBeenNthCalledWith(2, 'folder');
  expect(a.exportCard).toHaveBeenCalledOnce();
  expect(a.revealCard).toHaveBeenCalledOnce();
});

test('Save and Save As are enabled whenever no job holds the workspace, empty or not', () => {
  for (const state of [empty, saved]) {
    expect(find(workspaceMenuItems(state, actions()), 'Save')).toMatchObject({ disabled: false });
    expect(find(workspaceMenuItems(state, actions()), 'Save As…')).toMatchObject({ disabled: false });
  }
  const heldEmpty = menu(
    facts({ ...s.emptySlot(), holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }] }),
  );
  expect(find(workspaceMenuItems(heldEmpty, actions()), 'Save')).toMatchObject({ disabled: true });
});

test('a Load Sample Folder row that is grey keeps its description and gives the reason as a tooltip', () => {
  const items = submenu(workspaceMenuItems({ ...held, canLoadSampleFolder: true }, actions()), 'Card')!;
  expect(find(items, 'Load Sample Folder…')).toMatchObject({
    disabled: true,
    detail: 'New card from a folder of WAV files. File N plays on track N.',
    title: 'Wait for Uploading to finish',
  });
});

test('an emulator job greys the emulator rows and the note names it; the workspace rows stay enabled', () => {
  const loading = menu(
    facts({ ...s.savedRunning(), holds: [{ label: 'Loading Fw.syx', cancellable: true, claims: EMULATOR_JOB }] }),
  );
  const items = workspaceMenuItems(loading, actions());
  expect(items[0]).toEqual({ kind: 'info', label: 'Loading Fw.syx…' });
  for (const label of ['New Workspace…', 'Open…', 'Save', 'Save As…', 'Rename…', 'Close Workspace'])
    expect(find(items, label), label).toMatchObject({ disabled: false, title: undefined });
  const card = submenu(items, 'Card')!;
  expect(find(card, 'Replace with Card Image…')).toMatchObject({
    disabled: true,
    title: 'Wait for Loading Fw.syx to finish',
  });
  expect(workspaceMenuItems(saved, actions()).some((i) => i.kind === 'info')).toBe(false);
});
