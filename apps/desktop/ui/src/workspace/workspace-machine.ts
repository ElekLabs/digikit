// The fields of the document that the machine owns, defined once on this side, and everything derived from that list: the two
// predicates over a document and the one edit that copies what a persist wrote. The Rust side keeps the same list (`MACHINE_PATHS`,
// `document/machine.rs`); `tests/fixtures/workspace-documents.json` pins both. Every other field is the user's.
//
// `lastSeen` and `setUp` are machine-owned too: the page writes them (when the device is identified; when the card's defaults went on), and
// Rust never invents them. They are never "user edited" and never "newer".
import type { WorkspaceDocument, WorkspaceMachine } from '@digi/workbench-core/host/workspace.ts';

/** The machine's fields as paths in the document. A capture writes the first three (`WorkspaceMachine`); the page writes `setUp` and `lastSeen`. */
const MACHINE_FIELDS = {
  checkpoint: ['emulator', 'card', 'checkpoint'],
  resume: ['emulator', 'resume'],
  imageSha256: ['emulator', 'firmware', 'imageSha256'],
  setUp: ['emulator', 'card', 'setUp'],
  lastSeen: ['hardware', 'lastSeen'],
} as const;

type Path = readonly string[];

/** The list as the shared fixture spells it. */
export const MACHINE_PATHS: readonly string[] = Object.values(MACHINE_FIELDS).map((path) => path.join('.'));

/** Keys sorted at every depth, so two documents with the same content give the same text whatever order their fields were made in. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>)
      .filter(([, v]) => v !== undefined)
      .toSorted(([a], [b]) => (a < b ? -1 : 1));
    return `{${entries.map(([k, v]) => `${JSON.stringify(k)}:${canonical(v)}`).join(',')}}`;
  }
  return JSON.stringify(value) ?? 'null';
}

function getAt(value: unknown, path: Path): unknown {
  return path.reduce<unknown>((at, key) => (at as Record<string, unknown> | undefined)?.[key], value);
}

/** `value` with the field at `path` set (undefined removes it). A path whose parents are missing changes nothing. */
function withAt<T>(value: T, path: Path, next: unknown): T {
  const [key, ...rest] = path;
  const object = value as Record<string, unknown> | undefined;
  if (!key || !object || typeof object !== 'object') return value;
  if (rest.length === 0) {
    const { [key]: _old, ...others } = object;
    return (next === undefined ? others : { ...others, [key]: next }) as T;
  }
  if (object[key] === undefined || object[key] === null) return value;
  return { ...object, [key]: withAt(object[key], rest, next) } as T;
}

/** The user's fields: the document without the machine's. */
function userFields(doc: WorkspaceDocument): unknown {
  return Object.values(MACHINE_FIELDS).reduce<unknown>((at, path) => withAt(at, path, undefined), doc);
}

/** "User edited": the user's fields differ. It drives the Edited marker. */
export function userEdited(a: WorkspaceDocument, b: WorkspaceDocument): boolean {
  return canonical(userFields(a)) !== canonical(userFields(b));
}

const checkpointOf = (doc: WorkspaceDocument) => getAt(doc, MACHINE_FIELDS.checkpoint) ?? null;

/**
 * "Newer copy": the user's fields differ, or the card moved on (the checkpoint differs). The running state, the image pin and `lastSeen`
 * do not count. It decides whether work is worth keeping (a recovery copy, a discard).
 */
export function newerCopy(a: WorkspaceDocument, b: WorkspaceDocument): boolean {
  return userEdited(a, b) || canonical(checkpointOf(a)) !== canonical(checkpointOf(b));
}

/**
 * The machine fields a persist wrote copied onto `doc`, and nothing of the user's. A field the page changed after `sent` (the document
 * the persist was given) keeps the page's value: only a field that still equals what was sent takes what was written. Without `sent`
 * every field takes it. A workspace with no emulator takes nothing.
 */
export function withMachineFields(
  doc: WorkspaceDocument,
  machine: WorkspaceMachine | undefined,
  sent?: WorkspaceDocument,
): WorkspaceDocument {
  if (!doc.emulator || !machine) return doc;
  const written: Record<'checkpoint' | 'resume' | 'imageSha256', unknown> = {
    checkpoint: machine.checkpoint,
    resume: machine.resume,
    imageSha256: machine.imageSha256,
  };
  return (Object.keys(written) as (keyof typeof written)[]).reduce((at, field) => {
    const path = MACHINE_FIELDS[field];
    const edited = sent && canonical(getAt(at, path)) !== canonical(getAt(sent, path));
    return edited ? at : withAt(at, path, written[field]);
  }, doc);
}
