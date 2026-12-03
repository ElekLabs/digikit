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
    /** The app built the card (an empty card or the device's folder), or the user imported it. Only a built card with no checkpoint is fresh. */
    origin: 'built' | 'imported';
    /** SHA-256 of the base card image, written with it. The card's identity for the emulator is this and `id`. */
    baseSha256?: string;
    checkpoint: string | null;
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

export interface WorkspaceAttachment {
  name: string;
  kind: 'capture' | 'audio' | 'comparison';
  path: string;
  /** The target the file came from, when it is known. */
  target?: WorkspaceTargetKind;
}

/** A DSP development project for one device model, on the emulator or on hardware: a folder with a portable document and card data. The firmware path is only a hint. */
export interface WorkspaceDocument {
  schema: 'dk.workspace/3';
  id: string;
  name: string;
  /** The device model (a device profile id). */
  device: string;
  target: WorkspaceTargetKind;
  emulator?: WorkspaceEmulator;
  hardware?: WorkspaceHardware;
  dsp?: { module: string; reportFolder?: string };
  attachments: WorkspaceAttachment[];
}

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

function readAttachment(raw: unknown): WorkspaceAttachment {
  const a = obj(raw);
  const target = present(a.target) === undefined ? undefined : readTarget(a.target);
  return {
    name: str(a.name),
    kind: str(a.kind) as WorkspaceAttachment['kind'],
    path: str(a.path),
    ...(target && { target }),
  };
}

function readTarget(raw: unknown): WorkspaceTargetKind {
  if (raw !== 'emulator' && raw !== 'hardware') throw refused();
  return raw;
}

/** `attachments` may be absent, but not null or another kind. */
const readAttachments = (raw: unknown): WorkspaceAttachment[] => {
  if (raw === undefined) return [];
  if (!Array.isArray(raw)) throw refused();
  return raw.map(readAttachment);
};

const origin = (raw: unknown): 'built' | 'imported' => (raw === 'built' ? 'built' : 'imported');

/** A document of the older formats: the emulator's fields are at the top and the one target is the emulator or a device on a port. */
function migrate(d: Record<string, unknown>, v1: boolean): WorkspaceDocument {
  const old = obj(d.firmware);
  const t = d.target === undefined || d.target === null ? { kind: 'emulator' } : obj(d.target);
  let target: WorkspaceTargetKind = 'emulator';
  let hardware: WorkspaceHardware | undefined;
  if (t.kind === 'device') {
    str(t.device);
    // a version 1 document has no target: it is the emulator
    if (!v1) {
      target = 'hardware';
      hardware = { port: str(t.port) };
    }
  } else if (t.kind !== 'emulator') throw refused();
  const baseSha256 = optStr(d.baseSha256);
  return finish({
    schema: 'dk.workspace/3',
    id: str(d.id),
    name: str(d.name),
    device: str(old.device),
    target,
    emulator: {
      firmware: readFirmware(old),
      restoreCheckpoint: true,
      card: {
        origin: origin(d.origin),
        ...(baseSha256 !== undefined && { baseSha256 }),
        checkpoint: optStr(d.checkpoint) ?? null,
      },
      ...(d.resume != null && { resume: readResume(d.resume) }),
    },
    ...(hardware && { hardware }),
    ...(d.dsp != null && { dsp: readDsp(d.dsp) }),
    attachments: readAttachments(d.attachments),
  });
}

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
  if (!doc.id || !doc.device) throw refused();
  if ((doc.emulator && !validEmulator(doc.emulator)) || (doc.dsp && !validDsp(doc.dsp))) throw refused();
  if (doc.target === 'emulator' ? !doc.emulator : !doc.hardware) throw refused();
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
    },
    ...(e.resume != null && { resume: readResume(e.resume) }),
  };
  if (!validEmulator(emulator)) throw refused();
  return emulator;
}

/** An attachment entry as the host's `attach` answers. */
export const readWorkspaceAttachment = readAttachment;

function readV3(d: Record<string, unknown>): WorkspaceDocument {
  const e = optObj(d.emulator);
  const h = optObj(d.hardware);
  const seen = h && optObj(h.lastSeen);
  return finish({
    schema: 'dk.workspace/3',
    id: str(d.id),
    name: str(d.name),
    device: str(d.device),
    target: readTarget(d.target),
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
    attachments: readAttachments(d.attachments),
  });
}

/**
 * A document as stored. The older formats (`dk.session/1`, `dk.session/2`, `dk.workspace/2`) migrate on read, so the app only sees
 * version 3. A schema or target of another kind is refused, and fields the format does not name are dropped (as the host's reader does).
 */
export function readWorkspaceDocument(raw: unknown): WorkspaceDocument {
  const d = obj(raw);
  switch (d.schema) {
    case 'dk.workspace/3':
      return readV3(d);
    case 'dk.session/1':
      return migrate(d, true);
    case 'dk.session/2':
    case 'dk.workspace/2':
      return migrate(d, false);
    default:
      throw refused();
  }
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

/** What a persist answers: where it wrote, and the emulator section as it was committed (the card's own fields are the capture's). */
export interface WorkspaceWritten {
  root: string;
  emulator?: unknown;
}

/** The document that was persisted, with the emulator section the host committed (the checkpoint, the running state, the image pin). */
export function withWritten(doc: WorkspaceDocument, written: WorkspaceWritten): WorkspaceDocument {
  return written.emulator === undefined ? doc : { ...doc, emulator: readWorkspaceEmulator(written.emulator) };
}

/**
 * The document of Save As: the copy of `doc` under a new id and name. A workspace with an emulator copies its card, so nothing resumes on
 * it and the original's captures and DSP reports stay with the original (the report selection keeps its module). A hardware-only
 * workspace has no card to copy: its attachments and report go with it.
 */
export function forkedDocument(doc: WorkspaceDocument, id: string, name: string): WorkspaceDocument {
  if (!doc.emulator) return { ...doc, id, name };
  const { resume: _dropped, ...emulator } = doc.emulator;
  return {
    ...doc,
    id,
    name,
    emulator,
    attachments: [],
    ...(doc.dsp && { dsp: { module: doc.dsp.module } }),
  };
}

export interface DspReportSource {
  folder: string;
  sha256: string;
}

export interface CreateWorkspace {
  destination: string;
  name: string;
  firmware: string;
  source: 'live' | 'image' | 'folder';
  card?: string;
  /** Save As: the folder of the workspace this is a copy of; `document` is the copy as the page made it (a new id, the edits not saved included). */
  fork?: string;
  document?: WorkspaceDocument;
  runtime: boolean;
  dsp: boolean;
  /** Whether an open restores the checkpoint (the app's default for a new workspace). A fork keeps its original's. */
  restoreCheckpoint?: boolean;
}

/** A new workspace for the unsaved slot: a firmware, and a card image or +Drive folder (none: an empty card). */
export interface UnsavedWorkspace {
  firmware: string;
  card?: string;
  runtime: boolean;
  dsp: boolean;
  restoreCheckpoint?: boolean;
}

/** What the unsaved workspace's firmware file is now. */
export interface FollowedFirmware {
  sha256: string;
  device: string;
}

export interface WorkspaceHost {
  onAction?(receive: (action: string) => void): Promise<() => void>;
  setActionsEnabled?(enabled: boolean): Promise<void>;
  /**
   * The app is asked to close or quit (the window's close button; Cmd+Q on macOS): the host holds the request back and calls `decide`, the
   * page's answer to whether the app may quit now (after it asked the user and saved). A host that gets no call back in time quits anyway.
   * The returned function stops listening.
   */
  onQuitRequested?(decide: () => Promise<boolean>): Promise<() => void>;
  pick(kind: 'open' | 'save' | 'image' | 'folder' | 'attachment', name?: string): Promise<string | null>;
  open(file: string): Promise<SavedWorkspace>;
  create(input: CreateWorkspace): Promise<SavedWorkspace>;
  /** Mount the working card for `document` as the user has it (its pin, checkpoint and saved running state), saved or not. The answer's document has the firmware's new place when it moved (Locate Firmware); nothing is written to the folder. The pair is the saved running state to offer the boot (`resume_pair`), when the document restores it. */
  mount(
    root: string,
    document: WorkspaceDocument,
    firmware?: string,
  ): Promise<[workspace: SavedWorkspace, card: string, resumePair?: WorkspaceResumePair | null]>;
  release(card: string): Promise<void>;
  /**
   * Save `document` as the workspace in `root`: the card's checkpoint first (with `card`; with `resume` also the running state, a pause of 1 to
   * 3 s, and a runtime that cannot be saved is saved as a card alone), then the document, atomically. The host refuses a document a folder
   * would not read. The answer is what was written: the card's fields (checkpoint, resume, image pin) are the save's.
   */
  save(
    root: string,
    card: string | undefined,
    document: WorkspaceDocument,
    options?: { resume?: boolean },
  ): Promise<SavedWorkspace>;
  /** Copy a DSP report folder into the workspace folder; its name there (`dsp/<digest>`) goes into the document as an edit. */
  copyDspReport(root: string, module: string, source: DspReportSource): Promise<string>;
  preserve(card: string): Promise<void>;
  /** The folder of the unsaved slot (it need not exist yet). */
  slotRoot(): Promise<string>;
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
  addEmulator(root: string, firmware: string, runtime: boolean, dsp: boolean): Promise<WorkspaceEmulator>;
  /** What the unsaved workspace's firmware file is now; the document takes it as an edit that drops the image pin. */
  refollow(root: string): Promise<FollowedFirmware>;
  /** Copy a file into the workspace folder; the entry it answers goes into the document as an edit. */
  attach(root: string, source: string, target?: WorkspaceTargetKind): Promise<WorkspaceAttachment>;
  readCapture(root: string, path: string): Promise<string>;
  /**
   * The window layout of the workspace in `root` (its `layout.json`): the JSON the page last wrote, or null when there is none. It is the page's
   * own view of the workspace, outside the document: writing it is never an edit and `save` leaves it alone.
   */
  readLayout?(root: string): Promise<unknown | null>;
  /** Replace the layout file of the workspace in `root`, alone and atomically. */
  writeLayout?(root: string, layout: unknown): Promise<void>;
  /** The native View menu's commands (macOS): the ids of `view-commands.ts`. The returned function stops listening. */
  onViewAction?(receive: (action: string) => void): Promise<() => void>;
  /** The check marks of the native View menu's pane items (macOS), by pane id: the page tells the host what it shows. */
  setViewChecks?(checks: Record<string, boolean>): Promise<void>;
  openAttachment(root: string, path: string): Promise<void>;
  /** Show the workspace's firmware file in the system's file manager. */
  revealFirmware(root: string): Promise<void>;
  /**
   * The recovery copy of a saved workspace in `root`: persisted to its working folder while it has edits that are not saved (the saved folder
   * changes only at Save). `card` adds the card's overlay as it is now.
   */
  saveRecovery(root: string, card: string | undefined, document: WorkspaceDocument): Promise<WorkspaceDocument>;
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
