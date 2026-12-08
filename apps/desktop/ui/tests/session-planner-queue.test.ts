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

  test('is a user command: it waits for the run in progress and for the holds, instead of running beside them', () => {
    expect(plan(s.booting(), pick, { device: { model: 'model-a' } })).toEqual(
      wait('Wait for Starting emulator to finish'),
    );
    expect(plan(s.savedHeld(), pick, {})).toMatchObject({ why: 'wait', holder: 'Uploading' });
    expect(admitted(plan(s.saved(), pick, { device: { model: 'model-a' } }))).toBe('run');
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
  const hold = (blocks: 'emulator' | 'workspace' | 'all') => ({
    label: 'Loading',
    cancellable: true,
    blocks,
  });
  const held = (blocks: 'emulator' | 'workspace' | 'all') => facts({ ...savedEdited, holds: [hold(blocks)] });
  const classes: [string, Command, ('emulator' | 'workspace' | 'all')[]][] = [
    ['user (Replace Card)', { kind: 'replaceCard', source: 'image' }, ['emulator', 'workspace', 'all']],
    ['emulator (Reload)', { kind: 'reload', cold: false }, ['emulator', 'all']],
    ['save (Save)', save, ['workspace', 'all']],
    ['save (Save As)', { kind: 'saveAs' }, ['workspace', 'all']],
    ['leave (Close)', { kind: 'close' }, ['workspace', 'all']],
  ];
  test.each(classes)('%s waits for the holds of these scopes only', (_name, command, blocking) => {
    for (const scope of ['emulator', 'workspace', 'all'] as const) {
      const outcome = explain(held(scope), command);
      // a leave stops an emulator job instead of waiting for it, so it is enabled there too
      const waits = blocking.includes(scope);
      expect(outcome.enabled, `${scope}`).toBe(!waits);
      if (waits) expect(outcome.holder).toBe('Loading');
    }
  });

  test('a pure edit, Quit and Select Target are held by none', () => {
    for (const scope of ['emulator', 'workspace', 'all'] as const) {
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

  test('runs when idle and is kept as the latest while something runs', () => {
    const ask = plan(onDevice({ kind: 'open' }), connected, {});
    expect(ask.kind).toBe('inquiry');
    const answered = { device: { model: 'model-a', os: '1.0' } };
    expect(admitted(plan(onDevice({ kind: 'open' }), connected, answered))).toBe('run');
    expect(admitted(plan(onDevice({ kind: 'open', run: run() }), connected, answered))).toBe('latest');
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
