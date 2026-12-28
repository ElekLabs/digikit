// What the planner answers: a Plan (typed steps, nothing performed), an Inquiry (a question to ask or a read to make before the plan can be
// made), or a Refusal. The answers to inquiries come back as `Answers`, and `plan` is called again. Steps exist only when every answer is in,
// so a refusal comes before the first question or after the last answer, never after an effect.
import type {
  SavedWorkspace,
  WorkspaceCapture,
  WorkspaceDocument,
  WorkspaceLastSeen,
  WorkspaceRecoveryOffer,
  WorkspaceTargetKind,
  DspReportSource,
} from '@digi/workbench-core/host/workspace.ts';
import type { Target } from '@digi/workbench-core/transfer/target.ts';
import type { HardwareFacts, LeaveChoice } from '../workspace/workspace-decisions';
import type { PersistRequest } from '../workspace/workspace-persister';
import type { CardSource, Draft } from './command';

/** One edit of the document: the pure functions of workspace-edits.ts, named as data. */
export type Edit =
  | { edit: 'name'; name: string }
  | { edit: 'restoreCheckpoint'; restore: boolean }
  | { edit: 'runtime'; on: boolean }
  | { edit: 'dsp'; on: boolean }
  /** `report`: the folder the copy step made goes with the module. */
  | { edit: 'dspModule'; module: string; report?: true }
  | { edit: 'target'; target: WorkspaceTargetKind; port?: string }
  /** The first target of an empty workspace: a device on its port. */
  | { edit: 'firstTarget'; device: string; port: string }
  /** The emulator section the build step made: the first target of an empty workspace (with the firmware's device), or a section added to a workspace that has a target. */
  | { edit: 'firstEmulator' }
  | { edit: 'addedEmulator' }
  /** The new base the build step made. */
  | { edit: 'newCard' }
  | { edit: 'lastSeen'; seen: WorkspaceLastSeen }
  | { edit: 'document'; document: WorkspaceDocument }
  | { edit: 'withoutImagePin' };

/** What the host creates: a workspace in a folder of its own, or the unsaved slot, for an emulator or a device. */
export type CreateSpec =
  | { kind: 'unsaved'; firmware: string; card?: string; runtime: boolean; dsp: boolean; restoreCheckpoint?: false }
  | {
      kind: 'folder';
      destination: string;
      name: string;
      firmware: string;
      runtime: boolean;
      dsp: boolean;
      restoreCheckpoint?: false;
    }
  | { kind: 'hardware'; destination: string; name: string; model: string; port: string }
  | { kind: 'unsavedHardware'; model: string; port: string };

/** What the host builds a card from. */
export type CardBuild =
  | { mode: 'replace'; source: CardSource; input: string; pin: { path: string; runtime: boolean; dsp: boolean } }
  | { mode: 'addEmulator'; path: string; runtime: boolean; dsp: boolean };

/**
 * A typed effect, a verb of one owner (the host, the document, `WorkspaceCard`, firmware). `text` is the step's line in the job's detail and
 * the Log, as today. Steps that stage a result (`create`, `openSlot`, `resetSlot`, `saveAs`, `buildCard`, `copyDspReport`) hand it to the later
 * step that names it (`setDocument` `take`, the `builtEmulator` edit, …).
 */
export type Step = { text?: string } &
  /** `copy`: the autosave's write to the working folder: the working copy has this document and this card digest now. */
  (
    | ({ kind: 'persist'; copy?: { digest: string | undefined } } & PersistRequest)
    | { kind: 'saveAs'; destination: string; capture: WorkspaceCapture }
    | { kind: 'create'; spec: CreateSpec }
    | { kind: 'openSlot' }
    | { kind: 'resetSlot' }
    /** The result of the staged step `take` becomes the open workspace (not another staged result: a Close saves as, then resets the slot). */
    | { kind: 'setDocument'; take: 'create' | 'saveAs' | 'openSlot' | 'resetSlot' }
    /** The workspace an inquiry read becomes the open one. */
    | { kind: 'setDocument'; workspace: SavedWorkspace }
    /** The layout of workspace `from` goes to the staged copy. */
    | { kind: 'adoptLayout'; from: string }
    | { kind: 'edit'; edit: Edit }
    | { kind: 'mount'; replacement?: string }
    /** The emulator the launcher loaded is the workspace's emulator now (nothing boots). */
    | { kind: 'adopt' }
    /** The mounted card starts on the emulator (`why`: the line of the status area, "Started at 12:00"; `cold`: without its checkpoint, a Cold Boot of an emulator that does not run). */
    | { kind: 'boot'; why: string; cold?: true }
    /** The running card is loaded again from the document as it is now: a Reload (`reload`), a Cold Boot (`cold`), the Runtime and DSP ticks. */
    | { kind: 'reboot'; how: 'reload' | 'cold'; why: string }
    /** The controller builds the stale modules and applies them to the running session (Rebuild Modules). */
    | { kind: 'rebuild' }
    /** The library modules `ids` are built, installed on the card and the emulator restarts once (Update Card Modules). */
    | { kind: 'installModules'; ids: string[] }
    /** The unsaved workspace takes its firmware file as it is now (the file watcher's reload, before the boot). */
    | { kind: 'refollow' }
    | { kind: 'preserve' }
    | { kind: 'stop' }
    /**
     * The running jobs that are to end before the app goes are cancelled and waited for (close-guard.ts). `warned`: what the user was told;
     * the step fails, and the app stays, when a job warns of something else by now (it moved on while the workspace was saved).
     */
    | { kind: 'stopWork'; warned: string }
    | { kind: 'selectTarget'; target: Target }
    | { kind: 'buildCard'; build: CardBuild }
    | { kind: 'copyDspReport'; module: string; source: DspReportSource }
    /** `persisted`: a persist step before this one wrote the card; the export reads it with the fields that write made. */
    | { kind: 'exportCard'; destination: string; persisted: boolean }
    /** The notice of a failed job goes: the job that starts now is not the one it told about. */
    | { kind: 'clearNotice' }
    /** Show the firmware file or the card image in the file manager. */
    | { kind: 'reveal'; what: 'firmware' | 'card' }
    /** Delete the working folder of workspace `id`; `whenClean`: only when nothing newer than the folder is left. */
    | { kind: 'discardWorking'; id: string; whenClean?: true }
    /** A Log line; `announce` also puts it in the status bar. */
    | { kind: 'note'; text: string; announce: boolean }
    /** Something that did not happen as asked and the user must see: a notice (which writes the Log line), until the next workspace opens. */
    | { kind: 'warn'; text: string }
    /** The notice strip offers the recovery copy the open found (newer than the folder), or none: the offer was taken. */
    | { kind: 'offerRecovery'; offer: WorkspaceRecoveryOffer | undefined }
    /**
     * The app goes away: the session enters its `quitting` state (nothing writes the workspace from here) and the host may exit.
     * `hostKeeps`: the steps before this one could not read the mounted card, so the host keeps the tracked document and the card.
     */
    | { kind: 'hostQuit'; hostKeeps?: true }
  );

/**
 * How the queue takes a plan: `run` now; `beside` what runs, with no run of its own (a pure edit, or a Save while a boot runs); `interrupt` the boot that runs, then run;
 * `queue` it behind what runs (one slot); `after` run it once the runs that hold what it needs end, in the order it arrived; `latest` keep
 * it only as the newest of its kind and run it when what it needs is free.
 */
export type Admit = 'run' | 'beside' | 'interrupt' | 'queue' | 'after' | 'latest';

export interface Plan {
  kind: 'plan';
  /** The job's name in the status bar and the Log. */
  label: string;
  admit: Admit;
  /** The plan replaces the open workspace: a pure edit does not run beside it. */
  leaves: boolean;
  /** The autosave: it never runs beside another job. */
  background: boolean;
  /** The steps run as one job (status bar and Log). A pure edit and a quit run none: they run beside a job, or have nothing to show. */
  job: boolean;
  steps: Step[];
  /** The scope of the job of a plan whose steps have none of their own (a target pick): the job it opens is that of this scope. */
  scope?: Scope;
  /**
   * The index of the commit step, named by the planner: the step after which the document transition has happened (`setDocument` for a leave,
   * `hostQuit` for a quit, the write for a save). Before it an abort ends the run; the cleanup steps after it run only once it has completed,
   * however the run ends after that. None when the plan has no transition: its steps run in order, with nothing to clean up.
   */
  commit?: number;
}

/** A question to ask, or a read to make. It changes nothing; its answer goes into `Answers` under the key it names. */
export type Inquiry = {
  kind: 'inquiry';
  /** The question runs as a job of its own (status bar and Log): the plan's steps then run in the same job. `cancel`: the job offers a Cancel. */
  job?: { label: string; text: string; cancel?: true; scope?: Scope };
} & (
  | { ask: 'last' }
  /** Wait for the boot the native side still runs (a page that restarted left it); a stop of the run cancels that boot. */
  | { ask: 'native' }
  | { ask: 'path' }
  | { ask: 'folder'; path: string }
  | { ask: 'draft' }
  /** `for`: the workspace the question is asked for; the answer is only valid while that one is open. */
  | { ask: 'destination'; purpose: 'save' | 'export'; name: string; for?: string }
  | { ask: 'device'; port?: string }
  | { ask: 'cardChange' }
  /** `stay`: the label of the default answer that keeps the app open; `warned`: the running job's warning the message has. */
  | { ask: 'leave'; message: string; save: string; discard: string; stay?: string; warned?: string }
  | { ask: 'confirm'; message: string; action: string; stay?: string; warned?: string }
  | { ask: 'firmware'; start: string | null }
  | { ask: 'input'; source: CardSource }
  | { ask: 'recovery' }
);

/**
 * Why a command does not run. `hidden`: it does not apply to this workspace. `wait`: not now, with the reason. `cancelled`: the user's Cancel
 * (or an empty pick). `invalid`: the command's own input is not acceptable, with the reason. `dropped`: the command has nothing to do or is already covered (an autosave tick while something runs, a second Quit).
 */
export type Refusal =
  | { kind: 'refused'; why: 'hidden' | 'cancelled' }
  | { kind: 'refused'; why: 'wait' | 'dropped' | 'invalid'; reason: string; holder?: string };

export type Outcome = Plan | Inquiry | Refusal;

/**
 * What a command came to: a refusal (before any effect), `done`, `cancelled` (a boot that was interrupted, a normal end: the workspace is open
 * and the card is off or runs its earlier image) or `failed` (the run ended open, the Log and the notice have it).
 */
export type Result = Refusal | { kind: 'done' } | { kind: 'cancelled' } | { kind: 'failed'; error: unknown };

/** The steps that may be cleanup: after the plan's commit they run last, idempotent, and a failure is a Log line. */
export const isCleanup = (step: Step) => step.kind === 'discardWorking';

/** The steps that boot the emulator: the one thing that can be interrupted once the workspace has changed. */
export const isBoot = (step: Step) => step.kind === 'boot' || step.kind === 'reboot';

/** The scopes of the jobs: the workspace (the library group), the emulator and the target. A step runs in the job of its scope. */
export type Scope = 'workspace' | 'emulator' | 'target';

/** The steps of the emulator's scope. */
const EMULATOR_STEPS: ReadonlySet<Step['kind']> = new Set([
  'boot',
  'reboot',
  'rebuild',
  'installModules',
  'refollow',
  'preserve',
]);
/** The steps that take the job of their neighbour: they touch nothing that needs a job of its own. */
const NEUTRAL_STEPS: ReadonlySet<Step['kind']> = new Set([
  'clearNotice',
  'note',
  'edit',
  'offerRecovery',
  'discardWorking',
  // the target the open workspace selects as part of a leave takes the job of the leave; a pick of its own names its scope (`Plan.scope`)
  'selectTarget',
]);

/** The scope of a step's job; none for a step that runs in whichever job is open. */
export const scopeOf = (step: Step): Scope | undefined =>
  NEUTRAL_STEPS.has(step.kind) ? undefined : EMULATOR_STEPS.has(step.kind) ? 'emulator' : 'workspace';

/** An inquiry as the planner writes it: the question without its `kind`. */
type Ask = Inquiry extends infer I ? (I extends unknown ? Omit<I, 'kind'> : never) : never;

/** The answers so far. A `null` is the user's Cancel (or a pick or a read that came back empty). */
export interface Answers {
  /** The job warning the last question of a quit had: another one is asked again. */
  warned?: string;
  last?: SavedWorkspace | null;
  /** The boot the native side ran has ended: the facts say what it left. */
  native?: true;
  path?: string | null;
  opened?: SavedWorkspace;
  draft?: Draft | null;
  destination?: string | null;
  /** The workspace the destination was asked for (`Inquiry.for`). */
  destinationFor?: string;
  device?: HardwareFacts | null;
  /** The digest of the live card when it differs from the last checkpoint, `null` when it does not. */
  cardChange?: string | null;
  leave?: LeaveChoice;
  confirm?: boolean;
  firmware?: string | null;
  input?: string | null;
  recovery?: WorkspaceDocument;
}

export const hidden = (): Refusal => ({ kind: 'refused', why: 'hidden' });
export const cancelled = (): Refusal => ({ kind: 'refused', why: 'cancelled' });
/** `holder`: the label of the hold that keeps the command waiting (a menu names it once, over its rows). */
export const wait = (reason: string, holder?: string): Refusal => ({
  kind: 'refused',
  why: 'wait',
  reason,
  ...(holder && { holder }),
});
export const invalid = (reason: string): Refusal => ({ kind: 'refused', why: 'invalid', reason });
export const dropped = (reason: string): Refusal => ({ kind: 'refused', why: 'dropped', reason });
/**
 * The inquiry can be withdrawn: the in-app questions (the draft dialog, Save and Don't Save, a confirm) close when the run's signal aborts.
 * A native pick (a file or folder dialog, the firmware picker) cannot be closed from here, so a pick that is open is never discarded.
 */
export const withdrawable = (inquiry: Inquiry) => !NATIVE_PICKS.has(inquiry.ask);
const NATIVE_PICKS: ReadonlySet<Inquiry['ask']> = new Set(['path', 'destination', 'firmware', 'input']);

export const ask = (inquiry: Ask): Inquiry => ({ kind: 'inquiry', ...inquiry });

/** A plan as the planner builds it: the queue admission is added by `plan`. `commit`: the kind of the step after which the transition has happened. */
export function makePlan(
  label: string,
  steps: Step[],
  options: { leaves?: boolean; background?: boolean; job?: boolean; commit?: Step['kind']; scope?: Scope } = {},
): Plan {
  const job = options.job ?? true;
  const background = options.background ?? false;
  // every job but the autosave's starts by clearing the notice of the job that failed before it
  const all: Step[] = job && !background ? [{ kind: 'clearNotice' }, ...steps] : steps;
  const commit = options.commit === undefined ? undefined : all.findIndex((step) => step.kind === options.commit);
  if (commit !== undefined && commit < 0)
    throw new Error(`The plan "${label}" has no ${options.commit} step to commit at.`);
  return {
    kind: 'plan',
    label,
    admit: 'run',
    leaves: options.leaves ?? false,
    background,
    job,
    steps: all,
    ...(options.scope && { scope: options.scope }),
    ...(commit !== undefined && { commit }),
  };
}
