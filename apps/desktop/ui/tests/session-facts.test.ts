// `facts` is a read of the live owners into plain data, and `holds` the one list of what holds the workspace: both on fakes.
import { createSignal } from 'solid-js';
import { expect, test } from 'vitest';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import { createWorkspaceDocument } from '../src/workspace/workspace-document';
import { run as fixtureRun } from './fixtures/session-facts';
import { holds } from '../src/session/holds';
import { SESSION } from '../src/session/jobs';
import { NO_STALE_MODULES } from '@digi/workbench-core/modules/stale-modules.ts';
import { facts, type FactsDeps } from '../src/session/session-state';
import { savedDoc, workspace } from './fixtures/session-facts';
import { EMULATOR_JOB, LIBRARY_JOB, SWITCHING } from '../src/session/resources';

function deps(patch: Partial<FactsDeps> = {}) {
  const document = createWorkspaceDocument();
  const [card, setCard] = createSignal<string>();
  const made: FactsDeps = {
    document,
    queue: { run: () => undefined, next: () => undefined, sides: () => [] },
    targets: () => ({
      emulator: {
        declared: false,
        selected: true,
        active: false,
        booting: false,
        lifecycle: 'stopped',
        native: { booting: false },
        staleModules: NO_STALE_MODULES,
      },
      device: { declared: false, selected: false, active: false, booting: false },
    }),
    quitting: () => false,
    slot: () => false,
    slotRoot: () => '/state/unsaved',
    card,
    cardStarting: () => false,
    copied: () => undefined,
    recoveryOffered: () => false,
    holds: () => [],
    target: () => ({ kind: 'emulator' }),
    firmware: {
      source: () => '/fw/os.syx',
      status: () => undefined,
      watching: () => true,
      emulatorLoaded: () => false,
      defaultRuntime: () => true,
      defaultDsp: () => false,
      defaultRestore: () => true,
    },
    ...patch,
  };
  return { document, setCard, made };
}

test('before the first workspace the state is starting and there is no document', () => {
  const read = facts(deps().made);
  expect(read.state).toEqual({ kind: 'starting' });
  expect(read.document).toBeUndefined();
});

test('an open workspace is mapped from the document owner, the slot, the card and the recovery offer', () => {
  const { document, setCard, made } = deps({ slot: () => true, recoveryOffered: () => true });
  document.open(workspace(savedDoc()));
  document.edit((doc) => ({ ...doc, name: 'Renamed' }));
  setCard('/card.img');
  const read = facts(made);
  expect(read.state).toEqual({ kind: 'open' });
  expect(read.document).toEqual({
    doc: expect.objectContaining({ name: 'Renamed' }),
    slot: true,
    edited: true,
    newer: true,
    openedEdited: true,
    recoveryOffered: true,
  });
  expect(read.card).toBe('mounted');
});

test('the firmware, target and defaults are read as plain values', () => {
  const read = facts(
    deps({
      holds: () => [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }],
      target: () => ({ kind: 'midi', port: 'USB' }),
      firmware: {
        source: () => undefined,
        status: () => ({}),
        watching: () => false,
        emulatorLoaded: () => true,
        defaultRuntime: () => false,
        defaultDsp: () => true,
        defaultRestore: () => false,
      },
    }).made,
  );
  expect(read).toMatchObject({
    firmware: { source: false, started: true, watching: false },
    emulatorLoaded: true,
    holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }],
    appTarget: { kind: 'midi', port: 'USB' },
    appFirmware: null,
    defaults: { runtime: false, dsp: true, restoreCheckpoint: false },
  });
  expect(facts(deps().made).appFirmware).toBe('/fw/os.syx');
});

test('holds list every running job, the emulator first, and a switch or a recording as one more', async () => {
  const jobs = createJobs();
  const [switching, setSwitching] = createSignal(false);
  const [recording, setRecording] = createSignal(false);
  const read = () => holds({ switching, jobs, recording, selected: () => 'emulator' });
  expect(read()).toEqual([]);

  const release: (() => void)[] = [];
  const hold = () => new Promise<void>((resolve) => release.push(resolve));
  const library = jobs.runJob('Uploading', { group: 'library' }, hold);
  const emulator = jobs.runJob('Loading', { group: 'emulator', cancel: () => {} }, hold);
  expect(read()).toEqual([
    { label: 'Loading', job: expect.any(Number), cancellable: true, claims: EMULATOR_JOB }, // a job on the emulator blocks the commands that act on it
    { label: 'Uploading', job: expect.any(Number), cancellable: false, claims: LIBRARY_JOB },
  ]);

  // a job the session opened is its own run's state, not another owner's hold
  const own = jobs.runJob('Saving workspace', { group: 'target', owner: SESSION }, hold);
  expect(read()).toHaveLength(2);

  setSwitching(true);
  setRecording(true);
  // a switch settles both; a recording holds the workspace and leaves the emulator alone
  expect(read().slice(2)).toEqual([
    { label: 'the running job', cancellable: false, claims: SWITCHING },
    { label: 'the running job', cancellable: false, claims: LIBRARY_JOB },
  ]);
  release.forEach((done) => done());
  await Promise.all([library, emulator, own]);
  expect(read(), 'the switch and the recording are still there').toHaveLength(2);
});

test('the queue, the quit, a booting card and the working copy are read into the state and the document', () => {
  const run = fixtureRun();
  const side = fixtureRun({ label: 'Saving workspace' });
  const { document, made } = deps({
    queue: { run: () => run, next: () => 'quit', sides: () => [side] },
    cardStarting: () => true,
    copied: () => ({ digest: 'd1' }),
  });
  expect(facts(made).state, 'a run before the first workspace').toEqual({
    kind: 'starting',
    run,
    next: 'quit',
    sides: [side],
  });
  document.open(workspace(savedDoc()));
  const read = facts(made);
  expect(read.state).toEqual({ kind: 'open', run, next: 'quit', sides: [side] });
  expect(read.card).toBe('starting');
  expect(read.document?.copied).toEqual({ digest: 'd1' });
  expect(facts(deps({ quitting: () => true }).made).state).toEqual({ kind: 'quitting' });
});
