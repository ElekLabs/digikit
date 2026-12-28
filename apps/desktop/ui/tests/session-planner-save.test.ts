// The session planner's rules for saving, editing and the card, and the commit step of a plan, as a table. No fakes: the planner is a pure function.
import { describe, expect, test } from 'vitest';
import { documentFacts as documentFactsOf } from '../src/session/document-facts';
import type { Command } from '../src/session/command';
import type { Outcome } from '../src/session/plan';
import { explain, plan } from '../src/session/planner';
import {
  documentFacts,
  facts,
  kindsOf,
  planOf,
  savedDoc,
  situations as s,
  stepsOf,
  workspace,
} from './fixtures/session-facts';
import { EMULATOR_JOB } from '../src/session/resources';

const hidden = { kind: 'refused', why: 'hidden' };
const cancelled = { kind: 'refused', why: 'cancelled' };
const inquiry = (ask: string, rest: object = {}) => ({ kind: 'inquiry', ask, ...rest });

describe('a write while the card boots keeps the card as it was', () => {
  const loading = [{ label: 'Loading Fw.syx', cancellable: true, claims: EMULATOR_JOB }];
  const mounted = {
    card: 'mounted' as const,
    firmware: { source: true, started: true, watching: true },
    emulatorLoaded: true,
  };
  const edited = { document: documentFacts({ edited: true }) };

  test.each([
    ['a boot or reload job', facts({ ...mounted, ...edited, holds: loading })],
    ['a card that only starts', facts({ card: 'starting', ...edited, holds: loading })],
  ])('Save and Save As ask for no capture: %s', (_name, state) => {
    const saved = planOf(plan(state, { kind: 'save' }, {}));
    expect(stepsOf(saved)[0]).toMatchObject({ kind: 'persist', capture: 'none' });
    const as = planOf(plan(state, { kind: 'saveAs' }, { destination: '/dest', destinationFor: 'w' }));
    expect(stepsOf(as)[0]).toMatchObject({ kind: 'saveAs', capture: 'none' });
    expect(plan(state, { kind: 'autosave', why: 'edit' }, {}), 'the autosave writes only when idle').toMatchObject({
      why: 'dropped',
    });
    if (state.card === 'mounted') {
      expect(stepsOf(saved).at(-1)).toEqual({
        kind: 'note',
        text: 'Saved. The card is saved as it was before this boot.',
        announce: true,
      });
    }
  });
});

describe('a command that leaves while the emulator boots plans on what the target says of itself', () => {
  const open = (state: ReturnType<typeof facts>) =>
    planOf(
      plan(state, { kind: 'open' }, { path: '/ws/other', opened: workspace(savedDoc({ id: 'other' }), '/ws/other') }),
    );
  const slot = s.slotRunning();
  const reloading = { ...slot, targets: { ...slot.targets, emulator: { ...slot.targets.emulator, booting: true } } };

  test('a reload under way gives no running state, though no run of the queue is in the facts', () => {
    expect(stepsOf(open(slot))[0]).toMatchObject({ kind: 'persist', capture: 'snapshot' });
    expect(stepsOf(open(reloading))[0]).toMatchObject({ kind: 'persist', capture: 'none' });
  });

  test('a card that only starts is stopped as well as one that runs', () => {
    expect(kindsOf(plan(facts({ card: 'starting' }), { kind: 'close' }, {}))).toContain('stop');
    expect(kindsOf(plan(facts({ card: 'off' }), { kind: 'close' }, {}))).not.toContain('stop');
  });
});

describe('Save and Save As', () => {
  test.each([
    ['no card: the document alone', s.saved(), 'none', 'Saving workspace'],
    [
      'a mounted card with the emulator not running: the overlay',
      facts({ card: 'mounted' }),
      'overlay',
      'Saving workspace and card',
    ],
    ['a running emulator: the card and its running state', s.savedRunning(), 'snapshot', 'Saving checkpoint'],
  ])('Save of a saved workspace writes the folder once: %s', (_name, state, capture, label) => {
    const made = planOf(plan(state, { kind: 'save' }, {}));
    expect(made.label).toBe(label);
    expect(stepsOf(made)).toEqual([
      { kind: 'persist', text: `${label}…`, target: 'folder', capture, quiet: false, background: false },
      { kind: 'discardWorking', id: 'w', whenClean: true },
    ]);
  });

  test('Save of the unsaved slot is Save As: it asks where, under the default name, then writes the copy there', () => {
    expect(plan(s.emptySlot(), { kind: 'save' }, {})).toEqual(
      inquiry('destination', { purpose: 'save', name: 'Untitled Workspace', for: 'slot' }),
    );
    expect(plan(s.emptySlot(), { kind: 'save' }, { destination: null })).toEqual(cancelled);
    const made = planOf(plan(s.slotRunning(), { kind: 'save' }, { destination: '/ws/new', destinationFor: 'slot' }));
    expect(stepsOf(made).map((step) => step.kind)).toEqual(['saveAs', 'adoptLayout', 'setDocument', 'note']);
    expect(stepsOf(made)[0]).toEqual({
      kind: 'saveAs',
      destination: '/ws/new',
      capture: 'snapshot',
    });
    expect(made.steps[made.commit!]?.kind, 'the copy becoming the open workspace is the commit').toBe('setDocument');
  });

  test('Save As of a saved workspace names the copy, hands the layout over and drops the original working folder', () => {
    expect(plan(s.saved(), { kind: 'saveAs' }, {})).toEqual(
      inquiry('destination', { purpose: 'save', name: 'W Copy', for: 'w' }),
    );
    // the answer belongs to the workspace it was asked for: another one open since (a leave committed) writes nothing
    expect(plan(s.savedRunning(), { kind: 'saveAs' }, { destination: '/ws/copy', destinationFor: 'gone' })).toEqual({
      kind: 'refused',
      why: 'wait',
      reason: 'The workspace changed. Save As again.',
    });
    const made = planOf(plan(s.savedRunning(), { kind: 'saveAs' }, { destination: '/ws/copy', destinationFor: 'w' }));
    expect(stepsOf(made)).toEqual([
      { kind: 'saveAs', destination: '/ws/copy', capture: 'snapshot' },
      { kind: 'adoptLayout', from: 'w' },
      { kind: 'setDocument', take: 'saveAs' },
      { kind: 'discardWorking', id: 'w' },
      { kind: 'note', text: 'Saved. The card now saves to this copy.', announce: true },
    ]);
  });

  test('Save and Save As are enabled in the empty slot', () => {
    expect(plan(s.emptySlot(), { kind: 'saveAs' }, {}).kind).toBe('inquiry');
  });
});

describe('the checkpoint after a cold boot', () => {
  const checkpoint: Command = { kind: 'checkpoint' };
  const running = s.slotRunning();
  const booting = {
    ...running,
    targets: { ...running.targets, emulator: { ...running.targets.emulator, booting: true } },
  };

  const persist = (target: string, copy?: object) => [
    {
      kind: 'persist',
      text: 'Saving checkpoint…',
      target,
      capture: 'snapshot',
      quiet: true,
      background: true,
      ...(copy && { copy }),
    },
  ];

  test.each([
    ['the unsaved slot', s.slotRunning(), {}, persist('folder')],
    ['a saved workspace, the card unchanged since the save', s.savedRunning(), { cardChange: null }, persist('folder')],
    [
      'a saved workspace, the card changed',
      s.savedRunning(),
      { cardChange: 'd1' },
      persist('working', { digest: 'd1' }),
    ],
    [
      'a saved workspace with work the folder lacks',
      { ...s.savedRunning(), document: documentFacts({ newer: true }) },
      { cardChange: null },
      persist('working', { digest: undefined }),
    ],
  ])(
    'the running state goes to the folder when it has the card, else to the recovery copy: %s',
    (_n, state, answers, steps) => {
      expect(stepsOf(plan(state, checkpoint, answers))).toEqual(steps);
    },
  );

  test('a saved workspace asks what changed on the card first', () => {
    expect(plan(s.savedRunning(), checkpoint, {})).toEqual(inquiry('cardChange'));
  });

  test('writes nothing while the card boots or reloads, or when no emulator runs', () => {
    expect(plan(booting, checkpoint, {})).toMatchObject({ why: 'dropped' });
    expect(plan(facts({ card: 'mounted' }), checkpoint, {})).toMatchObject({ why: 'dropped' });
  });
});

describe('the autosave tick', () => {
  const tick: Command = { kind: 'autosave', why: 'tick' };
  const persist = (target: string, capture: string) => ({
    kind: 'persist',
    text: { none: 'Saving workspace…', overlay: 'Saving workspace and card…', snapshot: 'Saving checkpoint…' }[capture],
    target,
    capture,
    quiet: true,
    background: true,
  });

  test('a slot with an edit is written to its folder, a saved workspace with a card to its working folder', () => {
    expect(stepsOf(plan(s.slotEdited(), tick, {}))).toEqual([persist('folder', 'none')]);
    expect(plan(facts({ card: 'mounted', document: documentFacts({ edited: true }) }), tick, {})).toEqual(
      inquiry('cardChange'),
    );
    const made = planOf(
      plan(facts({ card: 'mounted', document: documentFacts({ edited: true }) }), tick, { cardChange: null }),
    );
    expect(stepsOf(made)).toEqual([{ ...persist('working', 'overlay'), copy: { digest: undefined } }]);
    expect(made).toMatchObject({ label: 'Saving workspace and card', background: true });
  });

  test('a changed card alone is worth writing; an unchanged one is not', () => {
    const state = facts({ card: 'mounted' });
    expect(kindsOf(plan(state, tick, { cardChange: 'digest' }))).toEqual(['persist']);
    expect(plan(state, tick, { cardChange: null })).toMatchObject({ why: 'dropped' });
  });

  test('an edit that is only what a Save made of the document, and a copy that is current, write nothing', () => {
    expect(plan(s.saved(), { kind: 'autosave', why: 'edit' }, {})).toMatchObject({ why: 'dropped' });
    const copied = facts({ document: documentFacts({ edited: true, copied: { digest: undefined } }) });
    expect(plan(copied, tick, {})).toMatchObject({ why: 'dropped' });
    const slotCopied = facts({ document: documentFacts({ slot: true, edited: true, copied: { digest: undefined } }) });
    expect(plan(slotCopied, tick, {}).kind, 'the slot is always written').toBe('plan');
  });
});

describe('edits', () => {
  test('Rename, the restore choice and the DSP module are one edit each', () => {
    expect(stepsOf(plan(s.saved(), { kind: 'rename', name: 'X' }, {}))).toEqual([
      { kind: 'edit', edit: { edit: 'name', name: 'X' } },
    ]);
    expect(stepsOf(plan(s.saved(), { kind: 'setRestoreCheckpoint', restore: false }, {}))).toEqual([
      { kind: 'edit', edit: { edit: 'restoreCheckpoint', restore: false } },
    ]);
    expect(kindsOf(plan(s.saved(), { kind: 'dspModule', module: 'a/b' }, {}))).toEqual(['edit']);
  });

  test('Rename is enabled in the empty slot, and the restore choice is refused with a reason without an emulator section', () => {
    expect(plan(s.emptySlot(), { kind: 'rename', name: 'X' }, {}).kind).toBe('plan');
    expect(plan(s.emptySlot(), { kind: 'setRestoreCheckpoint', restore: false }, {})).toMatchObject({
      why: 'invalid',
      reason: 'This workspace has no emulator.',
    });
  });

  test('a DSP report is copied into the workspace folder first, and its folder goes into the document', () => {
    const source = { folder: '/r', sha256: 'x' };
    expect(stepsOf(plan(s.saved(), { kind: 'dspReport', module: 'a/b', source }, {}))).toEqual([
      { kind: 'copyDspReport', module: 'a/b', source },
      { kind: 'edit', edit: { edit: 'dspModule', module: 'a/b', report: true } },
      { kind: 'note', text: 'DSP report copied. Save to keep the selection.', announce: true },
    ]);
  });

  test('the recovery offer is restored by reading the working copy, restarting a mounted card; or discarded', () => {
    const offered = (card: 'off' | 'mounted') => facts({ card, document: documentFacts({ recoveryOffered: true }) });
    expect(plan(s.saved(), { kind: 'restoreRecovery' }, {})).toEqual(hidden);
    expect(plan(offered('off'), { kind: 'restoreRecovery' }, {})).toEqual(inquiry('recovery'));
    const recovery = savedDoc({ name: 'Recovered' });
    expect(kindsOf(plan(offered('off'), { kind: 'restoreRecovery' }, { recovery }))).toEqual(['edit', 'offerRecovery']);
    expect(kindsOf(plan(offered('mounted'), { kind: 'restoreRecovery' }, { recovery }))).toEqual([
      'edit',
      'offerRecovery',
      'stop',
      'mount',
      'selectTarget',
      'boot',
    ]);
    expect(stepsOf(plan(offered('off'), { kind: 'discardRecovery' }, {}))).toEqual([
      { kind: 'discardWorking', id: 'w' },
    ]);
    expect(plan(s.saved(), { kind: 'discardRecovery' }, {})).toEqual(hidden);
  });
});

describe('the card', () => {
  const replace = (source: 'image' | 'folder'): Command => ({ kind: 'replaceCard', source });

  test('Replace confirms, picks, builds, edits once, and restarts a running card', () => {
    expect(plan(s.savedRunning(), replace('image'), {})).toMatchObject({ ask: 'confirm', action: 'Replace' });
    expect(plan(s.savedRunning(), replace('image'), { confirm: false })).toEqual(cancelled);
    expect(plan(s.savedRunning(), replace('folder'), { confirm: true })).toEqual(
      inquiry('input', { source: 'folder' }),
    );
    expect(plan(s.savedRunning(), replace('folder'), { confirm: true, input: null })).toEqual(cancelled);
    const answers = { confirm: true, input: '/cards/a.img' };
    const made = planOf(plan(s.savedRunning(), replace('image'), answers));
    expect(stepsOf(made).map((step) => step.kind)).toEqual([
      'buildCard',
      'edit',
      'stop',
      'mount',
      'selectTarget',
      'boot',
      'note',
    ]);
    expect(stepsOf(made)[0]).toMatchObject({
      build: {
        mode: 'replace',
        source: 'image',
        input: '/cards/a.img',
        pin: { path: '/fw/os.syx', runtime: true, dsp: true },
      },
    });
    expect(kindsOf(plan(s.saved(), replace('image'), answers))).toEqual(['buildCard', 'edit', 'note']);
  });

  test('Export reads a running card into the recovery copy first, and is hidden on a hardware workspace', () => {
    expect(plan(s.saved(), { kind: 'exportCard' }, {})).toEqual(
      inquiry('destination', { purpose: 'export', name: 'W.img' }),
    );
    expect(kindsOf(plan(s.saved(), { kind: 'exportCard' }, { destination: '/o.img' }))).toEqual(['exportCard', 'note']);
    expect(stepsOf(plan(s.savedRunning(), { kind: 'exportCard' }, { destination: '/o.img' }))[0]).toMatchObject({
      kind: 'persist',
      target: 'working',
      capture: 'overlay',
    });
    expect(plan(s.hardwareOnly(), { kind: 'exportCard' }, {})).toEqual(hidden);
    expect(plan(s.hardwareOnly(), replace('image'), {})).toEqual(hidden);
  });
});
describe('the commit step', () => {
  const commitOf = (outcome: Outcome) => {
    const made = planOf(outcome);
    return made.commit === undefined ? undefined : made.steps[made.commit]?.kind;
  };

  test('is named by the plan: where the document transition happens, however many steps come before it', () => {
    expect([
      commitOf(plan(s.saved(), { kind: 'close' }, {})),
      commitOf(plan(s.savedRunning(), { kind: 'close' }, { leave: 'save' })),
      commitOf(plan(s.savedRunning(), { kind: 'close' }, { leave: 'discard' })),
      commitOf(plan(s.saved(), { kind: 'open' }, { path: '/o', opened: workspace(savedDoc()) })),
      commitOf(plan(s.saved(), { kind: 'quit' }, {})),
      commitOf(plan(s.saved(), { kind: 'save' }, {})),
    ]).toEqual(['setDocument', 'setDocument', 'setDocument', 'setDocument', 'hostQuit', 'persist']);
  });

  test('a plan with no transition names none: an abort has nothing to wait for and nothing is cleaned up', () => {
    expect([
      commitOf(plan(s.saved(), { kind: 'start' }, {})),
      commitOf(plan(s.saved(), { kind: 'rename', name: 'X' }, {})),
      commitOf(plan(s.savedRunning(), { kind: 'revert' }, { confirm: true })),
    ]).toEqual([undefined, undefined, undefined]);
  });
});

describe('document facts from the documents', () => {
  const saved = savedDoc();
  const checkpoint = { ...saved.emulator!, card: { ...saved.emulator!.card, checkpoint: 'cp' } };
  const from = (current: typeof saved) => documentFactsOf({ current, saved, opened: saved, slot: false });

  test("only the user's fields are an edit: a running state or a checkpoint is not", () => {
    expect(from(saved)).toMatchObject({ edited: false, newer: false, openedEdited: false });
    expect(from({ ...saved, name: 'Other' })).toMatchObject({ edited: true, newer: true, openedEdited: true });
    expect(from({ ...saved, emulator: checkpoint })).toMatchObject({ edited: false, newer: true, openedEdited: false });
  });
});

describe('the notice of a failed job', () => {
  test('the plan of a job clears it first; the autosave, a pure edit and a quit leave it', () => {
    const first = (outcome: Outcome) => planOf(outcome).steps[0]?.kind;
    expect(first(plan(s.saved(), { kind: 'save' }, {}))).toBe('clearNotice');
    expect(first(plan(s.saved(), { kind: 'start' }, {}))).toBe('clearNotice');
    expect(first(plan(s.savedEdited(), { kind: 'autosave', why: 'tick' }, {}))).toBe('persist');
    expect(first(plan(s.saved(), { kind: 'rename', name: 'N' }, {}))).toBe('edit');
    expect(first(plan(s.saved(), { kind: 'quit' }, {}))).toBe('hostQuit');
  });
});

describe('DSP selection', () => {
  const module = (id: string): Command => ({ kind: 'dspModule', module: id });
  const report = (id: string): Command => ({
    kind: 'dspReport',
    module: id,
    source: { kind: 'folder', path: '/r' } as never,
  });

  test('a module ID like author/name is an edit, with its report copied first when there is one', () => {
    expect(stepsOf(plan(s.saved(), module('me/echo'), {}))).toEqual([
      { kind: 'edit', edit: { edit: 'dspModule', module: 'me/echo' } },
    ]);
    expect(kindsOf(plan(s.saved(), report('me/echo'), {}))).toEqual(['copyDspReport', 'edit', 'note']);
  });

  test('anything else is refused as invalid with the reason, before any effect, and explain says so', () => {
    const refused = { kind: 'refused', why: 'invalid', reason: 'Use a lowercase module ID like author/name.' };
    for (const bad of ['', 'Me/Echo', 'echo']) {
      expect(plan(s.saved(), module(bad), {})).toEqual(refused);
      expect(plan(s.saved(), report(bad), {})).toEqual(refused);
    }
    expect(explain(s.saved(), module('Me/Echo'))).toEqual({
      visible: true,
      enabled: false,
      reason: refused.reason,
    });
  });

  test('before the first workspace the command waits for it, whatever its module', () => {
    expect(plan(s.starting(), module('Me/Echo'), {})).toMatchObject({ why: 'wait' });
  });
});
