// The session's state and the facts the planner reads, as plain data: no signals, no host, no clock. `facts()` reads the live owners into this
// shape and holds no logic beyond that mapping; a test writes it by hand.
import type { WorkspaceDocument } from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { CommandKind } from './command';
import type { EmulatorFacts, TargetFacts } from './target/target';
import type { WorkspaceDocumentOwner } from '../workspace-document';

/** The run in progress: its command, and what the queue needs to know to admit another. */
export interface RunFacts {
  command: CommandKind;
  /** The job's name, in the refusal "Wait for LABEL to finish." */
  label: string;
  /** The autosave: a user command waits behind it instead of being refused. */
  background: boolean;
  /** The run has only asked and read so far (its plan is not whole yet) and no native pick is open: it has had no effect and can be withdrawn, so a command that must go first may cancel it. */
  asking: boolean;
  /** A boot step is running: the one thing that can be interrupted. */
  booting: boolean;
  /** The plan replaces the open workspace (`Plan.leaves`). */
  leaves: boolean;
  /** The plan opens jobs (`Plan.job`): a pure edit opens none and has no effect that takes time. */
  opensJobs?: boolean;
}

export type SessionState =
  /** The app has not opened its first workspace. `run`: Startup, Open or New runs (one at a time, as when open). */
  | { kind: 'starting'; run?: RunFacts; next?: CommandKind; sides?: string[] }
  /**
   * A workspace is open. `run`: one command runs; `next`: a command waits behind it (one slot); `sides`: the labels of the runs admitted beside
   * the run (a Save beside a boot, an edit), each tracked by the queue.
   */
  | { kind: 'open'; run?: RunFacts; next?: CommandKind; sides?: string[] }
  /** The app is going away: nothing is written. */
  | { kind: 'quitting' };

/**
 * What another owner holds that a command must not run beside: a target switch, a target or emulator job, a recording, a library job. A hold
 * declares what it blocks, so each rule asks for the holds it cares about.
 */
export interface Hold {
  label: string;
  /** The job behind the hold, when it is one. */
  job?: number;
  /** The holder can be asked to stop (a boot can; a recording cannot). */
  cancellable: boolean;
  /**
   * The scope of the hold. `emulator`: the emulator is busy (a boot, a reload, a rebuild): the commands that act on the emulator wait,
   * and a command that stops it (a leave) stops the job first. `workspace`: the document is busy (a library job, a recording): the commands
   * that change the workspace wait. `target`: a job on the selected target (an install, an upload, a flash): it keeps the workspace's commands
   * waiting as `workspace` does, and the commands that select a target. `all`: a target switch settles all of them.
   */
  blocks: 'emulator' | 'workspace' | 'target' | 'all';
}

/** The hold keeps a command that acts on the emulator waiting. */
export const holdsEmulator = (hold: Hold) => hold.blocks === 'emulator' || hold.blocks === 'all';
/** The hold keeps a command that changes the workspace waiting. */
export const holdsWorkspace = (hold: Hold) => hold.blocks !== 'emulator';
/** The hold keeps a command that selects a target waiting: a library job or an emulator job does not. */
export const holdsTarget = (hold: Hold) => hold.blocks === 'target' || hold.blocks === 'all';

/** The open workspace's document and what is known about it against its folder. */
export interface DocumentFacts {
  /** The document as the user has it. */
  doc: WorkspaceDocument;
  /** The open workspace is the unsaved slot. */
  slot: boolean;
  /** The user's fields differ from the folder's (the Edited marker). */
  edited: boolean;
  /** The user's fields or the card's checkpoint differ from the folder's: work the folder lacks. */
  newer: boolean;
  /** The user's fields differ from what the workspace had when it was opened. */
  openedEdited: boolean;
  /** The notice strip offers the work found in the working folder. */
  recoveryOffered: boolean;
  /** The working copy already has this document: with this card digest (undefined: no card change). Absent after an edit. */
  copied?: { digest: string | undefined };
}

/** `off`: no card; `starting`: a card is booting; `mounted`: the workspace's card is mounted (the emulator may run or not: `emulatorLoaded`). */
export type CardFacts = 'off' | 'starting' | 'mounted';

/** What firmware reports of the emulator (the run controls decide on it). */
export interface FirmwareFacts {
  /** A firmware file is chosen (Reload reads it again). */
  source: boolean;
  /** The emulator has started and reports a status. */
  started: boolean;
  /** The file watcher is on: a change of the firmware file reloads a workspace that follows it. */
  watching: boolean;
}

export interface SessionFacts {
  state: SessionState;
  /** Present from the first open on. */
  document?: DocumentFacts;
  /** The folder of the unsaved slot: an opened workspace there is the slot. */
  slotRoot: string | undefined;
  card: CardFacts;
  /** What each target of a workspace tells of itself (`session/target`): the planner asks these, not the document's kind. */
  targets: { emulator: EmulatorFacts; device: TargetFacts };
  firmware: FirmwareFacts;
  /** The emulator is loaded: a Save captures the running state with the card. */
  emulatorLoaded: boolean;
  holds: Hold[];
  /** The app's selected target. */
  appTarget: Target;
  /** The app's current firmware path: where a picker starts. */
  appFirmware: string | null;
  /** The app's defaults for a new workspace. */
  defaults: { runtime: boolean; dsp: boolean; restoreCheckpoint: boolean };
}

/** The live owners `facts` reads: each a plain accessor, so a test passes fakes. */
export interface FactsDeps {
  document: Pick<WorkspaceDocumentOwner, 'current' | 'changed' | 'newer' | 'openedEdited'>;
  /** The queue: the run in progress and the command that waits behind it. */
  queue: { run(): RunFacts | undefined; next(): CommandKind | undefined; sides(): string[] };
  /** What the targets tell of themselves. */
  targets(): SessionFacts['targets'];
  /** The session is in its `quitting` state. */
  quitting(): boolean;
  /** The open workspace is the unsaved slot. */
  slot(): boolean;
  /** The folder of the unsaved slot. */
  slotRoot(): string | undefined;
  /** The mounted working card, and whether one is booting. */
  card(): string | undefined;
  cardStarting(): boolean;
  recoveryOffered(): boolean;
  /** What the working copy has of the current document, when it has it (the autosave wrote it): the card digest then. */
  copied(): DocumentFacts['copied'];
  holds(): Hold[];
  /** The app's selected target. */
  target(): Target;
  firmware: {
    /** The path of the chosen firmware file. */
    source(): string | undefined;
    status(): unknown;
    watching(): boolean;
    emulatorLoaded(): boolean;
    defaultRuntime(): boolean;
    defaultDsp(): boolean;
    defaultRestore(): boolean;
  };
}

/** The facts of the session now: a read of the live owners into plain data. */
export function facts(deps: FactsDeps): SessionFacts {
  const { document, firmware } = deps;
  const doc = document.current();
  const run = deps.queue.run();
  const next = deps.queue.next();
  const sides = deps.queue.sides();
  const queued = { ...(run && { run }), ...(next && { next }), ...(sides.length && { sides }) };
  const copied = deps.copied();
  const state: SessionState = deps.quitting()
    ? { kind: 'quitting' }
    : doc
      ? { kind: 'open', ...queued }
      : { kind: 'starting', ...queued };
  return {
    state,
    ...(doc && {
      document: {
        doc,
        slot: deps.slot(),
        edited: document.changed(),
        newer: document.newer(),
        openedEdited: document.openedEdited(),
        recoveryOffered: deps.recoveryOffered(),
        ...(copied && { copied }),
      },
    }),
    slotRoot: deps.slotRoot(),
    card: deps.card() ? 'mounted' : deps.cardStarting() ? 'starting' : 'off',
    targets: deps.targets(),
    firmware: { source: !!firmware.source(), started: !!firmware.status(), watching: firmware.watching() },
    emulatorLoaded: firmware.emulatorLoaded(),
    holds: deps.holds(),
    appTarget: deps.target(),
    appFirmware: firmware.source() ?? null,
    defaults: {
      runtime: firmware.defaultRuntime(),
      dsp: firmware.defaultDsp(),
      restoreCheckpoint: firmware.defaultRestore(),
    },
  };
}
