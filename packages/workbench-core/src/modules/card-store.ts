// The folders of the card store (modules, services, ports), their listings and the reads of a store file and its header.
import { DkError, DkSession, HEADER_BYTES, fmtVersion, hasCap, isFolderEntry } from '@digi/dk-session';
import type { DkEntry, DkInfoFull } from '@digi/dk-session';
import { isWholeFile, type HeaderReader } from './header-reader.ts';

/** The runtime must answer with the upload protocol of runtime 4 (SELECT, RESTART) and write the card. */
export function requireRuntime(info: DkInfoFull): void {
  if (info.runtime < 4)
    throw new DkError({
      error: `the device runs runtime ${fmtVersion(info.runtime)}; Transfer needs 0.0.4 or newer (flash a runtime image)`,
      kind: 'request',
    });
  if (info.card_read_only)
    throw new DkError({
      error:
        "the card's store area is not ours and not blank: the runtime writes nothing there (ABOUT shows CARD READ-ONLY)",
      kind: 'request',
    });
}

/** The store folder of the modules; a store of version 3 also has `samples/` (and the Samples mode lists that one). */
export const MODULES_FOLDER = 'modules/';

/** The files under `folder` (no folder entries): by prefix when the runtime has FOLDERS, else all entries, filtered here; `all` is a listing the caller already has (one LIST per read). */
async function filesUnder(folder: string, s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> {
  const entries = all ?? (hasCap(info, 'FOLDERS') ? await s.list(folder) : await s.list());
  return entries.filter((e) => e.path.startsWith(folder) && !isFolderEntry(e));
}

/** The module files of the store (the files under `modules/`). */
export const listModules = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(MODULES_FOLDER, s, info, all);

/** The store folder of the services and their file extension. */
export const SERVICES_FOLDER = 'services/';

export const SERVICE_EXT = '.dks';

/** The store path of a service: `services/<stem>.dks`. */
export const servicePath = (stem: string): string => `${SERVICES_FOLDER}${stem}${SERVICE_EXT}`;

/** The service files of the store (the files under `services/`). */
export const listServices = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(SERVICES_FOLDER, s, info, all);

/** The store folder of the port files and their file extension. */
export const PORTS_FOLDER = 'ports/';

export const PORT_EXT = '.dkport';

/** The store path of a port file: `ports/<stem>.dkport` (`<stem>` is `<device>-<version>`). */
export const portPath = (stem: string): string => `${PORTS_FOLDER}${stem}${PORT_EXT}`;

/** The port files of the store (the files under `ports/`). */
export const listPorts = (s: DkSession, info: DkInfoFull, all?: DkEntry[]): Promise<DkEntry[]> =>
  filesUnder(PORTS_FOLDER, s, info, all);

/** The files of the store that provide something other files need: the service files and the port files. */
export const isProvider = (path: string): boolean => path.endsWith(SERVICE_EXT) || path.endsWith(PORT_EXT);

/** Throws unless `bytes` can be the card file at `path`: a module, service or port file has a header and the size it names. An empty, cut or broken one replaces nothing. */
export function requireCardFile(reader: HeaderReader, path: string, bytes: Uint8Array): void {
  if (!path.endsWith('.dkm') && !isProvider(path)) return;
  const header = bytes.length ? reader.header(bytes) : null;
  if (header && isWholeFile(header, bytes.length)) return;
  throw new DkError({ error: `${path}: not written: the file is empty, cut short or has no header`, kind: 'request' });
}

/** The one upload of a module, service or port file: `requireCardFile`, then PUT. */
export async function putCardFile(
  s: DkSession,
  reader: HeaderReader,
  path: string,
  bytes: Uint8Array,
  progress?: (sent: number, total: number) => void,
): Promise<void> {
  requireCardFile(reader, path, bytes);
  await s.put(path, bytes, progress);
}

/** The whole file at `path` of the store, read in pieces of READ (runtime 0.2.4, capability READ). */
export async function readStoreFile(s: DkSession, path: string, piece = 768): Promise<Uint8Array> {
  const first = await s.read(path, 0, piece);
  const out = new Uint8Array(first.size);
  out.set(first.bytes.subarray(0, first.size));
  let at = first.bytes.length;
  while (at < first.size) {
    const part = await s.read(path, at, Math.min(piece, first.size - at));
    if (part.bytes.length === 0) throw new DkError({ error: `${path}: short read at ${at}`, kind: 'protocol' });
    out.set(part.bytes, at);
    at += part.bytes.length;
  }
  return out;
}

/** The header of a store file and its keys table (header 0x90/0x94) at their offsets in a buffer, which the header decoder reads; the rest is zero. */
export async function headerWithKeys(s: DkSession, path: string): Promise<Uint8Array> {
  const h = await s.header(path);
  if (h.length < HEADER_BYTES) return h;
  const v = new DataView(h.buffer, h.byteOffset, h.length);
  const off = v.getUint32(0x90);
  const size = v.getUint32(0x94);
  if (size < 8 || size > 4096 || off < HEADER_BYTES) return h;
  const t = (await s.read(path, off, size)).bytes;
  const out = new Uint8Array(off + t.length);
  out.set(h);
  out.set(t, off);
  return out;
}

/** The runtime's answers for a file it cannot give: cut short, or a bad sector. Any other error (busy, no reply) is not about the file. */
export const isDamagedRead = (e: unknown): boolean =>
  e instanceof DkError && (e.status === 'E_OFFSET' || e.status === 'E_READ');

/** `headerWithKeys` of a card file that may be damaged: what can be read of it, and `unreadable` when that is not all. */
export async function readCardHeader(
  s: DkSession,
  path: string,
  size: number,
): Promise<{ header: Uint8Array; unreadable?: true }> {
  // the runtime refuses any read of an empty file
  if (!size) return { header: new Uint8Array(0) };
  const nothing = (e: unknown): Uint8Array => {
    if (!isDamagedRead(e)) throw e;
    return new Uint8Array(0);
  };
  try {
    return { header: await headerWithKeys(s, path) };
  } catch (e) {
    if (!isDamagedRead(e)) throw e;
    return { header: await s.header(path).catch(nothing), unreadable: true };
  }
}

/** The name of a file for a person: `modules/tool/digikit-pluck.dkm` is `digikit-pluck`, `services/fx.dks` is `fx`. */
export const leafName = (path: string): string => (path.split('/').pop() ?? path).replace(/\.dk(m|s|port)$/, '');
