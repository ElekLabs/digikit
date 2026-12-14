// Facts and documents for the session planner tests, written by hand: the planner reads plain data, so a test needs no fakes.
import type { SavedWorkspace, WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { Outcome, Plan } from '../../src/session/plan';
import { NO_STALE_MODULES, type StaleModules } from '@digi/workbench-core/modules/stale-modules.ts';
import type { NativeFacts } from '../../src/session/target/target';
import { deviceFacts } from '../../src/session/target/device';
import { claimsOfCommand } from '../../src/session/planner';
import { BOOTING } from '../../src/session/resources';
import { emulatorFacts } from '../../src/session/target/emulator';
import type { DocumentFacts, RunFacts, SessionFacts } from '../../src/session/session-state';
import { LIBRARY_JOB } from '../../src/session/resources';

export const emulator = {
  firmware: { path: '/fw/os.syx', sha256: 'a'.repeat(64), runtime: true, dsp: true, imageSha256: null },
  restoreCheckpoint: true,
  card: { origin: 'built' as const, checkpoint: null },
};

/** A saved emulator workspace's document. */
export const savedDoc = (patch: Partial<WorkspaceDocument> = {}): WorkspaceDocument => ({
  schema: 'dk.workspace/3',
  id: 'w',
  name: 'W',
  device: 'model-a',
  target: 'emulator',
  emulator,
  ...patch,
});
/** An empty workspace: no device, no target. */
export const emptyDoc = (patch: Partial<WorkspaceDocument> = {}): WorkspaceDocument => ({
  schema: 'dk.workspace/3',
  id: 'slot',
  name: 'Untitled Workspace',
  ...patch,
});
/** A workspace of a device and no emulator section. */
export const hardwareDoc = (patch: Partial<WorkspaceDocument> = {}): WorkspaceDocument =>
  savedDoc({ target: 'hardware', hardware: { port: 'USB' }, emulator: undefined, ...patch });

export const workspace = (document: WorkspaceDocument, root = '/ws/w'): SavedWorkspace => ({ root, document });

export const documentFacts = (patch: Partial<DocumentFacts> = {}): DocumentFacts => ({
  doc: savedDoc(),
  slot: false,
  edited: false,
  newer: false,
  openedEdited: false,
  recoveryOffered: false,
  ...patch,
});

/** A run in flight: it holds what its command holds, and only the emulator's life while it boots. */
export const run = (patch: Partial<RunFacts> = {}): RunFacts => {
  const made = {
    command: 'save' as const,
    label: 'Saving workspace',
    background: false,
    asking: false,
    booting: false,
    leaves: false,
    ...patch,
  };
  return { ...made, claims: patch.claims ?? (made.booting ? BOOTING : claimsOfCommand(made.command)) };
};

/** The facts of an open, idle session on a clean saved emulator workspace with no card. */
export const facts = (
  patch: Partial<SessionFacts> & { native?: NativeFacts; stale?: StaleModules } = {},
): SessionFacts => {
  const { native, stale, ...rest } = patch;
  const base = {
    state: { kind: 'open' },
    document: documentFacts(),
    slotRoot: '/state/unsaved',
    card: 'off',
    firmware: { source: true, started: false, watching: true },
    emulatorLoaded: false,
    holds: [],
    appTarget: { kind: 'emulator' },
    appFirmware: '/fw/current.syx',
    defaults: { runtime: true, dsp: true, restoreCheckpoint: true },
    ...rest,
  } as Omit<SessionFacts, 'targets'>;
  // what the targets declare of the document and the app's target: the targets' own functions, so a test cannot disagree with them. A card that
  // starts is booting; so is a run that boots one (a reload of a mounted card)
  const running = 'run' in base.state ? base.state.run : undefined;
  return {
    ...base,
    targets: {
      emulator: emulatorFacts(base.document?.doc, base.appTarget, {
        active: base.card !== 'off',
        booting: base.card === 'starting' || !!running?.booting,
        mounted: base.card === 'mounted',
        loaded: base.emulatorLoaded,
        native: native ?? { booting: false },
        staleModules: stale ?? NO_STALE_MODULES,
      }),
      device: deviceFacts(base.document?.doc, base.appTarget),
    },
  };
};

/** Firmware reports a started workspace boot. */
const started = { source: true, started: true, watching: true };

/** The named situations of the table. */
export const situations = {
  starting: () => facts({ state: { kind: 'starting' }, document: undefined }),
  emptySlot: () => facts({ document: documentFacts({ doc: emptyDoc(), slot: true }) }),
  /** The slot with an emulator and a running card. */
  slotRunning: () =>
    facts({
      document: documentFacts({ doc: savedDoc({ id: 'slot', name: 'Untitled Workspace' }), slot: true }),
      card: 'mounted',
      firmware: started,
      emulatorLoaded: true,
    }),
  /** A command that has only asked so far: the draft dialog is open, or the Save and Don't Save question. */
  asking: () =>
    facts({ state: { kind: 'open', run: run({ command: 'new', label: 'the open question', asking: true }) } }),
  /** The slot the user renamed: it holds something. */
  slotEdited: () =>
    facts({
      document: documentFacts({ doc: emptyDoc({ name: 'Mine' }), slot: true, edited: true, openedEdited: true }),
    }),
  saved: () => facts(),
  savedEdited: () => facts({ document: documentFacts({ edited: true, newer: true }) }),
  savedRunning: () => facts({ card: 'mounted', firmware: started, emulatorLoaded: true }),
  savedHeld: () => facts({ holds: [{ label: 'Uploading', cancellable: false, claims: LIBRARY_JOB }] }),
  hardwareOnly: () =>
    facts({ document: documentFacts({ doc: hardwareDoc() }), appTarget: { kind: 'midi', port: 'USB' } }),
  /** A boot is running. */
  booting: () =>
    facts({
      state: {
        kind: 'open',
        run: run({ command: 'start', label: 'Starting emulator', booting: true }),
      },
      card: 'starting',
    }),
  /** A user command that has acted and is not a boot. */
  afterCommit: () =>
    facts({
      state: { kind: 'open', run: run({ command: 'open', label: 'Opening workspace', leaves: true }) },
    }),
  quitting: () => facts({ state: { kind: 'quitting' } }),
};

export function planOf(outcome: Outcome): Plan {
  if (outcome.kind !== 'plan') throw new Error(`expected a plan, got ${JSON.stringify(outcome)}`);
  return outcome;
}
/** The steps a plan performs: the notice of a failed job goes first in every job but the autosave's (`clearsNotice` tests that decision). */
export const stepsOf = (outcome: Outcome) =>
  planOf(outcome).steps.filter((step, index) => !(index === 0 && step.kind === 'clearNotice'));
export const kindsOf = (outcome: Outcome) => stepsOf(outcome).map((step) => step.kind);
