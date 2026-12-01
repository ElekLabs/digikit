/** The emulator, or a device on a MIDI port (`device` is its profile id). */
export type SessionTarget = { kind: 'emulator' } | { kind: 'device'; device: string; port: string };

/** A folder with a portable document and card data. The firmware path is only a hint. */
export interface SessionDocument {
  schema: 'dk.session/2';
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
  /** What the session talks to. A `dk.session/1` document is the emulator. */
  target: SessionTarget;
  checkpoint: string | null;
  attachments: { name: string; kind: 'capture' | 'audio' | 'comparison'; path: string }[];
  dsp?: { module: string; reportFolder?: string };
}

/** A document as stored: version 1 has no target. It is migrated on read, so the app only sees version 2. */
export function readSessionDocument(raw: unknown): SessionDocument {
  const doc = raw as Omit<SessionDocument, 'schema' | 'target'> & { schema: string; target?: SessionTarget };
  if (doc.schema !== 'dk.session/1' && doc.schema !== 'dk.session/2')
    throw new Error('not a supported Workbench session');
  const t = doc.target;
  const target: SessionTarget =
    doc.schema === 'dk.session/2' && t?.kind === 'device' && typeof t.device === 'string' && typeof t.port === 'string'
      ? { kind: 'device', device: t.device, port: t.port }
      : { kind: 'emulator' };
  return { ...doc, schema: 'dk.session/2', target };
}

export interface SavedSession {
  root: string;
  document: SessionDocument;
}

export interface DspReportSource {
  folder: string;
  sha256: string;
}

export interface CreateSession {
  destination: string;
  name: string;
  firmware: string;
  source: 'live' | 'image' | 'folder';
  card?: string;
  fork?: string;
  runtime: boolean;
  dsp: boolean;
}

/** A new session for the unsaved slot: a firmware, and a card image or +Drive folder (none: an empty card). */
export interface UnsavedSession {
  firmware: string;
  card?: string;
  runtime: boolean;
  dsp: boolean;
}

export interface SessionHost {
  onAction?(receive: (action: string) => void): Promise<() => void>;
  setActionsEnabled?(enabled: boolean): Promise<void>;
  pick(kind: 'open' | 'save' | 'image' | 'folder' | 'attachment', name?: string): Promise<string | null>;
  open(file: string): Promise<SavedSession>;
  create(input: CreateSession): Promise<SavedSession>;
  mount(root: string, firmware?: string): Promise<[session: SavedSession, card: string]>;
  release(card: string): Promise<void>;
  save(root: string, card: string | undefined, name: string): Promise<SavedSession>;
  saveDsp(root: string, module: string, source?: DspReportSource): Promise<SavedSession>;
  preserve(card: string): Promise<void>;
  /** The folder of the unsaved slot (it need not exist yet). */
  slotRoot(): Promise<string>;
  /** Replace the unsaved slot with a new session; its card is built from the firmware and `card`. */
  createUnsaved(input: UnsavedSession): Promise<SavedSession>;
  /** Whether the mounted card differs from the session's last checkpoint. */
  changed(root: string, card: string): Promise<boolean>;
  /** Tell the host which mounted card of the unsaved slot to checkpoint when the app quits (null: none). */
  track(root: string | null, card: string | null): Promise<void>;
  /** Set the session's runtime choice (the document is the truth); its image pin is dropped. */
  setRuntime(root: string, runtime: boolean): Promise<SavedSession>;
  attach(root: string, source: string): Promise<SavedSession>;
  readCapture(root: string, path: string): Promise<string>;
  openAttachment(root: string, path: string): Promise<void>;
}
