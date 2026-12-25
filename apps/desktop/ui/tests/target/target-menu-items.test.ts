import type { MenuItem } from '@digi/workbench-core/ui/menu/menu-item.ts';
import { expect, test, vi } from 'vitest';
import { createCommandRouter } from '../../src/commands/command-router';
import type { Command } from '../../src/session/command';
import { explain } from '../../src/session/planner';
import { EMULATOR_JOB, SWITCHING, targetJob } from '../../src/session/resources';
import type { SessionFacts } from '../../src/session/session-state';
import { dotState, isStopped, targetMenuItems, type TargetMenuState } from '../../src/target/target-menu-items';
import { documentFacts, facts, savedDoc, situations as s } from '../fixtures/session-facts';

const hidden = { visible: false, enabled: false };

const state: TargetMenuState = {
  current: { kind: 'midi', port: 'A' },
  emulator: true,
  ports: ['A', 'B'],
  labels: { A: 'MIDI: A', B: 'MIDI: B' },
  emulatorDetail: 'Model A 1.12',
  emulatorLifecycle: 'running',
  cardHeld: false,
  pick: () => ({ visible: true, enabled: true }),
  start: hidden,
  stop: { visible: true, enabled: true },
  setUp: hidden,
  explain: () => hidden,
  platform: 'windows',
  watching: true,
};
const actions = () => ({
  pick: vi.fn(),
  startEmulator: vi.fn(),
  stopEmulator: vi.fn(),
  setUpEmulator: vi.fn(),
  toggleWatching: vi.fn(),
  changeFirmware: vi.fn(),
  revealFirmware: vi.fn(),
  replaceCard: vi.fn(),
  exportCard: vi.fn(),
  revealCard: vi.fn(),
  rescan: vi.fn(),
});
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

test('the dot is grey for a selected emulator that is only stopped, and red for any other lost target', () => {
  expect(dotState('disconnected', 'emulator', isStopped('stopped', false))).toBe('stopped');
  // running without a runtime reads as offline, but it is not stopped
  expect(dotState('disconnected', 'emulator', isStopped('running', false))).toBe('disconnected');
  // a failed boot that still holds its card
  expect(dotState('disconnected', 'emulator', isStopped('stopped', true))).toBe('disconnected');
  expect(dotState('disconnected', 'midi', true)).toBe('disconnected');
  // the connection changes only at its next check
  expect(dotState('connected', 'emulator', true)).toBe('stopped');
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

/** The menu state of the session as the planner sees it: the emulator's rows are `explain` of these facts. */
const menu = (session: SessionFacts, patch: Partial<TargetMenuState> = {}): TargetMenuState => {
  const planner = { explain: (command: Command) => explain(session, command), submit: async () => ({}) };
  const router = createCommandRouter({ session: planner, owners: {}, say: () => {} });
  const command = (id: 'start-emulator' | 'stop-emulator') => {
    const { visible = false, ...rest } = router.state(id);
    return { visible, ...rest };
  };
  return {
    ...state,
    current: session.appTarget,
    emulatorLifecycle: session.targets.emulator.lifecycle,
    cardHeld: session.targets.emulator.active,
    start: command('start-emulator'),
    stop: command('stop-emulator'),
    explain: planner.explain,
    pick: (target) => planner.explain({ kind: 'selectTarget', target }),
    firmwarePath: '/fw/dev1_1.12.syx',
    ...patch,
  };
};
const onDevice = (session: SessionFacts) => facts({ ...session, appTarget: { kind: 'midi', port: 'USB' } });
/** The emulator is the selected target but the workspace has no emulator section. */
const bench = facts({ document: documentFacts({ doc: savedDoc({ emulator: undefined }) }) });
const slot = (items: MenuItem[]) =>
  items.flatMap((i) => ('label' in i && /^(Start|Stop) Emulator$/.test(i.label) ? [i.label] : []));
const submenu = (items: MenuItem[], label: string) => {
  const found = find(items, label);
  return found?.kind === 'submenu' ? found.items : undefined;
};

test('one row starts a stopped emulator and stops a running one; a selected device offers only the stop', () => {
  const a = actions();
  const stopped = targetMenuItems(menu(s.saved()), a);
  expect(slot(stopped)).toEqual(['Start Emulator']);
  const start = find(stopped, 'Start Emulator');
  if (start?.kind !== 'action') throw new Error('no entry');
  start.run();
  expect(a.startEmulator).toHaveBeenCalledOnce();

  expect(slot(targetMenuItems(menu(s.savedRunning()), a))).toEqual(['Stop Emulator']);
  expect(slot(targetMenuItems(menu(onDevice(s.savedRunning())), a))).toEqual(['Stop Emulator']);
  expect(slot(targetMenuItems(menu(onDevice(s.saved())), a))).toEqual([]);
});

test('a job greys Start Emulator and the note names it; Change Firmware stays enabled', () => {
  const items = targetMenuItems(menu(s.savedHeld()), actions());
  expect(slot(items)).toEqual(['Start Emulator']);
  expect(find(items, 'Start Emulator')).toMatchObject({ disabled: true, title: 'Wait for Uploading to finish' });
  expect(items[0]).toEqual({ kind: 'info', label: 'Uploading…' });
  expect(find(submenu(items, 'Firmware')!, 'Change Firmware…')).toMatchObject({ disabled: false });
});

test('an emulator job greys the Card rows and the note names it', () => {
  const loading = facts({
    ...s.savedRunning(),
    holds: [{ label: 'Loading Fw.syx', cancellable: true, claims: EMULATOR_JOB }],
  });
  const items = targetMenuItems(menu(loading), actions());
  expect(items[0]).toEqual({ kind: 'info', label: 'Loading Fw.syx…' });
  expect(find(submenu(items, 'Card')!, 'Replace with Card Image…')).toMatchObject({
    disabled: true,
    title: 'Wait for Loading Fw.syx to finish',
  });
});

test('a job on the target or a switch greys what changes the target, with the note; Change Firmware stays enabled', () => {
  const cases = [
    { label: 'Uploading', claims: targetJob('emulator') },
    { label: 'the running job', claims: SWITCHING },
  ];
  for (const hold of cases) {
    for (const [session, entry] of [
      [s.saved(), 'Start Emulator'],
      [s.savedRunning(), 'Stop Emulator'],
    ] as const) {
      const held = facts({ ...session, holds: [{ ...hold, cancellable: false }] });
      // a switch is no job on the target: the button is locked then
      const targetJobLabel = hold.label === 'Uploading' ? hold.label : undefined;
      const items = targetMenuItems(menu(held, { targetJob: targetJobLabel }), actions());
      expect(items[0]).toEqual({ kind: 'info', label: `${hold.label}…` });
      const rescan = targetJobLabel ? ['Rescan Devices'] : [];
      for (const label of ['Emulator', entry, 'MIDI: A', 'MIDI: B', ...rescan])
        expect(find(items, label), label).toMatchObject({ disabled: true });
      const firmware = submenu(items, 'Firmware')!;
      expect(find(firmware, 'Change Firmware…')).toMatchObject({ disabled: false });
      expect(find(firmware, 'Show in Explorer')).toMatchObject({ disabled: true });
      expect(find(submenu(items, 'Card')!, 'Replace with Card Image…')).toMatchObject({ disabled: true });
    }
  }
  const noSection = facts({ ...bench, holds: [{ ...cases[0]!, cancellable: false }] });
  const setUp = explain(noSection, { kind: 'setUpEmulator' });
  const unset = targetMenuItems(menu(noSection, { setUp }), actions());
  expect(find(unset, 'Set Up Emulator…')).toMatchObject({ disabled: true });
});

test("the session's own identify job greys Rescan with its note; a pick still queues", () => {
  const items = targetMenuItems(menu(s.saved(), { targetJob: 'Selecting target' }), actions());
  expect(items[0]).toEqual({ kind: 'info', label: 'Selecting target…' });
  expect(find(items, 'Rescan Devices')).toMatchObject({
    disabled: true,
    title: 'Wait for Selecting target to finish',
  });
  expect(find(items, 'MIDI: B')).toMatchObject({ disabled: false });
});

test('a held card keeps a greyed Stop Emulator under an upload while a device is selected', () => {
  const held = onDevice(
    facts({ ...s.savedRunning(), holds: [{ label: 'Uploading', cancellable: false, claims: targetJob('device') }] }),
  );
  // a failed boot: the card is held, and no emulator runs
  const items = targetMenuItems(menu(held, { emulatorLifecycle: 'stopped', cardHeld: true }), actions());
  expect(slot(items)).toEqual(['Stop Emulator']);
  expect(find(items, 'Stop Emulator')).toMatchObject({ disabled: true });
  expect(items[0]).toEqual({ kind: 'info', label: 'Uploading…' });
});

test('Firmware and Card are for the selected emulator of a workspace that has one', () => {
  for (const session of [s.emptySlot(), bench, onDevice(s.saved()), onDevice(s.savedRunning())]) {
    const items = targetMenuItems(menu(session), actions());
    expect(find(items, 'Firmware')).toBeUndefined();
    expect(find(items, 'Card')).toBeUndefined();
  }
  expect(find(targetMenuItems(menu(s.saved()), actions()), 'Firmware')).toMatchObject({ detail: 'dev1_1.12.syx' });
});

test('the Firmware submenu has the reload check and shows the file in the platform file manager', () => {
  const a = actions();
  const items = submenu(targetMenuItems(menu(s.saved()), a), 'Firmware')!;
  expect(items[0]).toMatchObject({ kind: 'check', label: 'Reload on Change', checked: true });
  const reveal = find(items, 'Show in Explorer');
  expect(reveal).toMatchObject({ kind: 'action' });
  if (reveal?.kind === 'action') reveal.run();
  expect(a.revealFirmware).toHaveBeenCalledOnce();
});

test('Load Sample Folder is offered only where the device and runtime build one', () => {
  const without = submenu(targetMenuItems(menu(s.saved()), actions()), 'Card')!;
  expect(without.map((i) => 'label' in i && i.label)).toEqual([
    'Replace with Card Image…',
    false,
    'Export Card Image…',
    'Show Card in Explorer',
  ]);
  const withFolder = submenu(targetMenuItems(menu(s.saved(), { canLoadSampleFolder: true }), actions()), 'Card')!;
  expect(find(withFolder, 'Load Sample Folder…')).toMatchObject({
    detail: 'New card from a folder of WAV files. File N plays on track N.',
  });
});

test('the Card items run their actions and the file manager word follows the platform', () => {
  const a = actions();
  const state = menu(s.saved(), { platform: 'macos', canLoadSampleFolder: true });
  const items = submenu(targetMenuItems(state, a), 'Card')!;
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

test('a Load Sample Folder row that is grey keeps its description and gives the reason as a tooltip', () => {
  const items = targetMenuItems(menu(s.savedHeld(), { canLoadSampleFolder: true }), actions());
  expect(find(submenu(items, 'Card')!, 'Load Sample Folder…')).toMatchObject({
    disabled: true,
    detail: 'New card from a folder of WAV files. File N plays on track N.',
    title: 'Wait for Uploading to finish',
  });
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
