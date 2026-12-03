// The edits of a workspace document, each a pure function that returns a new document. The document owner (`workspace-document.ts`)
// applies them; nothing here touches the disk. An edit that cannot apply (a section the document does not have, a port that is not given)
// returns the document it was given, so `edit` of it changes nothing.
import type {
  WorkspaceAttachment,
  WorkspaceDocument,
  WorkspaceEmulator,
  WorkspaceLastSeen,
  WorkspaceTargetKind,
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

/** A file in the workspace folder: added to the list unless its path is there already. */
export function withAttachment(doc: WorkspaceDocument, attachment: WorkspaceAttachment): WorkspaceDocument {
  return doc.attachments.some((a) => a.path === attachment.path)
    ? doc
    : { ...doc, attachments: [...doc.attachments, attachment] };
}

/** The emulator section of a card just built (Set Up Emulator). A workspace has one; a second is refused. */
export function withEmulator(doc: WorkspaceDocument, emulator: WorkspaceEmulator): WorkspaceDocument {
  return doc.emulator ? doc : { ...doc, emulator };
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

/**
 * What a save of the card decided, from the document the host wrote (`saved`): the card's checkpoint, the saved running state and the image
 * pin. The edits made while the save ran stay (`doc` is the latest document), the card's state is the save's. The pin goes with its
 * runtime and DSP choices: an edit of either since the save leaves the pin dropped.
 */
export function withSavedCard(doc: WorkspaceDocument, saved: WorkspaceDocument): WorkspaceDocument {
  const emulator = doc.emulator;
  const written = saved.emulator;
  if (!emulator || !written) return doc;
  const sameChoices =
    emulator.firmware.runtime === written.firmware.runtime && emulator.firmware.dsp === written.firmware.dsp;
  const { resume: _old, ...rest } = emulator;
  return {
    ...doc,
    emulator: {
      ...rest,
      firmware: { ...emulator.firmware, imageSha256: sameChoices ? written.firmware.imageSha256 : null },
      card: { ...emulator.card, checkpoint: written.card.checkpoint },
      ...(written.resume && { resume: written.resume }),
    },
  };
}
