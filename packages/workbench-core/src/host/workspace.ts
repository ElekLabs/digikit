/** The emulator, or a device on a MIDI port (`device` is its profile id). */
export type WorkspaceTarget = { kind: 'emulator' } | { kind: 'device'; device: string; port: string };

/** A checkpoint of the running pair, with the card overlay, the MAIN and the DSP core it was saved on, and when (ms since the epoch). */
export interface WorkspaceResume {
  overlay: string | null;
  token: string;
  main: string;
  core: string;
  savedMs: number;
}

/** A folder with a portable document and card data. The firmware path is only a hint. */
export interface WorkspaceDocument {
  schema: 'dk.workspace/2';
  id: string;
  name: string;
  firmware: {
    path: string;
    sha256: string;
    device: string;
    runtime: boolean;
    dsp: boolean;
    imageSha256: string | null;
  };
  /** What the workspace talks to. A document of the older `dk.session/1` has none: it is the emulator. */
  target: WorkspaceTarget;
  /** Where the card came from: the app built it (an empty card or the device's folder), or the user imported it. Only a built card with no checkpoint is fresh. */
  origin: 'built' | 'imported';
  checkpoint: string | null;
  /** SHA-256 of the base card image, written with it. The card's identity for the emulator is this and `id`. */
  baseSha256?: string;
  /** The running state saved with a checkpoint, while `overlay` is still `checkpoint`: the next open resumes it instead of booting. */
  resume?: WorkspaceResume;
  attachments: { name: string; kind: 'capture' | 'audio' | 'comparison'; path: string }[];
  dsp?: { module: string; reportFolder?: string };
}

/** A document as stored: version 1 has no target. It is migrated on read, so the app only sees version 2. */
export function readWorkspaceDocument(raw: unknown): WorkspaceDocument {
  const doc = raw as Omit<WorkspaceDocument, 'schema' | 'target' | 'origin'> & {
    schema: string;
    target?: WorkspaceTarget;
    origin?: string;
  };
  if (!['dk.session/1', 'dk.session/2', 'dk.workspace/2'].includes(doc.schema))
    throw new Error('not a supported Workbench workspace');
  const t = doc.target;
  const target: WorkspaceTarget =
    doc.schema !== 'dk.session/1' && t?.kind === 'device' && typeof t.device === 'string' && typeof t.port === 'string'
      ? { kind: 'device', device: t.device, port: t.port }
      : { kind: 'emulator' };
  // a document from before the field has a card nobody built here
  return { ...doc, schema: 'dk.workspace/2', target, origin: doc.origin === 'built' ? 'built' : 'imported' };
}

export interface SavedWorkspace {
  root: string;
  document: WorkspaceDocument;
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
  fork?: string;
  runtime: boolean;
  dsp: boolean;
}

/** A new workspace for the unsaved slot: a firmware, and a card image or +Drive folder (none: an empty card). */
export interface UnsavedWorkspace {
  firmware: string;
  card?: string;
  runtime: boolean;
  dsp: boolean;
}

export interface WorkspaceHost {
  onAction?(receive: (action: string) => void): Promise<() => void>;
  setActionsEnabled?(enabled: boolean): Promise<void>;
  pick(kind: 'open' | 'save' | 'image' | 'folder' | 'attachment', name?: string): Promise<string | null>;
  open(file: string): Promise<SavedWorkspace>;
  create(input: CreateWorkspace): Promise<SavedWorkspace>;
  mount(root: string, firmware?: string): Promise<[workspace: SavedWorkspace, card: string]>;
  release(card: string): Promise<void>;
  /** `resume`: also save the running state of the pair with the card, so the next open resumes it (a pause of 1 to 3 s). A runtime that cannot be saved is saved as a card alone. */
  save(root: string, card: string | undefined, name: string, options?: { resume?: boolean }): Promise<SavedWorkspace>;
  saveDsp(root: string, module: string, source?: DspReportSource): Promise<SavedWorkspace>;
  preserve(card: string): Promise<void>;
  /** The folder of the unsaved slot (it need not exist yet). */
  slotRoot(): Promise<string>;
  /** Replace the unsaved slot with a new workspace; its card is built from the firmware and `card`. */
  createUnsaved(input: UnsavedWorkspace): Promise<SavedWorkspace>;
  /** The digest of the mounted card's state; a checkpoint of it is named by it (the document's `checkpoint`). */
  digest(card: string): Promise<string>;
  /** Tell the host which mounted card of the unsaved slot to checkpoint when the app quits (null: none). */
  track(root: string | null, card: string | null): Promise<void>;
  /** Set the workspace's runtime choice (the document is the truth); its image pin is dropped. */
  setRuntime(root: string, runtime: boolean): Promise<SavedWorkspace>;
  /** Set the workspace's DSP choice; its image pin is dropped. */
  setDsp(root: string, dsp: boolean): Promise<SavedWorkspace>;
  /** Keep what the workspace talks to (the emulator, or a device on a port). */
  setTarget(root: string, target: WorkspaceTarget): Promise<SavedWorkspace>;
  /** The card's checkpoint was not used (evicted, or a cold boot dropped its name): the document forgets its saved running state. */
  clearResume(root: string): Promise<SavedWorkspace>;
  /** The unsaved workspace follows its firmware file: the document takes the file as it is now and drops the image pin. */
  refollow(root: string): Promise<SavedWorkspace>;
  attach(root: string, source: string): Promise<SavedWorkspace>;
  readCapture(root: string, path: string): Promise<string>;
  openAttachment(root: string, path: string): Promise<void>;
  /** Show the workspace's firmware file in the system's file manager. */
  revealFirmware(root: string): Promise<void>;
}

/** What a refused mount is: `firmware-missing` is the pinned firmware file that cannot be read; the page offers Locate Firmware. */
export type MountFailureKind = 'firmware-missing' | 'other';

/** The error `mount` rejects with: the host's typed refusal, so no one reads the message to tell the cases apart. */
export class WorkspaceMountError extends Error {
  constructor(
    readonly kind: MountFailureKind,
    message: string,
  ) {
    super(message);
    this.name = 'WorkspaceMountError';
  }
}
