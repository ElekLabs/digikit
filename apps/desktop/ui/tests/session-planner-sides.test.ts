// What runs beside what, by the resources each holds (docs/design/workspace-session.md, "The queue"): a target pick holds the selection, a device
// event the device connection, a save the card, and every run in flight, the main run or one beside it, holds its resources until it ends.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { admission, explain, plan } from '../src/session/planner';
import { EMULATOR_JOB, LIBRARY_JOB, SWITCHING, targetJob } from '../src/session/resources';
import type { SessionFacts } from '../src/session/session-state';
import { admitted, dropped, running, save, wait } from './fixtures/session-admission';
import { facts, run, situations as s, stepsOf } from './fixtures/session-facts';

const pick: Command = { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } };
const emulatorPick: Command = { kind: 'selectTarget', target: { kind: 'emulator' } };
const answered = { device: { model: 'model-a' } };
/** A pick in progress beside a boot: a side run, which holds the selection. */
const picking = (over: Parameters<typeof run>[0] = {}) =>
  run({ command: 'selectTarget', label: 'Selecting target', ...over });
const besideBoot = (): SessionFacts => {
  const boot = s.booting();
  return {
    ...boot,
    state: { kind: 'open', run: (boot.state as { run: ReturnType<typeof run> }).run, sides: [picking()] },
  };
};

describe('Select Target', () => {
  test('holds the selection only: a boot, a library job and an upload to nothing selected do not hold it, and it runs beside them', () => {
    expect(admitted(plan(s.booting(), pick, answered))).toBe('beside');
    expect(
      admitted(
        plan(facts({ holds: [{ label: 'Importing', cancellable: true, claims: LIBRARY_JOB }] }), pick, answered),
      ),
    ).toBe('run');
    expect(
      admitted(plan(facts({ holds: [{ label: 'Loading', cancellable: true, claims: EMULATOR_JOB }] }), pick, answered)),
    ).toBe('run');
    expect(admitted(plan(s.saved(), pick, answered))).toBe('run');
    expect(explain(s.booting(), pick)).toEqual({ visible: true, enabled: true });
  });

  test('the target already selected is read when the pick runs: its plan changes nothing and opens no job', () => {
    for (const state of [s.booting(), s.afterCommit(), s.savedHeld()]) {
      expect(plan(state, emulatorPick, {})).toMatchObject({ kind: 'plan', job: false, steps: [] });
    }
  });

  test('a second pick during a pick runs after it, and a pick back to the target selected before still applies', () => {
    const during = besideBoot();
    expect(admission(during, pick)).toBe('after');
    expect(admission(during, emulatorPick)).toBe('after');
    expect(explain(during, emulatorPick)).toEqual({ visible: true, enabled: true });
    // it runs when the pick has ended and the app has moved to the other target: the plan is made on the state then
    const moved = facts({ appTarget: { kind: 'midi', port: 'USB' } });
    expect(plan(moved, emulatorPick, {})).toMatchObject({ kind: 'plan', job: true });
    expect(stepsOf(plan(moved, emulatorPick, {})).map((step) => step.kind)).toContain('selectTarget');
  });

  test('runs after a leave that has not committed, a save and Stop Emulator: each holds the selection', () => {
    expect(admitted(plan(s.afterCommit(), pick, answered))).toBe('after');
    expect(admitted(plan(running({ label: 'Saving workspace' }), pick, answered))).toBe('after');
    const stopping = running({ command: 'stopEmulator', label: 'Stopping emulator' });
    expect(admitted(plan(stopping, emulatorPick, {}))).toBe('after');
    expect(admitted(plan(stopping, pick, answered))).toBe('after');
  });

  test('is refused behind a job of another owner on the target, or a switch', () => {
    const upload = { label: 'Uploading', cancellable: false, claims: targetJob('device') };
    expect(plan(facts({ holds: [upload] }), pick, answered)).toEqual(wait('Wait for Uploading to finish', 'Uploading'));
    const switching = { label: 'the running job', cancellable: false, claims: SWITCHING };
    expect(plan(facts({ holds: [switching] }), pick, answered)).toMatchObject({ why: 'wait' });
  });
});

describe('a second Save', () => {
  test('joins the Save that runs, beside it, and is refused by no run of other claims', () => {
    expect(admission(running({ label: 'Saving workspace' }), save)).toBe('beside');
    expect(admission(facts({ state: { kind: 'open', sides: [run()] } }), save)).toBe('beside');
    expect(plan(running({ command: 'open', label: 'Opening workspace', leaves: true }), save, {})).toEqual(
      wait('Wait for Opening workspace to finish'),
    );
  });

  test('waits behind a background write, and a job of another owner that holds the library', () => {
    const autosaving = running({ command: 'autosave', label: 'Autosaving workspace', background: true });
    expect(admission(autosaving, save)).toBe('queue');
    expect(plan(s.savedHeld(), save, {})).toEqual(wait('Wait for Uploading to finish', 'Uploading'));
  });
});

describe('Save beside a pick', () => {
  test("waits for the pick, which writes the document's target field; it runs beside the boot alone", () => {
    expect(admission(s.booting(), save)).toBe('beside');
    expect(plan(besideBoot(), save, {})).toEqual(wait('Wait for Selecting target to finish'));
    expect(explain(besideBoot(), save)).toMatchObject({ enabled: false });
  });

  test('a command that holds nothing a run holds runs beside it, and a pure edit beside a pick', () => {
    expect(admission(besideBoot(), { kind: 'rename', name: 'X' })).toBe('beside');
    expect(admitted(plan(besideBoot(), { kind: 'autosave', why: 'tick' }, {}))).toMatchObject(
      dropped('Something else is running. The timer asks again.'),
    );
  });
});

describe('a device event', () => {
  const connected: Command = { kind: 'deviceConnected', device: 'model-a', at: '2026-12-04T10:00:00Z' };
  const onDevice = (state: SessionFacts['state']) => facts({ ...s.hardwareOnly(), state });
  const seen = { device: { model: 'model-a', os: '1.0' } };

  test('runs when idle', () => {
    expect(plan(onDevice({ kind: 'open' }), connected, {}).kind).toBe('inquiry');
    expect(admitted(plan(onDevice({ kind: 'open' }), connected, seen))).toBe('run');
  });

  test('is held by no emulator run, and kept as the latest only behind what holds the device: a leave, or an event of its own', () => {
    const boot = run({ command: 'startup', label: 'Starting emulator', booting: true, leaves: true });
    expect(admitted(plan(onDevice({ kind: 'open', run: boot }), connected, seen))).toBe('beside');
    const leaving = run({ command: 'open', label: 'Opening workspace', leaves: true });
    expect(admitted(plan(onDevice({ kind: 'open', run: leaving }), connected, seen))).toBe('latest');
    const same = run({ command: 'deviceConnected', label: 'Recording device' });
    expect(admitted(plan(onDevice({ kind: 'open', run: same }), connected, seen))).toBe('latest');
    // one beside a boot is held by the next one just the same
    expect(admitted(plan(onDevice({ kind: 'open', run: boot, sides: [same] }), connected, seen))).toBe('latest');
  });

  test('waits for a device pick in progress, and is planned after it on the device the pick selected', () => {
    // the pick's ask step: the device is not selected yet, so planned beside it the event would not apply and be lost
    const picked = facts({ ...s.hardwareOnly(), state: { kind: 'open', sides: [picking()] } });
    expect(admitted(plan(picked, connected, seen))).toBe('latest');
    expect(admitted(plan(onDevice({ kind: 'open' }), connected, seen))).toBe('run');
  });
});
