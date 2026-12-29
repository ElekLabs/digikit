// The session planner as a table: facts x command x answers -> steps, an inquiry, or a refusal. Starting, opening, closing and quitting; the queue is in
// session-planner-queue.test.ts, creating workspaces in session-planner-create.test.ts, the rest in session-planner-emulator.test.ts and session-planner-save.test.ts. No fakes: the planner is a pure function.
import type { EmuLaunch } from '@digi/workbench-core/host/host.ts';
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { plan } from '../src/session/planner';
import type { Answers } from '../src/session/plan';
import {
  emptyDoc,
  emulator,
  facts,
  hardwareDoc,
  kindsOf,
  planOf,
  savedDoc,
  situations as s,
  workspace,
  stepsOf,
} from './fixtures/session-facts';
import { EMULATOR_JOB, LIBRARY_JOB } from '../src/session/resources';

const refusal = (why: string, reason?: string, holder?: string) => ({
  kind: 'refused',
  why,
  ...(reason && { reason }),
  ...(holder && { holder }),
});
const inquiry = (ask: string, rest: object = {}) => ({ kind: 'inquiry', ask, ...rest });
const leaveQuestion = (name: string, gerund: string) =>
  inquiry('leave', {
    message: `Save changes to ${name} before ${gerund}? Unsaved changes are lost.`,
    save: 'Save',
    discard: "Don't Save",
  });

describe('the app starts', () => {
  const launch: Pick<EmuLaunch, 'loaded' | 'syx' | 'card' | 'runtime'> = {
    loaded: false,
    syx: null,
    card: null,
    runtime: null,
  };
  const startup = (loadOnStart: boolean, launchOver: Partial<typeof launch> = {}): Command => ({
    kind: 'startup',
    launch: { ...launch, ...launchOver },
    loadOnStart,
  });

  test('Startup reads the last workspace first, and a firmware on the command line needs none', () => {
    expect(plan(s.starting(), startup(true), {})).toEqual(inquiry('last'));
    expect(plan(s.starting(), startup(true, { syx: '/fw/os.syx' }), {}).kind).toBe('plan');
  });

  test.each([
    [
      'no last workspace opens the unsaved one, empty, and boots nothing',
      null,
      true,
      ['openSlot', 'setDocument'],
      'Opening workspace',
    ],
    [
      'a saved workspace opens and starts',
      workspace(savedDoc()),
      true,
      ['setDocument', 'mount', 'selectTarget', 'boot'],
      'Starting emulator',
    ],
    [
      'Auto-load off opens it and selects its target',
      workspace(savedDoc()),
      false,
      ['setDocument', 'selectTarget'],
      'Opening workspace',
    ],
    [
      'a device workspace only selects its device',
      workspace(hardwareDoc()),
      true,
      ['setDocument', 'selectTarget'],
      'Opening workspace',
    ],
    [
      'an empty last workspace opens without a start',
      workspace(emptyDoc()),
      true,
      ['setDocument'],
      'Opening workspace',
    ],
  ] as const)('%s', (_name, last, loadOnStart, kinds, label) => {
    const outcome = plan(s.starting(), startup(loadOnStart), { last });
    expect(kindsOf(outcome)).toEqual(kinds);
    expect(outcome).toMatchObject({ label });
  });

  test('a device workspace selects the port of its hardware section', () => {
    const steps = stepsOf(plan(s.starting(), startup(true), { last: workspace(hardwareDoc()) }));
    expect(steps[1]).toEqual({ kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } });
  });

  test('an emulator the launcher loaded boots nothing, whatever the command line and Auto-load say: the workspace that opens adopts it', () => {
    const loaded = { loaded: true, syx: '/fw/os.syx' };
    expect(kindsOf(plan(s.starting(), startup(true, loaded), { last: null }))).toEqual([
      'openSlot',
      'setDocument',
      'adopt',
    ]);
    expect(kindsOf(plan(s.starting(), startup(true, loaded), { last: workspace(savedDoc()) }))).toEqual([
      'setDocument',
      'adopt',
      'selectTarget',
    ]);
    expect(kindsOf(plan(s.starting(), startup(true, loaded), { last: workspace(hardwareDoc()) }))).toEqual([
      'setDocument',
      'adopt',
      'selectTarget',
    ]);
  });

  describe('after a restart of the page, the native side holds an emulator', () => {
    const base = 'b'.repeat(64);
    const built = savedDoc({ emulator: { ...emulator, card: { ...emulator.card, baseSha256: base } } });
    const card = (workspace: string, sha = base) => ({ path: '/mount/card.img', workspace, base: sha });
    const idle = { booting: false };
    const last = { last: workspace(built) };

    test.each([
      ['no emulator: the workspace boots', idle, ['setDocument', 'mount', 'selectTarget', 'boot']],
      [
        'its card runs: the workspace takes it over',
        { ...idle, card: card('w') },
        ['setDocument', 'adopt', 'selectTarget'],
      ],
      [
        'the unsaved workspace is the last one: it takes its card over as a saved one does',
        { ...idle, card: card('w') },
        ['setDocument', 'adopt', 'selectTarget'],
        '/data/workspaces/unsaved',
      ],
      [
        'a boot of another workspace has ended: the workspace boots',
        { ...idle, card: card('other') },
        ['setDocument', 'mount', 'selectTarget', 'boot'],
      ],
      [
        'a boot of another base image has ended: the workspace boots',
        { ...idle, card: card('w', 'f'.repeat(64)) },
        ['setDocument', 'mount', 'selectTarget', 'boot'],
      ],
    ] as const)('%s', (_name, native, kinds, root?: string) => {
      const opened = { last: workspace(built, root) };
      expect(kindsOf(plan(facts({ ...s.starting(), native }), startup(true), opened))).toEqual(kinds);
    });

    test('a boot that is still running is waited for first, whoever it boots for; then the plan reads what it left', () => {
      const booting = facts({ ...s.starting(), native: { booting: true, card: card('w') } });
      expect(plan(booting, startup(true), last)).toMatchObject({
        kind: 'inquiry',
        ask: 'native',
        job: { cancel: true },
      });
      expect(plan(booting, startup(true), { ...last, native: true }).kind).toBe('plan');
    });
  });

  test('a firmware on the command line makes a new unsaved workspace with the app defaults and the given card', () => {
    const outcome = plan(
      facts({ ...s.starting(), defaults: { runtime: false, dsp: true, restoreCheckpoint: false } }),
      startup(true, { syx: '/fw/os.syx', card: '/c.img', runtime: true }),
      {},
    );
    const made = planOf(outcome);
    expect(made.label).toBe('Opening os.syx');
    expect(stepsOf(made)[0]).toEqual({
      kind: 'create',
      spec: {
        kind: 'unsaved',
        firmware: '/fw/os.syx',
        card: '/c.img',
        runtime: true,
        dsp: true,
        restoreCheckpoint: false,
      },
      text: 'Building card…',
    });
  });

  test('before the first workspace only Startup, Open, New and Quit apply', () => {
    expect(plan(s.starting(), { kind: 'save' }, {})).toEqual(refusal('wait', 'Wait for the workspace to open.'));
    expect(kindsOf(plan(s.starting(), { kind: 'quit' }, {}))).toEqual(['hostQuit']);
  });

  test('before the first workspace a command that needs a section is hidden, and the firmware commands open a workspace', () => {
    const hidden = refusal('hidden');
    const needSection: Command[] = [
      { kind: 'start' },
      { kind: 'revert' },
      { kind: 'replaceCard', source: 'image' },
      { kind: 'revealCard' },
      { kind: 'revealFirmware' },
    ];
    for (const command of needSection) expect(plan(s.starting(), command, {}), command.kind).toEqual(hidden);
    expect(plan(s.starting(), { kind: 'changeFirmware' }, {})).toEqual(
      inquiry('firmware', { start: '/fw/current.syx' }),
    );
    const changed = planOf(plan(s.starting(), { kind: 'changeFirmware' }, { firmware: '/fw/new.syx' }));
    expect(stepsOf(changed).map((step) => step.kind)).toEqual([
      'create',
      'setDocument',
      'mount',
      'selectTarget',
      'boot',
    ]);
    expect(kindsOf(plan(s.starting(), { kind: 'newFromFirmware', path: '/a.syx' }, {}))).toContain('create');
  });

  test('Reload and Rebuild wait for the first workspace to open, whoever holds the emulator', () => {
    const reload: Command = { kind: 'reload', cold: false };
    const opening = refusal('wait', 'Wait for the workspace to open.');
    expect(plan(s.starting(), reload, {})).toEqual(opening);
    expect(plan(s.starting(), { kind: 'rebuildModules' }, {})).toEqual(opening);
    const held = facts({ ...s.starting(), holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }] });
    expect(plan(held, reload, {})).toEqual(opening);
  });

  test('a failed Startup leaves Open and New to get out: nothing is open, so nothing is asked or left', () => {
    expect(plan(s.starting(), { kind: 'open' }, {})).toEqual(inquiry('path'));
    const opened = workspace(savedDoc());
    const made = planOf(plan(s.starting(), { kind: 'open' }, { path: '/ws/w', opened }));
    expect(stepsOf(made)).toEqual([
      { kind: 'setDocument', workspace: opened },
      expect.objectContaining({ kind: 'selectTarget' }),
    ]);
    expect(plan(s.starting(), { kind: 'new' }, {})).toEqual(inquiry('draft'));
    const draft = { name: 'N', saveTo: 'slot' as const, kind: 'emulator' as const, firmware: '/fw/os.syx' };
    expect(kindsOf(plan(s.starting(), { kind: 'new' }, { draft }))).toEqual([
      'create',
      'setDocument',
      'edit',
      'mount',
      'selectTarget',
      'boot',
    ]);
  });

  test('Startup does nothing once a workspace is open', () => {
    expect(plan(s.saved(), startup(true), {})).toEqual(refusal('hidden'));
  });
});

describe('Open', () => {
  const target = workspace(savedDoc({ id: 'o', name: 'Other' }), '/ws/o');
  const answers = { opened: target };

  test('asks for the folder, reads it, and only then asks about leaving', () => {
    expect(plan(s.saved(), { kind: 'open' }, {})).toEqual(inquiry('path'));
    expect(plan(s.saved(), { kind: 'open' }, { path: null })).toEqual(refusal('cancelled'));
    expect(plan(s.saved(), { kind: 'open' }, { path: '/ws/o' })).toEqual(inquiry('folder', { path: '/ws/o' }));
    expect(plan(s.saved(), { kind: 'open', root: '/ws/o' }, {})).toEqual(inquiry('folder', { path: '/ws/o' }));
  });

  test('a clean saved workspace is left without a question; opening selects the target of the one opened', () => {
    const made = planOf(plan(s.saved(), { kind: 'open', root: '/ws/o' }, answers));
    expect(stepsOf(made)).toEqual([
      { kind: 'setDocument', workspace: target },
      { kind: 'selectTarget', target: { kind: 'emulator' } },
    ]);
    expect(made).toMatchObject({ label: 'Opening workspace', leaves: true });
    expect(made.steps[made.commit!]?.kind).toBe('setDocument');
  });

  test('the work its working folder holds is offered when newer and deleted when older; the slot is never offered', () => {
    const recovered = (recoveredMs: number, savedMs: number) => ({
      ...target,
      recovery: { document: savedDoc({ id: 'o', name: 'Recovered' }), recoveredMs, savedMs },
    });
    const open: Command = { kind: 'open', root: '/ws/o' };
    const newer = recovered(2, 1);
    expect(stepsOf(plan(s.saved(), open, { opened: newer }))[1]).toEqual({
      kind: 'offerRecovery',
      offer: newer.recovery,
    });
    expect(kindsOf(plan(s.saved(), open, { opened: recovered(1, 2) }))).toEqual([
      'setDocument',
      'discardWorking',
      'selectTarget',
    ]);
    expect(kindsOf(plan(s.saved(), open, { opened: { ...newer, root: '/state/unsaved' } }))).toEqual([
      'setDocument',
      'selectTarget',
    ]);
  });

  test('a saved workspace with changes asks Save, Not Save or Cancel, naming the action', () => {
    const question = plan(s.savedEdited(), { kind: 'open', root: '/ws/o' }, answers);
    expect(question).toEqual(leaveQuestion('W', 'opening another workspace'));
    expect(plan(s.savedEdited(), { kind: 'open', root: '/ws/o' }, { ...answers, leave: 'cancel' })).toEqual(
      refusal('cancelled'),
    );
  });

  test("Don't Save leaves, and deletes the working folder only after the switch", () => {
    const outcome = plan(s.savedEdited(), { kind: 'open', root: '/ws/o' }, { ...answers, leave: 'discard' });
    expect(kindsOf(outcome)).toEqual(['setDocument', 'selectTarget', 'discardWorking']);
    expect(stepsOf(outcome).at(-1)).toEqual({ kind: 'discardWorking', id: 'w' });
  });

  test('Save writes the folder first, with the running state of a loaded emulator, then stops the card', () => {
    const outcome = plan(s.savedRunning(), { kind: 'open', root: '/ws/o' }, { ...answers, leave: 'save' });
    expect(stepsOf(outcome).slice(0, 2)).toEqual([
      {
        kind: 'persist',
        text: 'Saving checkpoint…',
        target: 'folder',
        capture: 'snapshot',
        quiet: false,
        background: false,
      },
      { kind: 'stop' },
    ]);
  });

  test('a running card asks even when nothing was edited (the live card may differ from the checkpoint)', () => {
    expect(plan(s.savedRunning(), { kind: 'open', root: '/ws/o' }, answers).kind).toBe('inquiry');
  });

  test('the unsaved slot is kept, with its running state, and asks nothing', () => {
    const outcome = plan(s.slotRunning(), { kind: 'open', root: '/ws/o' }, answers);
    expect(stepsOf(outcome).slice(0, 2)).toEqual([
      {
        kind: 'persist',
        text: 'Saving checkpoint…',
        target: 'folder',
        capture: 'snapshot',
        quiet: true,
        background: false,
      },
      { kind: 'stop' },
    ]);
  });

  test('a slot with an edit and no card is kept without a capture; a clean empty slot writes nothing', () => {
    expect(stepsOf(plan(s.slotEdited(), { kind: 'open', root: '/ws/o' }, answers))[0]).toEqual({
      kind: 'persist',
      text: 'Saving workspace…',
      target: 'folder',
      capture: 'none',
      quiet: true,
      background: false,
    });
    expect(kindsOf(plan(s.emptySlot(), { kind: 'open', root: '/ws/o' }, answers))).toEqual([
      'setDocument',
      'selectTarget',
    ]);
  });
});

describe('Close', () => {
  test('a clean saved workspace gives way to the unsaved slot, with no question', () => {
    const made = planOf(plan(s.saved(), { kind: 'close' }, {}));
    expect(stepsOf(made)).toEqual([{ kind: 'openSlot' }, { kind: 'setDocument', take: 'openSlot' }]);
    expect(made.label).toBe('Closing workspace');
  });

  test('a saved workspace with changes asks; Not Save deletes after the switch and stops a running card first', () => {
    expect(plan(s.savedEdited(), { kind: 'close' }, {})).toEqual(leaveQuestion('W', 'closing'));
    expect(kindsOf(plan(s.savedRunning(), { kind: 'close' }, { leave: 'discard' }))).toEqual([
      'stop',
      'openSlot',
      'setDocument',
      'discardWorking',
    ]);
  });

  test('the empty slot closes without a question and is reset', () => {
    expect(kindsOf(plan(s.emptySlot(), { kind: 'close' }, {}))).toEqual(['resetSlot', 'setDocument']);
  });

  test('the slot asks only once the user has edited it; Cancel keeps it, Not Save resets it', () => {
    expect(plan(s.slotEdited(), { kind: 'close' }, {})).toEqual(leaveQuestion('Mine', 'closing'));
    expect(plan(s.slotEdited(), { kind: 'close' }, { leave: 'cancel' })).toEqual(refusal('cancelled'));
    expect(kindsOf(plan(s.slotEdited(), { kind: 'close' }, { leave: 'discard' }))).toEqual([
      'resetSlot',
      'setDocument',
      'discardWorking',
    ]);
  });

  test('Save of the slot asks where, then writes the copy and resets the slot', () => {
    const save: Answers = { leave: 'save' };
    expect(plan(s.slotEdited(), { kind: 'close' }, save)).toEqual(
      inquiry('destination', { purpose: 'save', name: 'Mine' }),
    );
    expect(plan(s.slotEdited(), { kind: 'close' }, { ...save, destination: null })).toEqual(refusal('cancelled'));
    const made = planOf(plan(s.slotEdited(), { kind: 'close' }, { ...save, destination: '/ws/new' }));
    expect(stepsOf(made)).toEqual([
      { kind: 'saveAs', destination: '/ws/new', capture: 'none' },
      // the staged results are two: the setDocument names the one it takes
      { kind: 'resetSlot' },
      { kind: 'setDocument', take: 'resetSlot' },
    ]);
  });

  test('a job that holds the emulator refuses a Close with the reason before any question or effect', () => {
    const held = facts({
      ...s.savedEdited(),
      holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }],
    });
    expect(plan(held, { kind: 'close' }, {})).toEqual(refusal('wait', 'Wait for Uploading to finish', 'Uploading'));
  });
});

describe('Quit', () => {
  test('the unsaved slot is kept with its running state, with no question', () => {
    const outcome = plan(s.slotRunning(), { kind: 'quit' }, {});
    expect(stepsOf(outcome)).toEqual([
      {
        kind: 'persist',
        text: 'Saving checkpoint…',
        target: 'folder',
        capture: 'snapshot',
        quiet: true,
        background: false,
      },
      { kind: 'hostQuit' },
    ]);
  });

  test('a mounted card that cannot be read is left to the host to keep; Not Save keeps nothing', () => {
    const rebooting = { label: 'Loading', cancellable: true, claims: EMULATOR_JOB };
    const slot = facts({ ...s.slotRunning(), holds: [rebooting] });
    expect(stepsOf(plan(slot, { kind: 'quit' }, {}))).toEqual([
      expect.objectContaining({ kind: 'persist', capture: 'none' }),
      { kind: 'hostQuit', hostKeeps: true },
    ]);
    const saved = facts({ ...s.savedRunning(), holds: [rebooting] });
    expect(stepsOf(plan(saved, { kind: 'quit' }, { leave: 'save' }))).toContainEqual({
      kind: 'hostQuit',
      hostKeeps: true,
    });
    expect(stepsOf(plan(saved, { kind: 'quit' }, { leave: 'discard' }))).toContainEqual({ kind: 'hostQuit' });
  });

  test('the empty slot and a clean saved workspace quit at once', () => {
    expect(kindsOf(plan(s.emptySlot(), { kind: 'quit' }, {}))).toEqual(['hostQuit']);
    expect(kindsOf(plan(s.saved(), { kind: 'quit' }, {}))).toEqual(['hostQuit']);
  });

  test('a saved workspace with changes or a card asks; Cancel stays, Save writes, Not Save deletes the working folder', () => {
    expect(plan(s.savedEdited(), { kind: 'quit' }, {})).toEqual(leaveQuestion('W', 'quitting'));
    expect(plan(s.savedEdited(), { kind: 'quit' }, { leave: 'cancel' })).toEqual(refusal('cancelled'));
    expect(kindsOf(plan(s.savedEdited(), { kind: 'quit' }, { leave: 'save' }))).toEqual([
      'persist',
      'hostQuit',
      'discardWorking', // the folder has all there is: the recovery copy goes
    ]);
    expect(kindsOf(plan(s.savedEdited(), { kind: 'quit' }, { leave: 'discard' }))).toEqual([
      'hostQuit',
      'discardWorking',
    ]);
    expect(plan(s.savedRunning(), { kind: 'quit' }, {}).kind).toBe('inquiry');
  });

  test('a target change alone is an edit: quitting asks, a hardware workspace seen alone with no change does not', () => {
    expect(plan(s.hardwareOnly(), { kind: 'quit' }, {}).kind).toBe('plan');
    const changed = facts({ ...s.hardwareOnly(), document: { ...s.hardwareOnly().document!, edited: true } });
    expect(plan(changed, { kind: 'quit' }, {})).toEqual(leaveQuestion('W', 'quitting'));
  });
});

describe('quit while a job warns', () => {
  const quit: Command = { kind: 'quit' };
  const sending = { message: 'Being sent.', stay: 'Keep Sending', stop: true } as const;
  const writing = { message: 'Writing.', stay: 'Keep Waiting' };
  const during = (warning: typeof writing) => ({ ...s.saved(), closeWarning: warning });
  const question = inquiry('confirm', {
    message: 'Being sent.',
    action: 'Quit',
    stay: 'Keep Sending',
    warned: 'Being sent.',
  });

  test('asks, stays on Keep, and stops the job only while it can be stopped', () => {
    expect(plan(during(sending), quit, {})).toEqual(question);
    expect(plan(during(sending), quit, { confirm: false })).toEqual(refusal('cancelled'));
    expect(kindsOf(plan(during(sending), quit, { confirm: true, warned: 'Being sent.' }))).toEqual([
      'stopWork',
      'hostQuit',
    ]);
    // the job is stopped last: what saves before it runs while it goes on
    const changed = { ...s.savedEdited(), closeWarning: sending };
    expect(kindsOf(plan(changed, quit, { leave: 'save', warned: 'Being sent.' }))).toEqual([
      'persist',
      'stopWork',
      'hostQuit',
      'discardWorking',
    ]);
    expect(kindsOf(plan(during(writing), quit, { confirm: true, warned: 'Writing.' }))).toEqual(['hostQuit']);
  });

  test('asks again when the job moved on while the user decided, and keeps a stay when it ended', () => {
    expect(plan(during(writing), quit, { confirm: true, warned: 'Being sent.' })).toMatchObject({
      ask: 'confirm',
      message: 'Writing.',
    });
    expect(plan(s.saved(), quit, { confirm: false, warned: 'Being sent.' })).toEqual(refusal('cancelled'));
  });

  test('another leave does not ask about the job', () => {
    expect(plan(during(sending), { kind: 'close' }, {}).kind).not.toBe('inquiry');
  });
});
