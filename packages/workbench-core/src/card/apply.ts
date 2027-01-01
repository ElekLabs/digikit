// Writing the card: who may write it, the one upload of a module, service or port file, and the read back of what was written.
import { DkError, DkSession, fileHashHex, fmtVersion, hasCap } from '@digi/dk-session';
import type { DkInfoFull } from '@digi/dk-session';
import { isWholeFile, type HeaderReader } from '../modules/header-reader.ts';
import type { Emit } from '../modules/transfer-types.ts';
import { isProvider } from './paths.ts';
import { isDamagedRead } from './read.ts';
import type { CardWrite } from './providers.ts';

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

/** The most `progress` events one file's upload emits, plus the one at 100 %. */
export const PROGRESS_EVENTS = 10;

/** The progress callback of one file's upload: emits `progress` when a tenth of the file went since the last event, and at 100 %. */
export function uploadProgress(
  emit: Emit,
  id: string,
  total: number,
  kind?: 'service',
): (sent: number, size: number) => void {
  let last = 0;
  const step = Math.max(1, Math.floor(total / PROGRESS_EVENTS));
  return (sent, size) => {
    if (sent >= size || sent - last >= step) {
      last = sent;
      emit({ event: 'progress', id, sent, bytes: size, ...(kind ? { kind } : {}) });
    }
  };
}

/** VERIFY the file at `path` when the runtime can: the device hashes it from a fresh read of the card; a mismatch is an error. */
export async function verifyStored(
  s: DkSession,
  info: DkInfoFull,
  file: { id: string; path: string; hash: string; kind?: 'service' },
  emit: Emit,
): Promise<void> {
  if (!hasCap(info, 'VERIFY')) return;
  const { id, path, hash, kind } = file;
  const got = await s.verify(path);
  const ok = got === hash;
  emit({ event: 'verify', id, path, ok, ...(kind ? { kind } : {}) });
  if (!ok)
    throw new DkError({
      error: `${path}: the device reads back hash ${got.slice(0, 8)}, expected ${hash.slice(0, 8)}: the card did not keep the file`,
      kind: 'verify',
    });
}

/**
 * Whether a file that LIST names by the hash of `file` holds its bytes: a write that VERIFY failed leaves a file with the right hash in LIST. A
 * runtime with no VERIFY is believed. The one rule of an install and an update for a file they do not write.
 */
export const keepsBytes = async (
  s: DkSession,
  info: DkInfoFull,
  file: Pick<CardWrite, 'path' | 'bytes'>,
): Promise<boolean> =>
  !hasCap(info, 'VERIFY') ||
  s.verify(file.path).then(
    (hash) => hash === fileHashHex(file.bytes),
    (e: unknown) => {
      if (!isDamagedRead(e)) throw e;
      return false;
    },
  );

/** Write each file in order and verify it. Every file is checked before the first one is sent. Returns the paths written. */
export async function writeCardFiles(input: {
  session: DkSession;
  reader: HeaderReader;
  writes: readonly { id: string; path: string; bytes: Uint8Array; kind?: 'service' }[];
  /** Called after each upload, before its read back. */
  wrote?: () => void;
  check?: () => void;
  emit?: Emit;
}): Promise<string[]> {
  const { session: s, reader, writes, wrote, check = () => {}, emit = () => {} } = input;
  if (!writes.length) return [];
  for (const w of writes) requireCardFile(reader, w.path, w.bytes);
  const info = await s.info();
  const written: string[] = [];
  for (const w of writes) {
    check();
    const { id, path, bytes, kind } = w;
    const service = kind ? { kind } : {};
    emit({ event: 'upload', id, path, bytes: bytes.length, ...service });
    await putCardFile(s, reader, path, bytes, uploadProgress(emit, id, bytes.length, kind));
    wrote?.();
    await verifyStored(s, info, { id, path, hash: fileHashHex(bytes), ...service }, emit);
    written.push(w.path);
  }
  return written;
}
