// The session planner's rules for the emulator and the target, as a table. No fakes: the planner is a pure function.
import { describe, expect, test } from 'vitest';
import type { Command } from '../src/session/command';
import { explain, plan } from '../src/session/planner';
import {
  documentFacts,
  facts,
  hardwareDoc,
  kindsOf,
  planOf,
  savedDoc,
  situations as s,
  stepsOf,
} from './fixtures/session-facts';
import { EMULATOR_JOB, LIBRARY_JOB } from '../src/session/resources';

const hidden = { kind: 'refused', why: 'hidden' };
const cancelled = { kind: 'refused', why: 'cancelled' };
const inquiry = (ask: string, rest: object = {}) => ({ kind: 'inquiry', ask, ...rest });
const boot = (file: string) => ({ kind: 'boot', why: 'Workspace started at', text: `Loading ${file}…` });
const reboot = (how: string, why: string) => ({ kind: 'reboot', how, why, text: 'Loading os.syx…' });
const mount = { kind: 'mount', text: 'Mounting card…' };
const emulatorTarget = { kind: 'selectTarget', target: { kind: 'emulator' } };

describe('the emulator', () => {
  test('Start mounts the card, selects the emulator and boots; it applies only to an emulator workspace with no card', () => {
    expect(stepsOf(plan(s.saved(), { kind: 'start' }, {}))).toEqual([mount, emulatorTarget, boot('os.syx')]);
    expect(plan(s.savedRunning(), { kind: 'start' }, {})).toEqual(hidden);
    expect(plan(facts({ ...s.saved(), card: 'starting' }), { kind: 'start' }, {}), 'while the card boots').toEqual(
      hidden,
    );
    expect(
      plan(facts({ ...s.emptySlot(), card: 'starting' }), { kind: 'setUpEmulator' }, {}),
      'while it boots',
    ).toEqual(hidden);
    expect(plan(s.hardwareOnly(), { kind: 'start' }, {})).toEqual(hidden);
    expect(plan(s.emptySlot(), { kind: 'start' }, {})).toEqual(hidden);
    expect(
      plan(facts({ appTarget: { kind: 'midi', port: 'USB' } }), { kind: 'start' }, {}),
      'a device is the target',
    ).toEqual(hidden);
  });

  test('Revert confirms, then stops the card and starts it again; hidden on a hardware workspace or with no card', () => {
    expect(plan(s.savedRunning(), { kind: 'revert' }, {})).toEqual(
      inquiry('confirm', { message: 'Revert to the checkpoint? Card changes are lost.', action: 'Revert' }),
    );
    expect(plan(s.savedRunning(), { kind: 'revert' }, { confirm: false })).toEqual(cancelled);
    expect(kindsOf(plan(s.savedRunning(), { kind: 'revert' }, { confirm: true }))).toEqual([
      'stop',
      'mount',
      'selectTarget',
      'boot',
    ]);
    expect(plan(s.hardwareOnly(), { kind: 'revert' }, {})).toEqual(hidden);
    expect(plan(s.saved(), { kind: 'revert' }, {})).toEqual(hidden);
  });

  test('the run controls are the emulator target and nothing else: no card is needed, and a device target hides them', () => {
    // as RunControls: Reload and Cold Boot need a firmware file; an emulator that does not run is started from the document, one that runs loads again
    expect(stepsOf(plan(s.saved(), { kind: 'reload', cold: false }, {}))).toEqual([
      { kind: 'mount', text: 'Mounting card…' },
      { kind: 'selectTarget', target: { kind: 'emulator' } },
      { kind: 'boot', why: 'Reloaded at', text: 'Loading os.syx…' },
    ]);
    expect(stepsOf(plan(s.saved(), { kind: 'reload', cold: true }, {}))).toEqual([
      { kind: 'mount', text: 'Mounting card…' },
      { kind: 'selectTarget', target: { kind: 'emulator' } },
      { kind: 'boot', why: 'Cold boot at', cold: true, text: 'Loading os.syx…' },
    ]);
    expect(stepsOf(plan(s.savedRunning(), { kind: 'reload', cold: false }, {}))).toEqual([
      { kind: 'preserve' },
      reboot('reload', 'Reloaded at'),
    ]);
    expect(stepsOf(plan(s.savedRunning(), { kind: 'reload', cold: true }, {}))[1]).toEqual(
      reboot('cold', 'Cold boot at'),
    );
    expect(stepsOf(plan(s.slotRunning(), { kind: 'rebuildModules' }, {}))).toEqual([
      { kind: 'rebuild', text: 'Reloading modules…' },
    ]);
    expect(plan(s.hardwareOnly(), { kind: 'reload', cold: false }, {})).toEqual(hidden);
    expect(plan(s.hardwareOnly(), { kind: 'rebuildModules' }, {})).toEqual(hidden);
    // each refusal says its own reason
    const unloaded = facts({ firmware: { source: false, watching: true } });
    expect(explain(unloaded, { kind: 'reload', cold: false })).toEqual({
      visible: true,
      enabled: false,
      reason: 'No firmware file is chosen.',
    });
    expect(explain(facts({ card: 'starting' }), { kind: 'reload', cold: true })).toMatchObject({
      enabled: false,
      reason: 'The emulator is starting.',
    });
    expect(explain(s.saved(), { kind: 'rebuildModules' })).toMatchObject({
      enabled: false,
      reason: 'The emulator is not running.',
    });
    expect(explain(s.savedRunning(), { kind: 'reload', cold: true }).enabled).toBe(true);
    expect(explain(s.slotRunning(), { kind: 'rebuildModules' }).enabled).toBe(true);
    // an empty workspace shows Reload too: the emulator may run without a workspace's card (the launcher loaded it), and a Cold Boot needs a card
    const launched = facts({ ...s.emptySlot(), emulatorLoaded: true });
    expect(explain(launched, { kind: 'reload', cold: false }).enabled).toBe(true);
    expect(explain(launched, { kind: 'reload', cold: true })).toMatchObject({
      enabled: false,
      reason: 'This emulator has no workspace card to cold boot.',
    });
    expect(explain(s.emptySlot(), { kind: 'reload', cold: false })).toMatchObject({
      enabled: false,
      reason: 'This workspace has no emulator to start.',
    });
    // a saved workspace pins its build: no module rebuild on a card, and the watcher reloads only the unsaved workspace that follows its file
    expect(explain(s.savedRunning(), { kind: 'rebuildModules' }).reason).toBe(
      'This workspace uses a fixed firmware build. Close it to rebuild modules.',
    );
    expect(plan(s.savedRunning(), { kind: 'sourceChanged' }, {})).toEqual(hidden);
    expect(
      plan(facts({ ...s.slotRunning(), firmware: { source: true, watching: false } }), { kind: 'sourceChanged' }, {}),
    ).toEqual(hidden);
    expect(stepsOf(plan(s.slotRunning(), { kind: 'sourceChanged' }, {})).map((step) => step.kind)).toEqual([
      'preserve',
      'refollow',
      'reboot',
    ]);
  });

  test('the Runtime and DSP ticks edit the document and restart a running workspace', () => {
    expect(stepsOf(plan(s.savedRunning(), { kind: 'setRuntime', on: false }, {}))).toEqual([
      { kind: 'edit', edit: { edit: 'runtime', on: false } },
      { kind: 'preserve' },
      reboot('reload', 'Runtime changed at'),
    ]);
    expect(stepsOf(plan(s.savedRunning(), { kind: 'setDsp', on: false }, {}))[0]).toEqual({
      kind: 'edit',
      edit: { edit: 'dsp', on: false },
    });
    expect(plan(s.saved(), { kind: 'setDsp', on: false }, {}), 'no card, no restart').toEqual(hidden);
  });

  test('Locate Firmware asks first, and Cancel changes nothing; Use Current Firmware drops the pin and starts', () => {
    expect(plan(s.saved(), { kind: 'locateFirmware' }, {})).toEqual(inquiry('firmware', { start: '/fw/os.syx' }));
    expect(plan(s.saved(), { kind: 'locateFirmware' }, { firmware: null })).toEqual(cancelled);
    expect(stepsOf(plan(s.saved(), { kind: 'locateFirmware' }, { firmware: '/new.syx' }))[0]).toEqual({
      kind: 'mount',
      replacement: '/new.syx',
      text: 'Mounting card…',
    });
    expect(kindsOf(plan(s.saved(), { kind: 'useCurrentFirmware' }, {}))).toEqual([
      'edit',
      'mount',
      'selectTarget',
      'boot',
    ]);
    expect(plan(s.savedRunning(), { kind: 'locateFirmware' }, {})).toEqual(hidden);
  });
});

describe('Set Up Emulator', () => {
  test('it applies to a workspace with no emulator section and no card, and is hidden from one that has a section', () => {
    expect(plan(s.emptySlot(), { kind: 'setUpEmulator' }, {})).toEqual(
      inquiry('firmware', { start: '/fw/current.syx' }),
    );
    expect(plan(s.hardwareOnly(), { kind: 'setUpEmulator' }, {}).kind).toBe('inquiry');
    expect(plan(s.saved(), { kind: 'setUpEmulator' }, {})).toEqual(hidden);
  });

  test('it is enabled right after the start with a device as the target and no device', () => {
    const state = facts({ ...s.emptySlot(), appTarget: { kind: 'midi', port: 'USB' } });
    expect(plan(state, { kind: 'setUpEmulator' }, {}).kind).toBe('inquiry');
  });

  test('an empty workspace takes the firmware device and the emulator as its first target, in one edit', () => {
    expect(plan(s.emptySlot(), { kind: 'setUpEmulator' }, { firmware: null })).toEqual(cancelled);
    const made = planOf(plan(s.emptySlot(), { kind: 'setUpEmulator' }, { firmware: '/fw/os.syx' }));
    expect(stepsOf(made)).toEqual([
      {
        kind: 'buildCard',
        build: { mode: 'addEmulator', path: '/fw/os.syx', runtime: true, dsp: true },
        text: 'Building card…',
      },
      { kind: 'edit', edit: { edit: 'firstEmulator' } },
      // the unsaved workspace is on disk before it boots: a page that restarts mid-boot can take the card over
      expect.objectContaining({ kind: 'persist', target: 'folder', capture: 'none' }),
      mount,
      emulatorTarget,
      boot('os.syx'),
      { kind: 'edit', edit: { edit: 'target', target: 'emulator' } },
    ]);
  });

  test('a workspace of a device adds the section; the app default of not restoring goes into the document', () => {
    const state = facts({
      ...s.hardwareOnly(),
      defaults: { runtime: true, dsp: false, restoreCheckpoint: false },
    });
    const made = planOf(plan(state, { kind: 'setUpEmulator' }, { firmware: '/fw/os.syx' }));
    expect(stepsOf(made).slice(0, 3)).toEqual([
      {
        kind: 'buildCard',
        build: { mode: 'addEmulator', path: '/fw/os.syx', runtime: true, dsp: false },
        text: 'Building card…',
      },
      { kind: 'edit', edit: { edit: 'addedEmulator' } },
      { kind: 'edit', edit: { edit: 'restoreCheckpoint', restore: false } },
    ]);
  });
});

describe('Select Target', () => {
  const pick = (port: string): Command => ({ kind: 'selectTarget', target: { kind: 'midi', port } });
  const answered = { device: { model: 'model-a' } };
  /** The read is a job of the command, so the status bar shows it from the first moment. */
  const identify = (port: string) =>
    inquiry('device', {
      port,
      job: { label: 'Selecting target', text: `Identifying the device on ${port}…`, scope: 'target' },
    });

  test('a device is identified before anything changes, in a job of the command', () => {
    expect(plan(s.saved(), pick('USB'), {})).toEqual(identify('USB'));
  });

  test('on a silent port the app target changes, the document does not, and a Log line says so', () => {
    for (const state of [s.saved(), s.emptySlot()]) {
      const made = planOf(plan(state, pick('USB'), { device: null }));
      expect(stepsOf(made)).toEqual([
        { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } },
        { kind: 'note', text: 'No device answered on USB. The workspace keeps its target.', announce: false },
      ]);
    }
  });

  test('a device of the workspace model is recorded; another model is not (the Target menu warns)', () => {
    expect(stepsOf(plan(s.saved(), pick('USB'), answered))).toEqual([
      { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } },
      { kind: 'edit', edit: { edit: 'target', target: 'hardware', port: 'USB' } },
    ]);
    expect(kindsOf(plan(s.saved(), pick('USB'), { device: { model: 'model-b' } }))).toEqual(['selectTarget']);
  });

  test("the first target of an empty workspace is the user's pick, with the model of the device", () => {
    expect(stepsOf(plan(s.emptySlot(), pick('USB'), { device: { model: 'model-b' } }))).toEqual([
      { kind: 'selectTarget', target: { kind: 'midi', port: 'USB' } },
      { kind: 'edit', edit: { edit: 'firstTarget', device: 'model-b', port: 'USB' } },
    ]);
  });

  test('a switch back to the emulator is recorded when the workspace has one; an empty workspace records nothing', () => {
    const back: Command = { kind: 'selectTarget', target: { kind: 'emulator' } };
    const onDevice = facts({
      document: documentFacts({ doc: savedDoc({ target: 'hardware', hardware: { port: 'USB' } }) }),
      appTarget: { kind: 'midi', port: 'USB' },
    });
    expect(stepsOf(plan(onDevice, back, {}))).toEqual([
      { kind: 'selectTarget', target: { kind: 'emulator' } },
      { kind: 'edit', edit: { edit: 'target', target: 'emulator' } },
    ]);
    const emptyOnDevice = facts({ ...s.emptySlot(), appTarget: { kind: 'midi', port: 'USB' } });
    expect(kindsOf(plan(emptyOnDevice, back, {}))).toEqual(['selectTarget']);
  });

  test('the target already selected needs nothing, except a device picked again for an empty workspace', () => {
    expect(stepsOf(plan(s.saved(), { kind: 'selectTarget', target: { kind: 'emulator' } }, {}))).toEqual([]);
    const connected = facts({ ...s.emptySlot(), appTarget: { kind: 'midi', port: 'USB' } });
    expect(plan(connected, pick('USB'), {})).toEqual(identify('USB'));
  });
});

describe('devices that connect and leave', () => {
  const connected: Command = { kind: 'deviceConnected', device: 'model-a', at: '2026-12-04T10:00:00.000Z' };
  const onDevice = facts({
    document: documentFacts({ doc: hardwareDoc() }),
    appTarget: { kind: 'midi', port: 'USB' },
  });

  test('a device of the workspace model is recorded as last seen, and nothing else of the document changes', () => {
    expect(plan(onDevice, connected, {})).toEqual(inquiry('device'));
    const made = planOf(plan(onDevice, connected, { device: { model: 'model-a', os: '1.17', runtime: 'rt' } }));
    expect(stepsOf(made)).toEqual([
      { kind: 'edit', edit: { edit: 'lastSeen', seen: { os: '1.17', runtime: 'rt', at: '2026-12-04T10:00:00.000Z' } } },
    ]);
  });

  test('a device of another model is not the workspace device: the event does not apply', () => {
    expect(plan(onDevice, { ...connected, device: 'model-b' }, {})).toEqual(hidden);
  });

  test('another model, or what the document has already, records nothing', () => {
    expect(plan(onDevice, connected, { device: { model: 'model-b' } })).toMatchObject({ why: 'dropped' });
    const seen = { os: '1.17', at: '2026-12-01T00:00:00.000Z' };
    const known = facts({
      document: documentFacts({ doc: hardwareDoc({ hardware: { port: 'USB', lastSeen: seen } }) }),
      appTarget: { kind: 'midi', port: 'USB' },
    });
    expect(plan(known, connected, { device: { model: 'model-a', os: '1.17' } })).toMatchObject({ why: 'dropped' });
    expect(plan(onDevice, connected, { device: null })).toMatchObject({ why: 'dropped' });
  });

  test('a device that connects never gives an empty workspace a target, and does nothing to an emulator workspace', () => {
    expect(plan(facts({ ...s.emptySlot(), appTarget: { kind: 'midi', port: 'USB' } }), connected, {})).toEqual(hidden);
    expect(plan(s.saved(), connected, {})).toEqual(hidden);
  });
});

describe('Update Card Modules', () => {
  const update = { kind: 'updateCardModules' } as const;
  const stale = { update: ['a/pluck'], noSource: ['modules/fx/b-gone.dkm'] };
  const running = (patch: Parameters<typeof facts>[0] = {}) => facts({ ...s.savedRunning(), stale, ...patch });

  test('installs the library modules the runtime refused, in one step', () => {
    expect(stepsOf(plan(running(), update, {}))).toEqual([
      { kind: 'installModules', ids: ['a/pluck'], text: 'Updating card modules…' },
    ]);
  });

  test('waits, with a reason, when nothing was refused as stale or only files with no library entry were', () => {
    expect(explain(s.savedRunning(), update)).toMatchObject({
      enabled: false,
      reason: expect.stringContaining('No card module'),
    });
    expect(explain(running({ stale: { update: [], noSource: ['modules/fx/b-gone.dkm'] } }), update).enabled).toBe(
      false,
    );
  });

  test('waits while the card boots or another emulator job holds it', () => {
    expect(explain(facts({ ...s.booting(), stale }), update).enabled).toBe(false);
    const held = running({ holds: [{ label: 'Reloading emulator', cancellable: true, claims: EMULATOR_JOB }] });
    expect(explain(held, update)).toMatchObject({ enabled: false, holder: 'Reloading emulator' });
    // a library job leaves the emulator alone
    expect(
      explain(running({ holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }] }), update).enabled,
    ).toBe(true);
  });

  test('applies only while the emulator is the target', () => {
    expect(plan(running({ appTarget: { kind: 'midi', port: 'USB' } }), update, {})).toEqual(hidden);
  });
});
