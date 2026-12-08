// The session planner as a table, for creating workspaces: New, a new firmware and Change Firmware (facts x command x answers -> steps, an inquiry,
// or a refusal). The others are in session-planner*.test.ts. No fakes: the planner is a pure function.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { plan } from '../src/session/planner';
import { kindsOf, planOf, situations as s, stepsOf } from './fixtures/session-facts';

const refusal = (why: string, reason?: string) => ({ kind: 'refused', why, ...(reason && { reason }) });
const inquiry = (ask: string, rest: object = {}) => ({ kind: 'inquiry', ask, ...rest });
const leaveQuestion = (name: string, gerund: string) =>
  inquiry('leave', {
    message: `Save changes to ${name} before ${gerund}? Unsaved changes are lost.`,
    save: 'Save',
    discard: "Don't Save",
  });

describe('New Workspace: the dialog first, no effect until Create', () => {
  const emulatorDraft = { kind: 'emulator', firmware: '/fw/os.syx', name: 'Mine', saveTo: 'slot' } as const;

  test('the draft is the first and only question until it is answered; Cancel ends it', () => {
    expect(plan(s.savedEdited(), { kind: 'new' }, {})).toEqual(inquiry('draft'));
    expect(plan(s.savedEdited(), { kind: 'new' }, { draft: null })).toEqual(refusal('cancelled'));
  });

  test('then the leave question, and only then steps; the new workspace is built before the old one is touched', () => {
    const draft = { draft: emulatorDraft };
    expect(plan(s.savedEdited(), { kind: 'new' }, draft)).toEqual(leaveQuestion('W', 'opening another workspace'));
    const made = planOf(plan(s.savedEdited(), { kind: 'new' }, { ...draft, leave: 'discard' }));
    expect(stepsOf(made).map((step) => step.kind)).toEqual([
      'create',
      'setDocument',
      'discardWorking',
      'edit',
      'mount',
      'selectTarget',
      'boot',
    ]);
    expect(made.steps[made.commit!]?.kind, 'the leave is committed by the switch').toBe('setDocument');
  });

  test('a folder asks for the destination first, and creates there', () => {
    const draft = { ...emulatorDraft, saveTo: 'folder' } as const;
    expect(plan(s.saved(), { kind: 'new' }, { draft })).toEqual(
      inquiry('destination', { purpose: 'save', name: 'Mine' }),
    );
    expect(plan(s.saved(), { kind: 'new' }, { draft, destination: null })).toEqual(refusal('cancelled'));
    const made = planOf(plan(s.saved(), { kind: 'new' }, { draft, destination: '/ws/mine' }));
    expect(made.label).toBe('Creating workspace');
    expect(stepsOf(made)[0]).toMatchObject({
      kind: 'create',
      spec: { kind: 'folder', destination: '/ws/mine', name: 'Mine', firmware: '/fw/os.syx', runtime: true, dsp: true },
    });
    expect(stepsOf(made).at(-1)).toEqual({ kind: 'note', text: 'Saved.', announce: true });
  });

  test('a hardware workspace identifies the device and takes its model; a silent port refuses with the reason', () => {
    const draft = { kind: 'hardware', port: 'USB', name: 'Rig', saveTo: 'slot' } as const;
    expect(plan(s.saved(), { kind: 'new' }, { draft })).toEqual(inquiry('device', { port: 'USB' }));
    expect(plan(s.saved(), { kind: 'new' }, { draft, device: null })).toEqual(
      refusal('wait', 'No device answered on USB.'),
    );
    const made = planOf(plan(s.saved(), { kind: 'new' }, { draft, device: { model: 'model-b' } }));
    expect(stepsOf(made)[0]).toMatchObject({
      kind: 'create',
      spec: { kind: 'unsavedHardware', model: 'model-b', port: 'USB' },
    });
  });
});

describe('a new firmware makes a new unsaved workspace', () => {
  const command: Command = { kind: 'newFromFirmware', path: '/fw/new.syx', name: 'Mine' };
  const unsaved = {
    kind: 'create',
    spec: { kind: 'unsaved', firmware: '/fw/new.syx', runtime: true, dsp: true },
    text: 'Building card…',
  };

  test('it replaces the slot without a question when its card did not change', () => {
    // the read is a job of its own from the first moment, named as the command is: its steps then run in it
    expect(plan(s.slotRunning(), command, {})).toEqual({
      ...inquiry('cardChange'),
      job: { label: 'Opening new.syx', text: 'Checking the current workspace…' },
    });
    const made = planOf(plan(s.slotRunning(), command, { cardChange: null }));
    expect(stepsOf(made)).toEqual([
      unsaved,
      { kind: 'stop', text: 'Closing the previous workspace…' },
      { kind: 'setDocument', take: 'create' },
      { kind: 'edit', edit: { edit: 'name', name: 'Mine' } },
      { kind: 'mount', text: 'Mounting card…' },
      { kind: 'selectTarget', target: { kind: 'emulator' } },
      { kind: 'boot', why: 'Workspace started at', text: 'Loading new.syx…' },
    ]);
    expect(made).toMatchObject({ label: 'Opening new.syx', leaves: true });
    expect(made.steps[made.commit!]?.kind).toBe('setDocument');
  });

  test('a changed slot card asks to replace; Cancel keeps the workspace', () => {
    const changed = { cardChange: 'abc' };
    expect(plan(s.slotRunning(), command, changed)).toEqual(
      inquiry('confirm', {
        message: 'Replace this workspace? Unsaved card changes are lost.',
        action: 'Replace Workspace',
      }),
    );
    expect(plan(s.slotRunning(), command, { ...changed, confirm: false })).toEqual(refusal('cancelled'));
    expect(plan(s.slotRunning(), command, { ...changed, confirm: true }).kind).toBe('plan');
  });

  test('a saved workspace asks to save; the slot without a card is replaced and not written', () => {
    expect(plan(s.savedRunning(), command, {})).toEqual(leaveQuestion('W', 'replacing it'));
    expect(kindsOf(plan(s.emptySlot(), command, {}))).not.toContain('persist');
  });
});

describe('Change Firmware', () => {
  test('with a workspace running it makes a new unsaved workspace (the saved one is not swapped)', () => {
    expect(plan(s.savedRunning(), { kind: 'changeFirmware' }, {})).toEqual(
      inquiry('firmware', { start: '/fw/current.syx' }),
    );
    expect(plan(s.savedRunning(), { kind: 'changeFirmware' }, { firmware: null })).toEqual(refusal('cancelled'));
    expect(plan(s.savedRunning(), { kind: 'changeFirmware' }, { firmware: '/fw/new.syx' })).toEqual(
      leaveQuestion('W', 'replacing it'),
    );
    const made = planOf(
      plan(s.savedRunning(), { kind: 'changeFirmware' }, { firmware: '/fw/new.syx', leave: 'discard' }),
    );
    expect(stepsOf(made)[0]).toMatchObject({ kind: 'create', spec: { kind: 'unsaved', firmware: '/fw/new.syx' } });
    expect(stepsOf(made).map((step) => step.kind)).toContain('stop');
  });

  test('with no card it mounts the document on the new file, starting where the pin is', () => {
    expect(plan(s.saved(), { kind: 'changeFirmware' }, {})).toEqual(inquiry('firmware', { start: '/fw/os.syx' }));
    const made = planOf(plan(s.saved(), { kind: 'changeFirmware' }, { firmware: '/fw/new.syx' }));
    expect(stepsOf(made)).toEqual([
      { kind: 'mount', replacement: '/fw/new.syx', text: 'Mounting card…' },
      { kind: 'selectTarget', target: { kind: 'emulator' } },
      { kind: 'boot', why: 'Workspace started at', text: 'Loading new.syx…' },
    ]);
  });
});
