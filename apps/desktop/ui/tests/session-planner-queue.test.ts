// The queue's admission rules as planner outcomes (docs/design/workspace-session.md, "The queue"): refuse with the reason, wait behind the run,
// drop, or interrupt a boot. And `explain`, which is the same planner asked with no answers.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { admission, explain, plan } from '../src/session/planner';
import { facts, run, situations as s, stepsOf } from './fixtures/session-facts';
import type { SessionFacts } from '../src/session/session-state';

const wait = (reason: string, holder?: string) => ({ kind: 'refused', why: 'wait', reason, ...(holder && { holder }) });
const dropped = (reason: string) => ({ kind: 'refused', why: 'dropped', reason });
const admitted = (outcome: ReturnType<typeof plan>) => (outcome.kind === 'plan' ? outcome.admit : outcome);

const running = (over: Parameters<typeof run>[0], next?: Command['kind']): SessionFacts =>
  facts({ state: { kind: 'open', run: run(over), ...(next && { next }) } });

const edit: Command = { kind: 'rename', name: 'X' };
const save: Command = { kind: 'save' };
const autosave: Command = { kind: 'autosave', why: 'edit' };
const savedEdited = { document: s.savedEdited().document };

describe('Select Target', () => {
  const pick: Command = { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } };
  const emulatorPick: Command = { kind: 'selectTarget', target: { kind: 'emulator' } };
  const answered = { device: { model: 'model-a' } };

  test('is a view change: an emulator boot, a save or a library job does not hold it, and it runs beside them', () => {
    expect(admitted(plan(s.booting(), pick, answered))).toBe('beside');
    expect(admitted(plan(running({ label: 'Saving checkpoint', background: true }), pick, answered))).toBe('beside');
    const library = { label: 'Importing', cancellable: true, blocks: 'workspace' } as const;
    expect(admitted(plan(facts({ holds: [library] }), pick, answered))).toBe('run');
    expect(admitted(plan(s.saved(), pick, answered))).toBe('run');
    expect(explain(s.booting(), pick)).toEqual({ visible: true, enabled: true });
  });

  test('the target already selected is a no-op that never waits, whatever runs', () => {
    const states: [SessionFacts, string][] = [
      [s.booting(), 'beside'],
      [s.afterCommit(), 'beside'],
      [s.savedHeld(), 'run'],
    ];
    for (const [state, how] of states) {
      const noop = plan(state, emulatorPick, {});
      expect(noop).toMatchObject({ kind: 'plan', job: false, steps: [] });
      expect(admitted(noop)).toBe(how);
    }
  });

  test('waits only for what writes the same things: a leave that has not committed, a pick in progress, a job on the target', () => {
    expect(plan(s.afterCommit(), pick, answered)).toEqual(wait('Wait for Opening workspace to finish'));
    const picking = running({ command: 'selectTarget', label: 'Selecting target' });
    expect(plan(picking, pick, answered)).toEqual(wait('Wait for Selecting target to finish'));
    const upload = { label: 'Uploading', cancellable: false, blocks: 'target' } as const;
    expect(plan(facts({ holds: [upload] }), pick, answered)).toEqual(wait('Wait for Uploading to finish', 'Uploading'));
    // the emulator's boot job and a switch in progress: the first is no concern of a pick, the second is the app's own refusal
    const boot = { label: 'Loading', cancellable: true, blocks: 'emulator' } as const;
    expect(admitted(plan(facts({ holds: [boot] }), pick, answered))).toBe('run');
    const switching = { label: 'the running job', cancellable: false, blocks: 'all' } as const;
    expect(plan(facts({ holds: [switching] }), pick, answered)).toMatchObject({ why: 'wait' });
  });

  test('a device event is held by no emulator run: it runs beside a boot, and is kept as the latest only behind a leave or an event of its own', () => {
    const connected: Command = { kind: 'deviceConnected', device: 'model-a', at: '2026-12-04T10:00:00Z' };
    const onDevice = (state: SessionFacts['state']) => facts({ ...s.hardwareOnly(), state });
    const seen = { device: { model: 'model-a', os: '1.0' } };
    const boot = run({ command: 'startup', label: 'Starting emulator', booting: true, leaves: true });
    expect(admitted(plan(onDevice({ kind: 'open', run: boot }), connected, seen))).toBe('beside');
    const leaving = run({ command: 'open', label: 'Opening workspace', leaves: true });
    expect(admitted(plan(onDevice({ kind: 'open', run: leaving }), connected, seen))).toBe('latest');
    const same = run({ command: 'deviceConnected', label: 'Recording device' });
    expect(admitted(plan(onDevice({ kind: 'open', run: same }), connected, seen))).toBe('latest');
  });
});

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

  test('is grey when the emulator is not running, hidden without an emulator section, and waits for a hold that cannot stop', () => {
    expect(explain(s.saved(), stop)).toEqual({ visible: true, enabled: false, reason: 'The emulator is not running.' });
    expect(explain(s.hardwareOnly(), stop)).toEqual({ visible: false, enabled: false });
    const resetting = { label: 'Resetting the emulator', cancellable: false, blocks: 'emulator' } as const;
    expect(plan(facts({ ...s.savedRunning(), holds: [resetting] }), stop, {})).toMatchObject({
      why: 'wait',
      holder: 'Resetting the emulator',
    });
  });

  test('waits for a save that runs, as a leave does', () => {
    const saving = facts({ ...s.savedRunning(), state: { kind: 'open', run: run() } });
    expect(plan(saving, stop, {})).toEqual(wait('Wait for Saving workspace to finish'));
  });
});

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

/** The startup boot: the run has committed its leave (the workspace is the new one) and is booting its card. */
const startupBoot = () =>
  facts({
    state: {
      kind: 'open',
      run: run({ command: 'startup', label: 'Starting emulator', booting: true, leaves: true }),
    },
    card: 'starting',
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
    ['Save As', { kind: 'saveAs' } as Command],
  ])('%s runs beside the boot', (_n, command) => {
    expect(admission(startupBoot(), command)).toBe('beside');
    expect(explain(startupBoot(), command)).toEqual({ visible: true, enabled: true });
  });

  test('a leave does not pre-empt the boot past a hold of the emulator that cannot stop, and waits for the side runs', () => {
    const resetting = { label: 'Resetting the emulator', cancellable: false, blocks: 'emulator' } as const;
    expect(plan(facts({ ...startupBoot(), holds: [resetting] }), { kind: 'close' }, {})).toEqual(
      wait('Wait for Resetting the emulator to finish', 'Resetting the emulator'),
    );
    // a Save writing beside the boot: a leave interrupts and waits for it in its gate, a user command waits, the autosave is dropped
    const writing = facts({ state: { kind: 'open', sides: ['Saving workspace'] } });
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

/** A hold of each scope, and the commands of each admission class: what a hold blocks is the class's, never a command's name. */
describe('what a hold blocks', () => {
  type Scope = 'emulator' | 'workspace' | 'target' | 'all';
  const scopes: Scope[] = ['emulator', 'workspace', 'target', 'all'];
  const hold = (blocks: Scope) => ({
    label: 'Loading',
    cancellable: true,
    blocks,
  });
  const held = (blocks: Scope) => facts({ ...savedEdited, holds: [hold(blocks)] });
  const classes: [string, Command, Scope[]][] = [
    ['user (Replace Card)', { kind: 'replaceCard', source: 'image' }, scopes],
    ['emulator (Reload)', { kind: 'reload', cold: false }, ['emulator', 'all']],
    ['save (Save)', save, ['workspace', 'target', 'all']],
    ['save (Save As)', { kind: 'saveAs' }, ['workspace', 'target', 'all']],
    ['leave (Close)', { kind: 'close' }, ['workspace', 'target', 'all']],
    ['target (Select Target)', { kind: 'selectTarget', target: { kind: 'emulator' } }, []],
    [
      'target (Select Target of a device)',
      { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } },
      ['target', 'all'],
    ],
  ];
  test.each(classes)('%s waits for the holds of these scopes only', (_name, command, blocking) => {
    for (const scope of scopes) {
      const outcome = explain(held(scope), command);
      // a leave stops an emulator job instead of waiting for it, so it is enabled there too
      const waits = blocking.includes(scope);
      expect(outcome.enabled, `${scope}`).toBe(!waits);
      if (waits) expect(outcome.holder).toBe('Loading');
    }
  });

  test('a pure edit and Quit are held by none', () => {
    for (const scope of scopes) {
      expect(explain(held(scope), edit).enabled).toBe(true);
      expect(explain(held(scope), { kind: 'quit' }).enabled).toBe(true);
    }
  });

  test('the autosave is dropped by a hold of the workspace and not by one of the emulator', () => {
    expect(admitted(plan(held('emulator'), { kind: 'autosave', why: 'tick' }, {}))).toBe('run');
    expect(plan(held('workspace'), { kind: 'autosave', why: 'tick' }, {})).toMatchObject({ why: 'dropped' });
  });

  test('a leave stops an emulator job that can be stopped (a boot), and waits for one that cannot', () => {
    const mounted = (cancellable: boolean) =>
      facts({ ...s.savedRunning(), holds: [{ ...hold('emulator'), cancellable }] });
    expect(admission(mounted(true), { kind: 'close' })).toBe('interrupt');
    expect(plan(mounted(false), { kind: 'close' }, {})).toEqual(wait('Wait for Loading to finish', 'Loading'));
    expect(stepsOf(plan(mounted(true), { kind: 'close' }, { leave: 'discard' })).map((step) => step.kind)).toContain(
      'stop',
    );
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
        facts({ ...savedEdited, holds: [{ label: 'Uploading', cancellable: false, blocks: 'workspace' }] }),
        autosave,
        {},
      ),
    ).toMatchObject({
      why: 'dropped',
    });
  });

  test('is dropped while quitting', () => {
    expect(plan(s.quitting(), autosave, {})).toEqual(dropped('The app is quitting.'));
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
    const boot = facts({ ...s.saved(), holds: [{ label: 'Loading', cancellable: true, blocks: 'workspace' }] });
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

describe('a device event', () => {
  const connected: Command = { kind: 'deviceConnected', device: 'model-a', at: '2026-12-04T10:00:00Z' };
  const onDevice = (state: SessionFacts['state']) => facts({ ...s.hardwareOnly(), state });

  test('runs when idle', () => {
    const ask = plan(onDevice({ kind: 'open' }), connected, {});
    expect(ask.kind).toBe('inquiry');
    const answered = { device: { model: 'model-a', os: '1.0' } };
    expect(admitted(plan(onDevice({ kind: 'open' }), connected, answered))).toBe('run');
  });
});

describe('explain is the plan with no answers', () => {
  test.each([
    ['an idle command is enabled', s.saved(), save, { visible: true, enabled: true }],
    [
      'a command with a question is enabled',
      s.savedEdited(),
      { kind: 'close' } as Command,
      { visible: true, enabled: true },
    ],
    [
      'a command that does not apply is hidden',
      s.hardwareOnly(),
      { kind: 'start' } as Command,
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
      { kind: 'close' } as Command,
      { visible: true, enabled: false, reason: 'Wait for Uploading to finish', holder: 'Uploading' },
    ],
    [
      'Quit is enabled while another owner holds',
      s.savedHeld(),
      { kind: 'quit' } as Command,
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
