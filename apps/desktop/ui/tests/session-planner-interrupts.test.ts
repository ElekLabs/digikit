// What stops, interrupts or takes the slot (docs/design/workspace-session.md, "The queue"): Stop Emulator, a leave during a boot, a new firmware
// and Quit, as planner outcomes.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { admission, explain, plan } from '../src/session/planner';
import type { SessionFacts } from '../src/session/session-state';
import { admitted, autosave, dropped, edit, save, startupBoot, wait } from './fixtures/session-admission';
import { facts, kindsOf, run, situations as s, stepsOf } from './fixtures/session-facts';
import { EMULATOR_JOB, LIBRARY_JOB } from '../src/session/resources';

describe('Stop Emulator', () => {
  const stop: Command = { kind: 'stopEmulator' };

  test('cancels a boot that runs and releases the card: it interrupts, and its plan stops the emulator', () => {
    const booting = s.booting();
    expect(admission(booting, stop)).toBe('interrupt');
    expect(explain(booting, stop)).toEqual({ visible: true, enabled: true });
    expect(stepsOf(plan(booting, stop, {})).map((step) => step.kind)).toEqual(['stop']);
  });

  test('a running card asks what the stop would lose, and goes on when nothing would be lost', () => {
    const mounted = s.savedRunning();
    expect(plan(mounted, stop, {})).toMatchObject({ kind: 'inquiry', ask: 'cardChange' });
    expect(stepsOf(plan(mounted, stop, { cardChange: null })).map((step) => step.kind)).toEqual(['stop']);
    expect(plan(mounted, stop, { cardChange: 'abc' })).toMatchObject({ kind: 'inquiry', ask: 'confirm' });
    expect(plan(mounted, stop, { cardChange: 'abc', confirm: false })).toEqual({ kind: 'refused', why: 'cancelled' });
    expect(stepsOf(plan(mounted, stop, { cardChange: 'abc', confirm: true })).map((step) => step.kind)).toEqual([
      'stop',
    ]);
  });

  test('is grey when the emulator is stopped, hidden without an emulator section, and waits for a hold that cannot stop', () => {
    expect(explain(s.saved(), stop)).toEqual({ visible: true, enabled: false, reason: 'The emulator is not running.' });
    expect(explain(s.hardwareOnly(), stop)).toEqual({ visible: false, enabled: false });
    const resetting = { label: 'Resetting the emulator', cancellable: false, claims: EMULATOR_JOB };
    expect(plan(facts({ ...s.savedRunning(), holds: [resetting] }), stop, {})).toMatchObject({
      why: 'wait',
      holder: 'Resetting the emulator',
    });
  });

  test("is enabled for an emulator that is loaded with no card (the launcher's), and for a card whose emulator is not loaded", () => {
    const launcher = facts({ ...s.saved(), emulatorLoaded: true });
    expect(launcher.targets.emulator).toMatchObject({ active: false, lifecycle: 'running' });
    expect(explain(launcher, stop)).toEqual({ visible: true, enabled: true });
    expect(stepsOf(plan(launcher, stop, {})).map((step) => step.kind)).toEqual(['stop']);
    // a mounted card whose boot failed reads stopped, and can still be let go
    const failed = facts({ ...s.saved(), card: 'mounted' });
    expect(failed.targets.emulator.lifecycle).toBe('stopped');
    expect(explain(failed, stop).enabled).toBe(true);
  });

  test('waits for a save that runs, as a leave does', () => {
    const saving = facts({ ...s.savedRunning(), state: { kind: 'open', run: run() } });
    expect(plan(saving, stop, {})).toEqual(wait('Wait for Saving workspace to finish'));
  });
});

describe('during a boot', () => {
  test.each([
    ['New', { kind: 'new' }],
    ['Open', { kind: 'open', root: '/ws' }],
    ['Close', { kind: 'close' }],
  ] as [string, Command][])('%s (a leave) interrupts it', (_name, command) => {
    expect(explain(startupBoot(), command)).toEqual({ visible: true, enabled: true });
    expect(admission(startupBoot(), command)).toBe('interrupt');
  });

  test('a leave waits for a run that is no boot, as a user command does', () => {
    expect(plan(s.afterCommit(), { kind: 'close' }, {})).toEqual(wait('Wait for Opening workspace to finish'));
  });

  test.each([
    ['Save', save],
    ['Save As', { kind: 'saveAs' } satisfies Command],
  ])('%s runs beside the boot', (_n, command) => {
    expect(admission(startupBoot(), command)).toBe('beside');
    expect(explain(startupBoot(), command)).toEqual({ visible: true, enabled: true });
  });

  test('a leave does not pre-empt the boot past a hold of the emulator that cannot stop, and waits for the side runs', () => {
    const resetting = { label: 'Resetting the emulator', cancellable: false, claims: EMULATOR_JOB };
    expect(plan(facts({ ...startupBoot(), holds: [resetting] }), { kind: 'close' }, {})).toEqual(
      wait('Wait for Resetting the emulator to finish', 'Resetting the emulator'),
    );
    // a Save writing beside the boot: a leave interrupts and waits for it in its gate, a user command waits, the autosave is dropped
    const writing = facts({ state: { kind: 'open', sides: [run()] } });
    expect(admission(writing, { kind: 'close' })).toBe('interrupt');
    expect(plan(writing, { kind: 'replaceCard', source: 'image' }, {})).toEqual(
      wait('Wait for Saving workspace to finish'),
    );
    expect(admitted(plan(writing, autosave, {}))).toMatchObject({ why: 'dropped' });
  });

  test('a pure edit runs beside it: the leave has committed', () => {
    expect(admission(startupBoot(), edit)).toBe('beside');
  });

  test('the card commands wait, with the reason', () => {
    const commands: Command[] = [
      { kind: 'reload', cold: false },
      { kind: 'reload', cold: true },
      { kind: 'rebuildModules' },
    ];
    for (const command of commands) {
      expect(plan(startupBoot(), command, {})).toEqual(wait('Wait for Starting emulator to finish'));
    }
  });
});

describe('a command that takes a new firmware', () => {
  const change: Command = { kind: 'changeFirmware' };
  const picked = { firmware: '/fw/new.syx', leave: 'discard' as const };

  test('asks its questions, then interrupts a boot that runs', () => {
    const booting = facts({ ...s.booting(), card: 'mounted' });
    expect(plan(booting, change, {}).kind).toBe('inquiry');
    expect(admitted(plan(booting, change, picked))).toBe('interrupt');
  });

  test('is never refused: it waits behind any other run, and takes the slot of one that already waits', () => {
    const saving = facts({ ...s.savedRunning(), state: { kind: 'open', run: run() } });
    expect(admitted(plan(saving, change, picked))).toBe('queue');
    const crowded = facts({ ...s.savedRunning(), state: { kind: 'open', run: run(), next: 'save' } });
    expect(admitted(plan(crowded, change, picked))).toBe('queue');
    const fromFirmware: Command = { kind: 'newFromFirmware', path: '/two.syx' };
    expect(admitted(plan(crowded, fromFirmware, { leave: 'discard' }))).toBe('queue');
  });

  test('is enabled in every state where it applies: the Firmware menu never greys it', () => {
    const crowded = facts({ ...s.savedRunning(), state: { kind: 'open', run: run(), next: 'save' } });
    for (const state of [s.booting(), crowded, s.savedHeld(), s.afterCommit()]) {
      expect(explain(state, change).enabled).toBe(true);
      expect(explain(state, { kind: 'newFromFirmware', path: '/a.syx' }).enabled).toBe(true);
    }
  });

  test('a New from firmware is admitted the same way', () => {
    const command: Command = { kind: 'newFromFirmware', path: '/two.syx' };
    expect(admitted(plan(s.booting(), command, {}))).toBe('interrupt');
  });

  test('a holder that can be stopped is interrupted, one that cannot makes it wait', () => {
    const boot = facts({ ...s.saved(), holds: [{ label: 'Loading', cancellable: true, claims: LIBRARY_JOB }] });
    expect(admitted(plan(boot, { kind: 'newFromFirmware', path: '/a.syx' }, {}))).toBe('interrupt');
    expect(admitted(plan(s.savedHeld(), { kind: 'newFromFirmware', path: '/a.syx' }, {}))).toBe('queue');
  });
});

describe('Quit', () => {
  const quit: Command = { kind: 'quit' };
  const clean = (state: SessionFacts['state']) => facts({ state });

  test('runs when idle, whatever another owner holds', () => {
    expect(admitted(plan(s.savedHeld(), quit, {}))).toBe('run');
  });

  test('interrupts a boot, and otherwise takes the slot behind the run, even a taken one', () => {
    expect(admitted(plan(s.booting(), quit, {}))).toBe('interrupt');
    expect(admitted(plan(s.afterCommit(), quit, {}))).toBe('queue');
    expect(
      admitted(plan(s.asking(), quit, {})),
      'a run that only asks has had no effect: Quit cancels it and goes',
    ).toBe('interrupt');
    expect(admitted(plan(clean({ kind: 'open', run: run(), next: 'save' }), quit, {}))).toBe('queue');
  });

  test('before the first workspace it waits for nothing the start runs', () => {
    const creating = facts({
      state: { kind: 'starting', run: run({ command: 'startup', label: 'Opening os.syx' }) },
      document: undefined,
    });
    expect(admitted(plan(creating, quit, {}))).toBe('beside');
    expect(kindsOf(plan(creating, quit, {}))).toEqual(['hostQuit']);
  });

  test('a second Quit while one runs or waits is dropped', () => {
    expect(plan(clean({ kind: 'open', run: run({ command: 'quit', label: 'Quitting' }) }), quit, {})).toEqual(
      dropped('Already quitting.'),
    );
    expect(plan(clean({ kind: 'open', run: run(), next: 'quit' }), quit, {})).toEqual(dropped('Already quitting.'));
    expect(plan(s.quitting(), quit, {})).toEqual(dropped('Already quitting.'));
  });

  test('once quitting, every other command is refused', () => {
    expect(plan(s.quitting(), save, {})).toEqual(wait('The app is quitting.'));
    expect(plan(s.quitting(), edit, {})).toEqual(wait('The app is quitting.'));
  });
});
