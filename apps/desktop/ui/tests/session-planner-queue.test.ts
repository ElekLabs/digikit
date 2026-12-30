// The queue's admission by resources as planner outcomes (docs/design/workspace-session.md, "The queue"): refuse with the reason, wait behind the
// run, drop. And `explain`, which is the same planner asked with no answers.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { admission, explain, plan } from '../src/session/planner';
import { EMULATOR_JOB, LIBRARY_JOB, SWITCHING, targetJob, type Claims } from '../src/session/resources';
import { admitted, autosave, dropped, edit, running, save, wait } from './fixtures/session-admission';
import { facts, run, situations as s, stepsOf } from './fixtures/session-facts';

const savedEdited = { document: s.savedEdited().document };

describe('a user command', () => {
  test('runs when nothing runs', () => {
    expect(admitted(plan(s.saved(), { kind: 'close' }, {}))).toBe('run');
  });

  test('is refused while another user command runs, with the name of the run', () => {
    expect(plan(s.afterCommit(), save, {})).toEqual(wait('Wait for Opening workspace to finish'));
    expect(plan(s.booting(), { kind: 'reload', cold: false }, {})).toEqual(
      wait('Wait for Starting emulator to finish'),
    );
  });

  test('is refused before its first question, so nothing is asked and nothing deleted', () => {
    const busy = running({ label: 'Saving workspace' });
    expect(plan(busy, { kind: 'open' }, {})).toEqual(wait('Wait for Saving workspace to finish'));
  });

  test('waits behind a background write, in the one slot; a second one is refused', () => {
    const autosaving = running({ command: 'autosave', label: 'Autosaving workspace', background: true });
    expect(admitted(plan(autosaving, save, {}))).toBe('queue');
    const taken = running({ command: 'autosave', label: 'Autosaving workspace', background: true }, 'save');
    expect(plan(taken, { kind: 'close' }, {})).toEqual(wait('Wait for Autosaving workspace to finish'));
  });

  test('is refused while another owner holds the emulator, naming the holder', () => {
    expect(plan(s.savedHeld(), save, {})).toEqual(wait('Wait for Uploading to finish', 'Uploading'));
  });

  test('that does not apply is hidden, whatever runs or holds', () => {
    expect(plan(facts({ ...s.savedHeld() }), { kind: 'setUpEmulator' }, {})).toEqual({
      kind: 'refused',
      why: 'hidden',
    });
    const mounted = facts({ ...s.savedRunning(), state: { kind: 'open', run: run() } });
    expect(plan(mounted, { kind: 'start' }, {})).toEqual({ kind: 'refused', why: 'hidden' });
  });
});
/** Another owner's job takes resources, and a command waits for the jobs that take what it needs: never by the command's name. */
describe('what a job holds', () => {
  const jobs = { emulator: EMULATOR_JOB, library: LIBRARY_JOB, target: targetJob('emulator'), switching: SWITCHING };
  const hold = (claims: Claims) => ({ label: 'Loading', cancellable: true, claims });
  const held = (claims: Claims) => facts({ ...savedEdited, holds: [hold(claims)] });
  const pick: Command = { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } };
  // which jobs hold back each command (a leave stops an emulator or library job that can be cancelled instead of waiting for it, so it is enabled there too)
  const classes: [string, Command, (keyof typeof jobs)[]][] = [
    ['user (Replace Card)', { kind: 'replaceCard', source: 'image' }, ['emulator', 'library', 'target', 'switching']],
    ['emulator (Reload)', { kind: 'reload', cold: false }, ['emulator', 'target', 'switching']],
    ['save (Save)', save, ['library', 'target', 'switching']],
    ['save (Save As)', { kind: 'saveAs' }, ['library', 'target', 'switching']],
    ['leave (Close)', { kind: 'close' }, ['target', 'switching']],
    ['target (Select Target)', pick, ['target', 'switching']],
  ];
  test.each(classes)('%s waits for the jobs that take what it needs only', (_name, command, blocking) => {
    for (const [name, claims] of Object.entries(jobs)) {
      const outcome = explain(held(claims), command);
      const waits = blocking.includes(name as keyof typeof jobs);
      expect(outcome.enabled, name).toBe(!waits);
      if (waits) expect(outcome.holder).toBe('Loading');
    }
  });

  test('a pure edit and Quit are held by none', () => {
    for (const claims of Object.values(jobs)) {
      expect(explain(held(claims), edit).enabled).toBe(true);
      expect(explain(held(claims), { kind: 'quit' }).enabled).toBe(true);
    }
  });

  test('the autosave is dropped by a job of the library and by one of the emulator (a boot)', () => {
    expect(plan(held(EMULATOR_JOB), { kind: 'autosave', why: 'tick' }, {})).toMatchObject({ why: 'dropped' });
    expect(plan(held(LIBRARY_JOB), { kind: 'autosave', why: 'tick' }, {})).toMatchObject({ why: 'dropped' });
  });

  test('a leave stops an emulator job that can be stopped (a boot), and waits for one that cannot', () => {
    const mounted = (cancellable: boolean) =>
      facts({ ...s.savedRunning(), holds: [{ ...hold(EMULATOR_JOB), cancellable }] });
    expect(admission(mounted(true), { kind: 'close' })).toBe('interrupt');
    expect(plan(mounted(false), { kind: 'close' }, {})).toEqual(wait('Wait for Loading to finish', 'Loading'));
    expect(stepsOf(plan(mounted(true), { kind: 'close' }, { leave: 'discard' })).map((step) => step.kind)).toContain(
      'stop',
    );
  });

  test('a leave cancels a job of the library that can be cancelled, and waits for a write that cannot be', () => {
    const importing = facts({ ...s.savedRunning(), holds: [hold(LIBRARY_JOB)] });
    expect(admission(importing, { kind: 'close' })).toBe('interrupt');
    expect(admission(importing, { kind: 'open' })).toBe('interrupt');
    const writing = facts({ ...s.savedRunning(), holds: [{ ...hold(LIBRARY_JOB), cancellable: false }] });
    expect(plan(writing, { kind: 'close' }, {})).toMatchObject({ why: 'wait', holder: 'Loading' });
  });
});
describe('a pure edit', () => {
  test('runs beside a run, unless that run leaves the workspace', () => {
    expect(admitted(plan(running({ label: 'Reverting to checkpoint' }), edit, {}))).toBe('beside');
    expect(plan(s.afterCommit(), edit, {})).toEqual(wait('Wait for Opening workspace to finish'));
  });

  test('is not held back by another owner', () => {
    expect(admitted(plan(s.savedHeld(), edit, {}))).toBe('beside');
  });
});

describe('the autosave tick', () => {
  test('runs when idle and is dropped while anything runs or another owner holds the emulator', () => {
    expect(admitted(plan(facts(savedEdited), { kind: 'autosave', why: 'tick' }, {}))).toBe('run');
    expect(plan(running({ label: 'Saving workspace' }), autosave, {})).toMatchObject({ why: 'dropped' });
    expect(
      plan(
        facts({ ...savedEdited, holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }] }),
        autosave,
        {},
      ),
    ).toMatchObject({
      why: 'dropped',
    });
  });

  test('is dropped beside a boot of the session, as it is beside any run', () => {
    expect(plan(s.booting(), autosave, {})).toMatchObject({ why: 'dropped' });
  });

  test('is dropped while quitting', () => {
    expect(plan(s.quitting(), autosave, {})).toEqual(dropped('The app is quitting.'));
  });
});

describe('explain is the plan with no answers', () => {
  test.each([
    ['an idle command is enabled', s.saved(), save, { visible: true, enabled: true }],
    [
      'a command with a question is enabled',
      s.savedEdited(),
      { kind: 'close' } satisfies Command,
      { visible: true, enabled: true },
    ],
    [
      'a command that does not apply is hidden',
      s.hardwareOnly(),
      { kind: 'start' } satisfies Command,
      { visible: false, enabled: false },
    ],
    [
      'a busy session is disabled with the reason',
      s.afterCommit(),
      save,
      { visible: true, enabled: false, reason: 'Wait for Opening workspace to finish' },
    ],
    [
      'a holder is named',
      s.savedHeld(),
      { kind: 'close' } satisfies Command,
      { visible: true, enabled: false, reason: 'Wait for Uploading to finish', holder: 'Uploading' },
    ],
    [
      'Quit is enabled while another owner holds',
      s.savedHeld(),
      { kind: 'quit' } satisfies Command,
      { visible: true, enabled: true },
    ],
    [
      'before the first workspace',
      s.starting(),
      save,
      { visible: true, enabled: false, reason: 'Wait for the workspace to open.' },
    ],
  ])('%s', (_name, state, command, expected) => {
    expect(explain(state, command)).toEqual(expected);
  });

  test('submit and explain cannot disagree: a refused plan is a disabled explain', () => {
    const states = [s.saved(), s.afterCommit(), s.savedHeld(), s.quitting(), s.booting(), s.hardwareOnly()];
    const commands: Command[] = [
      save,
      { kind: 'close' },
      edit,
      { kind: 'start' },
      { kind: 'revert' },
      { kind: 'quit' },
    ];
    for (const state of states) {
      for (const command of commands) {
        const outcome = plan(state, command, {});
        const shown = explain(state, command);
        expect(shown.enabled, `${command.kind}`).toBe(outcome.kind !== 'refused');
      }
    }
  });
});
