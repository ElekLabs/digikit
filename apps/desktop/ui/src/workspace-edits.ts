// The edits of a workspace document, each a pure function that returns a new document. The document owner (`workspace-document.ts`)
// applies them; nothing here touches the disk. An edit that cannot apply (a section the document does not have, a port that is not given)
// returns the document it was given, so `edit` of it changes nothing.
import {
  isEmpty,
  type WorkspaceDocument,
  type WorkspaceEmulator,
  type WorkspaceLastSeen,
  type WorkspaceTargetKind,
} from '@digi/workbench-core/host/workspace.ts';

/**
 * Switch the active target. Both sections stay: a switch loses nothing. The emulator needs its section. Hardware needs a port the first time;
 * with none given, the port the section has is kept.
 */
export function withTarget(doc: WorkspaceDocument, kind: WorkspaceTargetKind, port?: string): WorkspaceDocument {
  if (kind === 'emulator') return doc.emulator ? { ...doc, target: 'emulator' } : doc;
  const given = port?.trim() ? port : undefined;
  if (given) return { ...doc, target: 'hardware', hardware: { ...doc.hardware, port: given } };
  return doc.hardware ? { ...doc, target: 'hardware' } : doc;
}

/**
 * The first target of an empty workspace: its device model and the section of the target, in one edit (the emulator Set Up built, or the
 * port of the device that connected). A workspace that has a target is returned as it is.
 */
export function withFirstTarget(
  doc: WorkspaceDocument,
  device: string,
  first: { emulator: WorkspaceEmulator } | { port: string },
): WorkspaceDocument {
  if (!isEmpty(doc)) return doc;
  return 'emulator' in first
    ? { ...doc, device, target: 'emulator', emulator: first.emulator }
    : { ...doc, device, target: 'hardware', hardware: { port: first.port } };
}

/** What the device showed when the workspace last used it. A workspace with no hardware section keeps nothing. */
export function withLastSeen(doc: WorkspaceDocument, lastSeen: WorkspaceLastSeen): WorkspaceDocument {
  return doc.hardware ? { ...doc, hardware: { ...doc.hardware, lastSeen } } : doc;
}

/** Whether an open restores the saved checkpoint instead of booting. */
export function withRestoreCheckpoint(doc: WorkspaceDocument, restoreCheckpoint: boolean): WorkspaceDocument {
  return doc.emulator ? { ...doc, emulator: { ...doc.emulator, restoreCheckpoint } } : doc;
}

/** The runtime choice changes: the image pin belongs to the old choice. */
export function withRuntime(doc: WorkspaceDocument, runtime: boolean): WorkspaceDocument {
  const emulator = doc.emulator;
  return emulator
    ? { ...doc, emulator: { ...emulator, firmware: { ...emulator.firmware, runtime, imageSha256: null } } }
    : doc;
}

/** The DSP choice (the emulator's DSP on or off) changes: the image pin belongs to the old choice. */
export function withDsp(doc: WorkspaceDocument, dsp: boolean): WorkspaceDocument {
  const emulator = doc.emulator;
  return emulator
    ? { ...doc, emulator: { ...emulator, firmware: { ...emulator.firmware, dsp, imageSha256: null } } }
    : doc;
}

/** The DSP project: the module, and its report folder (the same module keeps the folder it had when none is given). */
export function withDspModule(doc: WorkspaceDocument, module: string, reportFolder?: string): WorkspaceDocument {
  const folder = reportFolder ?? (doc.dsp?.module === module ? doc.dsp.reportFolder : undefined);
  return { ...doc, dsp: { module, ...(folder !== undefined && { reportFolder: folder }) } };
}

/** The emulator section of a card just built (Set Up Emulator). A workspace has one; a second is refused. */
export function withEmulator(doc: WorkspaceDocument, emulator: WorkspaceEmulator): WorkspaceDocument {
  return doc.emulator ? doc : { ...doc, emulator };
}

/**
 * The card is another one (Replace with Card Image, Load Sample Folder): the document takes the base and drops the checkpoint and the saved
 * running state together, which were the old card's. The same base again changes nothing.
 */
export function withNewCard(doc: WorkspaceDocument, baseSha256: string): WorkspaceDocument {
  const emulator = doc.emulator;
  if (!emulator) return doc;
  const { card } = emulator;
  if (card.baseSha256 === baseSha256 && card.origin === 'imported' && card.checkpoint === null && !emulator.resume)
    return doc;
  const { resume: _dropped, ...rest } = emulator;
  return { ...doc, emulator: { ...rest, card: { origin: 'imported', baseSha256, checkpoint: null } } };
}

/**
 * The one rule of the card's setup: a card the app built and has not set up gets the default modules, once. An imported card is the user's own
 * and gets none; a document from before the record has no `setUp` (not set up).
 */
export const needsSetUp = (card: WorkspaceEmulator['card']): boolean => card.origin === 'built' && !card.setUp;

/** The card's default modules went on: the document records it, so a module the user removes later is not added again. */
export function withCardSetUp(doc: WorkspaceDocument): WorkspaceDocument {
  const emulator = doc.emulator;
  return !emulator || emulator.card.setUp
    ? doc
    : { ...doc, emulator: { ...emulator, card: { ...emulator.card, setUp: true } } };
}

/** The name, trimmed; an empty one changes nothing. */
export function withName(doc: WorkspaceDocument, name: string): WorkspaceDocument {
  const trimmed = name.trim();
  return trimmed && trimmed !== doc.name ? { ...doc, name: trimmed } : doc;
}

/** The checkpoint of the running pair was not used: the document forgets its saved running state. */
export function withoutResume(doc: WorkspaceDocument): WorkspaceDocument {
  if (!doc.emulator?.resume) return doc;
  const { resume: _dropped, ...emulator } = doc.emulator;
  return { ...doc, emulator };
}

/** The firmware file is another build now: the document takes its hash and device and drops the image pin. */
export function withFollow(doc: WorkspaceDocument, sha256: string, device: string): WorkspaceDocument {
  const emulator = doc.emulator;
  return emulator
    ? { ...doc, device, emulator: { ...emulator, firmware: { ...emulator.firmware, sha256, imageSha256: null } } }
    : doc;
}

/** The patched image is the current build: the document drops the pin that named an older one. */
export function withoutImagePin(doc: WorkspaceDocument): WorkspaceDocument {
  const emulator = doc.emulator;
  return emulator && emulator.firmware.imageSha256 !== null
    ? { ...doc, emulator: { ...emulator, firmware: { ...emulator.firmware, imageSha256: null } } }
    : doc;
}

/** The firmware file was found in another place (Locate Firmware): the path is a hint, the hashes pin the build. */
export function withFirmwarePath(doc: WorkspaceDocument, path: string): WorkspaceDocument {
  const emulator = doc.emulator;
  return emulator && emulator.firmware.path !== path
    ? { ...doc, emulator: { ...emulator, firmware: { ...emulator.firmware, path } } }
    : doc;
}
