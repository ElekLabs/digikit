import { validModuleId } from './module-id.ts';
import { isReportDigest, isSha256Hex } from './sha256-hex.ts';

/** Which target is active: the workspace's emulator, or a device on a MIDI port. Both sections are kept when it changes. */
export type WorkspaceTargetKind = 'emulator' | 'hardware';

/** A checkpoint of the running pair, with the card overlay, the MAIN and the DSP core it was saved on, and when (ms since the epoch). */
export interface WorkspaceResume {
  overlay: string | null;
  token: string;
  main: string;
  core: string;
  savedMs: number;
}

export interface WorkspaceFirmware {
  path: string;
  sha256: string;
  runtime: boolean;
  dsp: boolean;
  imageSha256: string | null;
}

/** The emulator section. A hardware-only workspace has none. */
export interface WorkspaceEmulator {
  firmware: WorkspaceFirmware;
  /** Whether an open restores the saved checkpoint instead of booting. */
  restoreCheckpoint: boolean;
  card: {
    /** The app built the card (an empty card or the device's folder), or the user imported it. Only a built card that is not set up gets the default modules. */
    origin: 'built' | 'imported';
    /** SHA-256 of the base card image, written with it. The card's identity for the emulator is this and `id`. */
    baseSha256?: string;
    checkpoint: string | null;
    /** The app set the card up once (the default modules went on it). Absent on an older document: not set up. Machine-owned, written by the page. */
    setUp?: boolean;
  };
  /** The running state saved with a checkpoint, while `overlay` is still `card.checkpoint`: the next open resumes it instead of booting. */
  resume?: WorkspaceResume;
}

/** What the device showed when the workspace last used it. */
export interface WorkspaceLastSeen {
  os: string;
  runtime?: string;
  imageId?: string;
  at: string;
}

/** The hardware section: present once the workspace was used with a device. */
export interface WorkspaceHardware {
  port: string;
  lastSeen?: WorkspaceLastSeen;
}

/** A DSP development project for one device model, on the emulator or on hardware: a folder with a portable document and card data. The firmware path is only a hint. */
export interface WorkspaceDocument {
  schema: 'dk.workspace/3';
  id: string;
  name: string;
  /** The device model (a device profile id). Absent in an empty workspace: nothing is chosen yet. */
  device?: string;
  /** The active target. Absent in an empty workspace; present only with a device and the section it names. */
  target?: WorkspaceTargetKind;
  emulator?: WorkspaceEmulator;
  hardware?: WorkspaceHardware;
  dsp?: { module: string; reportFolder?: string };
}

/** No target is chosen yet (and so no device): the one question of an empty workspace. */
export const isEmpty = (doc: WorkspaceDocument): boolean => doc.target === undefined;

/** An operation that needs the emulator section, asked of a hardware-only workspace. */
export class NoEmulatorError extends Error {
  constructor() {
    super('this workspace has no emulator section');
    this.name = 'NoEmulatorError';
  }
}

/** The emulator section, or a typed error for a hardware-only workspace. */
export function emulatorOf(doc: WorkspaceDocument): WorkspaceEmulator {
  if (!doc.emulator) throw new NoEmulatorError();
  return doc.emulator;
}

const refused = () => new Error('not a supported Workbench workspace');
const obj = (v: unknown): Record<string, unknown> => {
  if (typeof v !== 'object' || v === null || Array.isArray(v)) throw refused();
  return v as Record<string, unknown>;
};
const str = (v: unknown): string => {
  if (typeof v !== 'string') throw refused();
  return v;
};
const bool = (v: unknown, otherwise?: boolean): boolean => {
  if (v === undefined && otherwise !== undefined) return otherwise;
  if (typeof v !== 'boolean') throw refused();
  return v;
};
/** JSON null is an absent optional field, as in the host's reader. */
const present = (v: unknown): unknown => (v === null ? undefined : v);
const optStr = (v: unknown): string | undefined => (present(v) === undefined ? undefined : str(v));
const optObj = (v: unknown): Record<string, unknown> | undefined => (present(v) === undefined ? undefined : obj(v));

function readFirmware(raw: unknown): WorkspaceFirmware {
  const f = obj(raw);
  return {
    path: str(f.path),
    sha256: str(f.sha256),
    runtime: bool(f.runtime),
    dsp: bool(f.dsp),
    imageSha256: optStr(f.imageSha256) ?? null,
  };
}

function readResume(raw: unknown): WorkspaceResume {
  const r = obj(raw);
  if (typeof r.savedMs !== 'number') throw refused();
  return {
    overlay: optStr(r.overlay) ?? null,
    token: str(r.token),
    main: str(r.main),
    core: str(r.core),
    savedMs: r.savedMs,
  };
}

function readTarget(raw: unknown): WorkspaceTargetKind {
  if (raw !== 'emulator' && raw !== 'hardware') throw refused();
  return raw;
}

const origin = (raw: unknown): 'built' | 'imported' => (raw === 'built' ? 'built' : 'imported');

function readDsp(raw: unknown): NonNullable<WorkspaceDocument['dsp']> {
  const d = obj(raw);
  const reportFolder = optStr(d.reportFolder);
  return { module: str(d.module), ...(reportFolder !== undefined && { reportFolder }) };
}

function validEmulator(e: WorkspaceEmulator): boolean {
  const { firmware, card } = e;
  return (
    isSha256Hex(firmware.sha256) &&
    [firmware.imageSha256, card.checkpoint, card.baseSha256].every((v) => v == null || isSha256Hex(v))
  );
}

function validDsp(d: NonNullable<WorkspaceDocument['dsp']>): boolean {
  return (
    validModuleId(d.module) &&
    (d.reportFolder === undefined ||
      (d.reportFolder.startsWith('dsp/') && isReportDigest(d.reportFolder.slice('dsp/'.length))))
  );
}

/** The active target needs its section, and the sections must be valid as the host's reader requires. */
function finish(doc: WorkspaceDocument): WorkspaceDocument {
  if (!doc.id || doc.device === '') throw refused();
  if (doc.target !== undefined && doc.device === undefined) throw refused();
  if ((doc.emulator && !validEmulator(doc.emulator)) || (doc.dsp && !validDsp(doc.dsp))) throw refused();
  if (doc.target === 'emulator' && !doc.emulator) throw refused();
  if (doc.target === 'hardware' && !doc.hardware) throw refused();
  return doc;
}

/** The emulator section as the host's reader gives it (inside a document, or alone, as `addEmulator` answers). */
export function readWorkspaceEmulator(raw: unknown): WorkspaceEmulator {
  const e = obj(raw);
  const card = obj(e.card);
  const emulator: WorkspaceEmulator = {
    firmware: readFirmware(e.firmware),
    restoreCheckpoint: bool(e.restoreCheckpoint, true),
    card: {
      origin: origin(card.origin),
      ...(optStr(card.baseSha256) !== undefined && { baseSha256: optStr(card.baseSha256) }),
      checkpoint: optStr(card.checkpoint) ?? null,
      ...(card.setUp === true && { setUp: true }),
    },
    ...(e.resume != null && { resume: readResume(e.resume) }),
  };
  if (!validEmulator(emulator)) throw refused();
  return emulator;
}

function readV3(d: Record<string, unknown>): WorkspaceDocument {
  const e = optObj(d.emulator);
  const h = optObj(d.hardware);
  const seen = h && optObj(h.lastSeen);
  return finish({
    schema: 'dk.workspace/3',
    id: str(d.id),
    name: str(d.name),
    ...(d.device != null && { device: str(d.device) }),
    ...(d.target != null && { target: readTarget(d.target) }),
    ...(e && { emulator: readWorkspaceEmulator(e) }),
    ...(h && {
      hardware: {
        port: str(h.port),
        ...(seen && {
          lastSeen: {
            os: str(seen.os),
            ...(optStr(seen.runtime) !== undefined && { runtime: optStr(seen.runtime) }),
            ...(optStr(seen.imageId) !== undefined && { imageId: optStr(seen.imageId) }),
            at: str(seen.at),
          },
        }),
      },
    }),
    ...(d.dsp != null && { dsp: readDsp(d.dsp) }),
  });
}

/** The message of a folder of another version than 3: the older formats are no longer read (the host's reader says the same). */
export const WORKSPACE_TOO_OLD =
  "This workspace was made by an older digikit and can't be opened. Create a new workspace.";

/**
 * A document as stored (`dk.workspace/3`). Another schema is an older folder and is refused with `WORKSPACE_TOO_OLD`; a target of another
 * kind is refused, and fields the format does not name are dropped (as the host's reader does).
 */
export function readWorkspaceDocument(raw: unknown): WorkspaceDocument {
  const d = obj(raw);
  if (d.schema !== 'dk.workspace/3') throw new Error(WORKSPACE_TOO_OLD);
  return readV3(d);
}

/** Work the app kept for the workspace that its folder does not have: when the working copy of the document and the saved one were written (ms). */
export interface WorkspaceRecoveryOffer {
  recoveredMs: number;
  savedMs: number;
}

export interface SavedWorkspace {
  root: string;
  document: WorkspaceDocument;
  /** Only an open answers it: the working folder holds a document that differs from the saved one. */
  recovery?: WorkspaceRecoveryOffer;
  /** Only an open answers it: the document named a saved running state that is nowhere, so the open dropped it (the next start is cold). */
  checkpointDropped?: boolean;
}

/** The snapshot pair of a saved running state as `firmware.load {resume_pair}` takes it: plain files the mount expanded. */
export interface WorkspaceResumePair {
  token: string;
  main: string;
  core: string;
  snap: string;
  dsp: string;
}

/** What the card captures for a persist: nothing, the overlay, or the overlay and the running state (a pause of 1 to 3 s). */
export type WorkspaceCapture = 'none' | 'overlay' | 'snapshot';

/** Where a persist writes: the workspace folder (or the slot), or the workspace's working folder. */
export type WorkspacePersistTarget = 'folder' | 'working';

/**
 * The fields of a document that the machine owns: the card's checkpoint, the running state saved with it and the image the card runs. A
 * capture writes these and nothing else; every other field is the user's, and only the page edits it. (`hardware.lastSeen` is the
 * machine's too, but the page writes it from what the device shows.)
 */
export interface WorkspaceMachine {
  checkpoint: string | null;
  resume?: WorkspaceResume;
  imageSha256: string | null;
}

/** What a persist (and Save As) answers: where it wrote, and the machine fields as they were committed. A workspace with no emulator has none. */
export interface WorkspaceWritten {
  root: string;
  machine?: WorkspaceMachine;
}

/** The answer of `persist` or `saveAs` as the host's reader gives it. */
export function readWorkspaceWritten(raw: unknown): WorkspaceWritten {
  const w = obj(raw);
  const m = optObj(w.machine);
  if (!m) return { root: str(w.root) };
  const machine: WorkspaceMachine = {
    checkpoint: optStr(m.checkpoint) ?? null,
    ...(present(m.resume) !== undefined && { resume: readResume(m.resume) }),
    imageSha256: optStr(m.imageSha256) ?? null,
  };
  if (![machine.checkpoint, machine.imageSha256].every((v) => v === null || isSha256Hex(v))) throw refused();
  return { root: str(w.root), machine };
}

/** What a persist takes of the card: `none`, the overlay, or the overlay and the running state (a pause of 1 to 3 s). */
export interface PersistInput {
  root: string;
  target: WorkspacePersistTarget;
  document: WorkspaceDocument;
  capture: WorkspaceCapture;
  /** The mounted working card, read when `capture` asks. */
  card?: string;
}

/** Save As: `document` (under a new id) written as the new folder `destination`; its blobs come from the capture and from the workspace in `from`. */
export interface SaveAsInput {
  destination: string;
  document: WorkspaceDocument;
  capture: WorkspaceCapture;
  card?: string;
  /** The folder of the workspace this is a copy of. */
  from?: string;
}

/** Whose card a mount holds: the workspace and the base image it was built from. A restarted page compares it with the workspace it opens. */
export interface WorkspaceCardOwner {
  workspace: string;
  base: string;
}

/** What a mount answers: the card, and where the firmware file is (Locate Firmware moves it). */
export interface WorkspaceMount {
  card: string;
  firmwarePath: string;
}

/**
 * The document of Save As: the copy of `doc` under a new id and name. A workspace with an emulator copies its card, so nothing resumes on
 * it and the original's captures and DSP reports stay with the original (the report selection keeps its module). A hardware-only
 * workspace has no card to copy: its report goes with it.
 */
export function forkedDocument(doc: WorkspaceDocument, id: string, name: string): WorkspaceDocument {
  if (!doc.emulator) return { ...doc, id, name };
  const { resume: _dropped, ...emulator } = doc.emulator;
  return {
    ...doc,
    id,
    name,
    emulator,
    ...(doc.dsp && { dsp: { module: doc.dsp.module } }),
  };
}

export interface DspReportSource {
  folder: string;
  sha256: string;
}

/** Where the host reads a store file: the checkout's built system package, or a file of the device's library folder (`lib_read`). */
export type StoreSource = { kind: 'package' } | { kind: 'library'; device: string; file: string };

/** The plan of a card as the host takes it (`workspace_create`'s `prepared`): the store paths, where to read each, and the selection. No bytes cross the IPC. */
export interface CardRequest {
  files: { path: string; from: StoreSource }[];
  /** The whole selection of the card: the folder's own entries (`LibraryHost.driveSelection`) and the plan's modules after them. */
  selection: string[];
  /** The card holds what the after-boot install would put on it: the host records the card as set up. */
  setUp: boolean;
}

/** A new workspace in a new folder, with a new card for the firmware (the device's +Drive folder, else an empty card). */
export interface CreateWorkspace {
  destination: string;
  name: string;
  firmware: string;
  runtime: boolean;
  dsp: boolean;
  /** Whether an open restores the checkpoint (the app's default for a new workspace). */
  restoreCheckpoint?: boolean;
  /** The files the new card holds before its first boot (`planCard`): the host reads them from its own store. */
  prepared?: CardRequest;
}

/** A new workspace for the unsaved slot: a firmware, and a card image or +Drive folder (none: an empty card). */
export interface UnsavedWorkspace {
  firmware: string;
  card?: string;
  runtime: boolean;
  dsp: boolean;
  restoreCheckpoint?: boolean;
  /** As `CreateWorkspace.prepared`; none for a card the user gave. */
  prepared?: CardRequest;
}

/** What the unsaved workspace's firmware file is now. */
export interface FollowedFirmware {
  sha256: string;
  device: string;
}

/** What Set Up Emulator builds: the emulator section and the device model of its firmware (an empty workspace takes it as its own). */
export interface AddedEmulator {
  device: string;
  emulator: WorkspaceEmulator;
}

/** What a native menu entry is: an item (a check item where `checked` is set), a separator or a submenu. The host draws it and knows no command. */
export type NativeMenuEntry =
  | {
      kind: 'item';
      /** What a click sends back (with `arg`): the command id. */
      id: string;
      arg?: string;
      label: string;
      accelerator?: string;
      enabled: boolean;
      checked?: boolean;
    }
  | { kind: 'separator' }
  | { kind: 'submenu'; label: string; enabled: boolean; items: NativeMenuEntry[] };

/** The items the page puts at the top of a native menu (File, View), in order, replacing what it sent before. */
export interface NativeMenuSpec {
  menus: { title: string; items: NativeMenuEntry[] }[];
}

/** A click on a native item: the command id and argument its entry carried. */
export interface NativeMenuCommand {
  id: string;
  arg?: string;
}

/** The page's answer to a quit: stay; quit, all that was to be kept is kept; or quit and the host keeps the tracked document and card. */
export type QuitDecision = 'stay' | 'quit' | 'keep';

export interface WorkspaceHost {
  /** A click in the native menu (macOS): the command and its argument. The returned function stops listening. */
  onMenuCommand?(receive: (command: NativeMenuCommand) => void): Promise<() => void>;
  /** The native menu's items, all at once (macOS): the page sends the whole spec whenever a state, a check or the recent list changes. */
  setMenu?(spec: NativeMenuSpec): Promise<void>;
  /**
   * The app is asked to close or quit (the window's close button; Cmd+Q on macOS): the host holds the request back and calls `decide`, the
   * page's answer to whether the app may quit now (after it asked the user and saved). A host that gets no call back in time quits anyway.
   * The returned function stops listening.
   */
  onQuitRequested?(decide: () => Promise<QuitDecision>): Promise<() => void>;
  pick(kind: 'open' | 'save' | 'export' | 'image' | 'folder', name?: string): Promise<string | null>;
  open(file: string): Promise<SavedWorkspace>;
  /** A new workspace (a new card, nothing else): its folder, read as an open gives it. A copy of an open workspace is `saveAs`. */
  create(input: CreateWorkspace): Promise<SavedWorkspace>;
  /** Mount the working card for `document` as the user has it (its pin, checkpoint and saved running state), saved or not. Nothing is written to the folder. */
  mount(root: string, document: WorkspaceDocument, firmware?: string): Promise<WorkspaceMount>;
  release(card: string): Promise<void>;
  /** Whose card `card` is, when this app mounted it and it still holds it (a card the native side kept through a restart of the page); else none. */
  cardOwner(card: string): Promise<WorkspaceCardOwner | null>;
  /**
   * The saved running state of `document` as it is now, as plain files in the mounted `card`'s folder, to offer a load. Asked at each boot and
   * reload, so a Save that wrote a newer pair is the one the next load offers. None: the document does not restore it, or the pair is gone.
   */
  resumePair(root: string, document: WorkspaceDocument, card: string): Promise<WorkspaceResumePair | null>;
  /**
   * The one write of a workspace: capture the card as `capture` says (a pause of 1 to 3 s for `snapshot`; a runtime that cannot be saved is
   * saved as a card alone), then write `document` into the workspace folder (`folder`) or its working folder (`working`), atomically. The host
   * refuses a document a folder would not read, and a card that runs other runtime or DSP choices than the document says. The answer
   * is the machine fields as written: the page copies them onto its document.
   */
  persist(input: PersistInput): Promise<WorkspaceWritten>;
  /** Save As (and Save of the unsaved slot): write `document` under a new id as a new folder. Answers as `persist` does. */
  saveAs(input: SaveAsInput): Promise<WorkspaceWritten>;
  /** Copy a DSP report folder into the workspace folder; its name there (`dsp/<digest>`) goes into the document as an edit. */
  copyDspReport(root: string, module: string, source: DspReportSource): Promise<string>;
  preserve(card: string): Promise<void>;
  /** The folder of the unsaved slot (it need not exist yet). */
  slotRoot(): Promise<string>;
  /** The unsaved slot as it is, or a new empty workspace (no device, no target) when it holds none. Opening twice gives the same slot. */
  openSlot(): Promise<SavedWorkspace>;
  /** Replace the unsaved slot with a new empty workspace (Close of the slot). */
  resetSlot(): Promise<SavedWorkspace>;
  /** The store paths the +Drive folder of `device` selects (none without a folder): the selection a card prepared from it keeps ahead of the plan's modules. */
  driveSelection(device: string): Promise<string[]>;
  /** Replace the unsaved slot with a new workspace; its card is built from the firmware and `card`. */
  createUnsaved(input: UnsavedWorkspace): Promise<SavedWorkspace>;
  /** The digest of the mounted card's state; a checkpoint of it is named by it (the document's `checkpoint`). */
  digest(card: string): Promise<string>;
  /** Tell the host the latest document and its location (memory only): when the page cannot answer at quit, the host persists it to the working folder (the slot for an unsaved workspace). null: nothing is open. */
  track(document: WorkspaceDocument | null, root: string | null): Promise<void>;
  /** A workspace for a device alone (no card, no checkpoint) in the new folder `root`. */
  createHardware(root: string, name: string, device: string, port: string): Promise<SavedWorkspace>;
  /** Replace the unsaved slot with a hardware-only workspace. */
  createUnsavedHardware(device: string, port: string): Promise<SavedWorkspace>;
  /** Build the card of the emulator in a workspace that has none (a hardware workspace) into its folder; the section it answers goes into the document as an edit. */
  addEmulator(root: string, firmware: string, runtime: boolean, dsp: boolean): Promise<AddedEmulator>;
  /**
   * Build a new card for the open workspace from a card image or a folder of WAV files, into its working folder. The section it answers
   * has the new card; the page takes the card from it as an edit and drops the checkpoint and the saved running state.
   */
  replaceCard(
    root: string,
    firmware: string,
    runtime: boolean,
    dsp: boolean,
    kind: 'image' | 'folder',
    input: string,
  ): Promise<WorkspaceEmulator>;
  /** Write the card of `document` (base image plus overlay, as the folders hold them) to the file `destination` as one image. */
  exportCard(root: string, document: WorkspaceDocument, destination: string): Promise<void>;
  /** Show the card image of `document` in the system's file manager. */
  revealCard(root: string, document: WorkspaceDocument): Promise<void>;
  /** What the unsaved workspace's firmware file is now; the document takes it as an edit that drops the image pin. */
  refollow(root: string): Promise<FollowedFirmware>;
  /** Show the workspace's firmware file in the system's file manager. */
  revealFirmware(root: string): Promise<void>;
  /** The working folder's document of workspace `id`; the page takes it as its edits. Its card files are found there by a mount. */
  restoreRecovery(root: string, id: string): Promise<WorkspaceDocument>;
  /** Delete the working folder (none is not an error). */
  discardRecovery(id: string): Promise<void>;
}

/** What a refused mount is: `firmware-missing` is the pinned firmware file that cannot be read; the page offers Locate Firmware. */
export type MountFailureKind = 'firmware-missing' | 'other';

/** The error `mount` rejects with: the host's typed refusal, so no one reads the message to tell the cases apart. */
export class WorkspaceMountError extends Error {
  readonly kind: MountFailureKind;
  constructor(kind: MountFailureKind, message: string) {
    super(message);
    this.kind = kind;
    this.name = 'WorkspaceMountError';
  }
}
