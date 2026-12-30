// The session's wiring harness: a full session on a fake host, firmware, jobs and storage. The tests drive it through `submit`; `workspace` names
// each command the way the menus do, so a case reads as the user's step. Shared by session.test.ts, session-run.test.ts and the card flows.
import {
  emulatorOf,
  type SavedWorkspace,
  type WorkspaceCapture,
  type WorkspaceHost,
  type WorkspaceMount,
} from '@digi/workbench-core/host/workspace.ts';
import { memoryKeyValue } from '@digi/workbench-core/storage.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import { createEffect, createRoot, createSignal } from 'solid-js';
import { onTestFinished, vi } from 'vitest';
import type { HardwareFacts, LeaveChoice } from '../../src/workspace/workspace-decisions';
import type { WorkspaceLayout } from '../../src/workspace/workspace-layout';
import { createWorkspaceDocument } from '../../src/workspace/workspace-document';
import type { SlowChoice } from '../../src/session/queue';
import type { Command, Draft } from '../../src/session/command';
import { createWorkspaceSession, type WorkspaceSession } from '../../src/session/session';
import { createWorkspaces } from '../../src/workspace/workspaces';
import { createJobs } from '@digi/workbench-core/jobs/jobs.ts';
import type { JobLogLine, JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import type { LoadResult, LoadSpec } from '../../src/emulator/firmware';
import type { PrepareCard } from '../../src/firmware/card-prepare';
import { createNotices } from '../../src/notices/notices';
import { NOTICE } from '../../src/session/view';
import { holds as holdsOf } from '../../src/session/holds';
import type { Hold } from '../../src/session/session-state';
import { LIBRARY_JOB } from '../../src/session/resources';

/** The session with the menus' names for its commands: each submits the command and answers whether it ran to its end. */
/** What a load that ran the card reports: a cold boot of a card with nothing to install, or a resume of its checkpoint. */
export const ranCard = (
  how: { resumed?: boolean; installed?: boolean; setup?: Extract<LoadResult, { kind: 'running' }>['setup'] } = {},
): Extract<LoadResult, { kind: 'running' }> => ({
  kind: 'running',
  outcome: how.resumed ? { kind: 'resumed' } : { kind: 'cold', reason: 'no checkpoint', dropToken: false },
  setup: how.setup ?? (how.installed ? 'installed' : 'done'),
});

export function verbs(session: WorkspaceSession) {
  const ran = async (command: Command) => (await session.submit(command)).kind === 'done';
  return {
    ...session,
    open: (root?: string) => ran({ kind: 'open', ...(root && { root }) }),
    save: () => ran({ kind: 'save' }),
    saveAs: () => ran({ kind: 'saveAs' }),
    close: () => ran({ kind: 'close' }),
    newWorkspace: () => ran({ kind: 'new' }),
    setUpEmulator: () => ran({ kind: 'setUpEmulator' }),
    start: () => ran({ kind: 'start' }),
    useCurrentFirmware: () => ran({ kind: 'useCurrentFirmware' }),
    locate: () => ran({ kind: 'locateFirmware' }),
    revert: () => ran({ kind: 'revert' }),
    revealCard: () => ran({ kind: 'revealCard' }),
    replaceCard: (source: 'image' | 'folder') => ran({ kind: 'replaceCard', source }),
    exportCard: () => ran({ kind: 'exportCard' }),
    restoreRecovery: () => ran({ kind: 'restoreRecovery' }),
    discardRecovery: () => ran({ kind: 'discardRecovery' }),
    setName: (name: string) => void session.submit({ kind: 'rename', name }),
    pickTarget: (target: Target) => ran({ kind: 'selectTarget', target }),
  };
}

/** Settles when the New Workspace dialog opens: the question of the New command is pending (an effect of the dialog's state, not a poll). */
export function dialogOpen(workspace: Pick<WorkspaceSession, 'draft'>): Promise<void> {
  return new Promise<void>((resolve) =>
    createRoot((dispose) =>
      createEffect(() => {
        if (!workspace.draft()) return;
        dispose();
        resolve();
      }),
    ),
  );
}

export function document(root = '/workspaces/demo', name = 'Demo'): SavedWorkspace {
  return {
    root,
    document: {
      schema: 'dk.workspace/3',
      name,
      id: 'fixture',
      device: 'fixture',
      target: 'emulator',
      emulator: {
        firmware: {
          path: '/firmware.syx',
          sha256: 'a'.repeat(64),
          runtime: true,
          dsp: true,
          imageSha256: null,
        },
        restoreCheckpoint: true,
        card: { origin: 'built', checkpoint: null },
      },
    },
  };
}

/** The unsaved slot of a fresh start: no device, no target, no sections. */
export const emptySlot = (): SavedWorkspace => ({
  root: '/state/unsaved',
  document: { schema: 'dk.workspace/3', id: 'slot', name: 'Untitled Workspace' },
});

export const launch = { loaded: false, syx: null, card: null, runtime: null };

/** The app's start with no last workspace (Start emulator when the app opens off): it opens the unsaved workspace. */
export const started = async (made: ReturnType<typeof setup>, loadOnStart = false) => {
  await made.workspace.startup(launch, loadOnStart);
  return made;
};

export const CARD = '/private/card.img';

/** The New Workspace dialog: the command asks its question, the dialog's Create answers it. Settles when the command ended. */
export async function newWorkspaceWith(workspace: ReturnType<typeof setup>['workspace'], draft: Draft) {
  const done = workspace.newWorkspace();
  await dialogOpen(workspace);
  workspace.answerDraft(draft);
  return done;
}

/** The dialog's Emulator kind. */
export const createEmulator = (
  workspace: ReturnType<typeof setup>['workspace'],
  firmware: string,
  saveTo: 'folder' | 'slot',
  name: string,
) => newWorkspaceWith(workspace, { kind: 'emulator', firmware, saveTo, name });

/** The dialog's Hardware kind. */
export const createHardware = (
  workspace: ReturnType<typeof setup>['workspace'],
  port: string,
  saveTo: 'folder' | 'slot',
  name: string,
) => newWorkspaceWith(workspace, { kind: 'hardware', port, saveTo, name });

/** What another owner's job holds: the session's `holds`. */
export const uploading: Hold = { label: 'Uploading', cancellable: false, claims: LIBRARY_JOB };

/** The answer of a mount of `workspace`'s document: the card and where its firmware file is. */
export const mounted = (workspace: SavedWorkspace): WorkspaceMount => ({
  card: CARD,
  firmwarePath: workspace.document.emulator?.firmware.path ?? '',
});

/** The persists a host was asked for, to the folder or to the working folder (the recovery copy). */
export const writes = (host: { persist: { mock: { calls: unknown[][] } } }, target: 'folder' | 'working') =>
  (host.persist.mock.calls as Parameters<WorkspaceHost['persist']>[])
    .map(([input]) => input)
    .filter((i) => i.target === target);

export const folderWrites = (host: Parameters<typeof writes>[0]) => writes(host, 'folder');

export const recoveryWrites = (host: Parameters<typeof writes>[0]) => writes(host, 'working');

/** What one persist asks of the host. */
export const asked = (
  target: 'folder' | 'working',
  root: string,
  document: unknown,
  capture: WorkspaceCapture,
  card?: string,
) => ({ root, target, document, capture, card });

export function setup(
  options: {
    loaded?: boolean;
    confirm?: boolean;
    holds?: () => Hold[];
    layout?: Pick<WorkspaceLayout, 'adopt'>;
    choice?: LeaveChoice;
    pickFirmware?: () => Promise<string | null>;
  } = {},
) {
  const saved = document();
  const host = {
    pick: vi.fn<WorkspaceHost['pick']>().mockResolvedValue('/chosen'),
    open: vi.fn<WorkspaceHost['open']>().mockResolvedValue(saved),
    create: vi.fn<WorkspaceHost['create']>().mockResolvedValue(saved),
    mount: vi.fn<WorkspaceHost['mount']>().mockResolvedValue(mounted(saved)),
    release: vi.fn<WorkspaceHost['release']>().mockResolvedValue(undefined),
    cardOwner: vi.fn<WorkspaceHost['cardOwner']>().mockResolvedValue(null),
    resumePair: vi.fn<WorkspaceHost['resumePair']>().mockResolvedValue(null),
    // the host answers where it wrote, and no machine fields (a workspace with no card has none)
    persist: vi.fn<WorkspaceHost['persist']>().mockImplementation(async ({ root }) => ({ root })),
    saveAs: vi.fn<WorkspaceHost['saveAs']>().mockImplementation(async ({ destination }) => ({ root: destination })),
    copyDspReport: vi.fn<WorkspaceHost['copyDspReport']>().mockResolvedValue(`dsp/${'a'.repeat(64)}`),
    preserve: vi.fn<WorkspaceHost['preserve']>().mockResolvedValue(undefined),
    slotRoot: vi.fn<WorkspaceHost['slotRoot']>().mockResolvedValue('/state/unsaved'),
    openSlot: vi.fn<WorkspaceHost['openSlot']>().mockImplementation(async () => emptySlot()),
    resetSlot: vi.fn<WorkspaceHost['resetSlot']>().mockImplementation(async () => emptySlot()),
    createUnsaved: vi
      .fn<WorkspaceHost['createUnsaved']>()
      .mockResolvedValue(document('/state/unsaved', 'Untitled Workspace')),
    digest: vi.fn<WorkspaceHost['digest']>().mockResolvedValue('d1'),
    track: vi.fn<WorkspaceHost['track']>().mockResolvedValue(undefined),
    createHardware: vi.fn<WorkspaceHost['createHardware']>().mockResolvedValue(saved),
    createUnsavedHardware: vi.fn<WorkspaceHost['createUnsavedHardware']>().mockResolvedValue(saved),
    driveSelection: vi.fn<WorkspaceHost['driveSelection']>().mockResolvedValue([]),
    addEmulator: vi
      .fn<WorkspaceHost['addEmulator']>()
      .mockResolvedValue({ device: 'fixture', emulator: emulatorOf(saved.document) }),
    refollow: vi.fn<WorkspaceHost['refollow']>().mockResolvedValue({ sha256: 'f'.repeat(64), device: 'fixture' }),
    restoreRecovery: vi.fn<WorkspaceHost['restoreRecovery']>().mockResolvedValue(saved.document),
    discardRecovery: vi.fn<WorkspaceHost['discardRecovery']>().mockResolvedValue(undefined),
    revealFirmware: vi.fn<WorkspaceHost['revealFirmware']>().mockResolvedValue(undefined),
    replaceCard: vi.fn<WorkspaceHost['replaceCard']>().mockResolvedValue(emulatorOf(saved.document)),
    exportCard: vi.fn<WorkspaceHost['exportCard']>().mockResolvedValue(undefined),
    revealCard: vi.fn<WorkspaceHost['revealCard']>().mockResolvedValue(undefined),
  };
  // a started workspace is a loaded emulator
  const [running, setRunning] = createSignal(options.loaded ?? true);
  const firmware = {
    source: () => ({ path: '/firmware.syx' }),
    emulatorLoaded: running,
    setup: () => undefined,
    watching: () => true,
    defaultRuntime: () => true,
    defaultDsp: () => true,
    defaultRestore: () => true,
    // like the real one: a signal that is aborted at the entry ends it `cancelled` before anything is loaded; once the emulator runs the card's
    // image, an abort ends it `cancelled` with `started` (a test aborts there by giving `load` its own behaviour)
    load: vi
      .fn<(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }) => Promise<LoadResult>>()
      .mockImplementation(async (_spec, _why, run) => {
        if (run.signal.aborted) return { kind: 'cancelled', started: false };
        setRunning(true);
        return ranCard();
      }),
    takeOver: vi
      .fn<(spec: LoadSpec, why: string, run: { job: JobHandle; signal: AbortSignal }) => Promise<LoadResult>>()
      .mockResolvedValue(ranCard({ resumed: true })),
    reloadModules: vi.fn<(follow?: () => Promise<void>) => Promise<void>>().mockResolvedValue(undefined),
    // the emulator reports no status once it is stopped
    stop: vi.fn(async () => void setRunning(false)),
    closeWorkspace: vi.fn(async () => void setRunning(false)),
  };
  const storage = memoryKeyValue();
  const confirm = vi.fn().mockResolvedValue(options.confirm ?? true);
  // Don't Save when the test lets changes go, Cancel when it does not (a test of Save sets `choice`)
  const decide = vi
    .fn<(prompt: { message: string; save: string; discard: string }, signal?: AbortSignal) => Promise<LeaveChoice>>()
    .mockResolvedValue(options.choice ?? ((options.confirm ?? true) ? 'discard' : 'cancel'));
  const slow = vi
    .fn<(prompt: { message: string; leave: string; wait: string }) => Promise<SlowChoice>>()
    .mockResolvedValue('leave');
  const workspaces = createWorkspaces({ storage, host });
  const hardware = {
    read: vi.fn<() => Promise<HardwareFacts>>().mockResolvedValue({
      model: 'fixture',
      os: '1.12',
      runtime: '0.5.2',
      imageId: 'ab12',
    }),
    cancelPending: vi.fn(),
  };
  const [target, setTarget] = createSignal<Target>({ kind: 'emulator' });
  const [deviceId, setDeviceId] = createSignal<string | undefined>(undefined);
  /** The app's target switch: the selected target is what the app reports afterwards. */
  const selectTarget = vi.fn(async (next: Target) => void setTarget(next));
  const log: JobLogLine[] = [];
  const announced: string[] = [];
  const jobs = createJobs((line) => log.push(line));
  const notices = createNotices({
    log: (level, text, detail) => log.push({ group: 'library', level, text, ...(detail && { detail }) }),
    showLog: () => {},
  });
  /** The plan of a new card: none unless a test gives one. */
  const prepareCard = vi.fn<PrepareCard>(async () => undefined);
  const session = createRoot((dispose) => {
    onTestFinished(dispose);
    return createWorkspaceSession({
      target: { current: target, device: deviceId },
      host,
      firmware,
      workspaces,
      jobs,
      logJob: (line) => log.push(line),
      notices,
      runtimeReport: () => undefined,
      announce: (text) => announced.push(text),
      selectTarget,
      runtime: {
        modulesLoaded: () => new Promise(() => {}),
        firmwareReady: () => new Promise(() => {}),
        loadStates: async () => [],
        session: () => Promise.reject(new Error('no session')),
        debug: () => {},
      },
      native: { status: async () => undefined, cancel: async () => {}, join: async () => {}, next: async () => {} },
      prepareCard,
      cardModules: {
        rows: async () => [],
        compilerReady: () => false,
        compile: async () => [],
        update: async () => ({ outcomes: [] }),
      },
      now: () => new Date('2026-12-04T10:00:00.000Z'),
      confirm,
      decide,
      slow,
      pickFirmware: options.pickFirmware ?? vi.fn().mockResolvedValue('/firmware.syx'),
      // the shell's holds: every running job, and what the test says holds besides
      holds: () => [
        ...(options.holds?.() ?? []),
        ...holdsOf({ switching: () => false, jobs, recording: () => false, selected: () => 'emulator' }),
      ],
      layout: options.layout ?? { adopt: () => {} },
      document: createWorkspaceDocument(),
      hardware,
      clearCapture: () => {},
    });
  });
  const workspace = {
    ...verbs(session),
    /** The notice of a failed start or save. */
    error: () => notices.list().find((n) => n.key === NOTICE.failure),
    /** The recovery offer is shown. */
    recovered: () => notices.has(NOTICE.recovery),
  };
  return {
    saved,
    session,
    workspace,
    notices,
    host,
    prepareCard,
    firmware,
    setRunning,
    log,
    announced,
    jobs,
    confirm,
    decide,
    slow,
    storage,
    workspaces,
    selectTarget,
    setTarget,
    setDeviceId,
    hardware,
  };
}

export const slot = (checkpoint: string | null = null) => {
  const doc = document('/state/unsaved', 'Untitled Workspace');
  const emulator = emulatorOf(doc.document);
  return { ...doc, document: { ...doc.document, emulator: { ...emulator, card: { ...emulator.card, checkpoint } } } };
};

export const STALE_IMAGE = 'loading fw.syx failed: the patched image differs from the saved session';

export function refuseOnce(firmware: ReturnType<typeof setup>['firmware']) {
  firmware.load.mockImplementationOnce(async () => ({ kind: 'refused', reason: STALE_IMAGE }));
}

/** The document of a workspace whose last save also saved the running state. */
export function resumed(root = '/workspaces/demo'): SavedWorkspace {
  const base = document(root);
  const checkpoint = 'c'.repeat(64);
  return {
    root,
    document: {
      ...base.document,
      emulator: {
        ...emulatorOf(base.document),
        card: { ...emulatorOf(base.document).card, checkpoint },
        resume: { overlay: checkpoint, token: 't'.repeat(32), main: 'm'.repeat(64), core: 'core', savedMs: 1 },
      },
    },
  };
}

/** A workspace for a device alone: no emulator section. */
export function bench(root = '/workspaces/bench'): SavedWorkspace {
  const { emulator: _emulator, ...rest } = document(root).document;
  return { root, document: { ...rest, target: 'hardware', hardware: { port: 'USB' } } };
}

/** What the open reports when the working folder holds a document that differs from the saved one. */
export const found = (overrides: { recoveredMs?: number; savedMs?: number } = {}) => ({
  recoveredMs: overrides.recoveredMs ?? 2000,
  savedMs: overrides.savedMs ?? 1000,
});

/** A running workspace that has a checkpoint and a saved running state, and the card a replacement answers. */
export async function checkpointed(options: Parameters<typeof setup>[0] = {}) {
  const made = setup(options);
  const doc = resumed();
  made.host.open.mockResolvedValue(doc);
  made.host.mount.mockResolvedValue(mounted(doc));
  await made.workspace.open();
  await made.workspace.start();
  made.host.pick.mockResolvedValue('/cards/mine');
  const replacement = {
    ...emulatorOf(doc.document),
    card: { origin: 'imported' as const, baseSha256: 'b'.repeat(64), checkpoint: null },
  };
  made.host.replaceCard.mockResolvedValue(replacement);
  return { ...made, doc };
}

/** Settles with the value once `read` has one: an effect of the state, not a poll. */
export function when<T>(read: () => T | undefined): Promise<T> {
  return new Promise<T>((resolve) =>
    createRoot((dispose) =>
      createEffect(() => {
        const value = read();
        if (value === undefined) return;
        dispose();
        resolve(value);
      }),
    ),
  );
}
