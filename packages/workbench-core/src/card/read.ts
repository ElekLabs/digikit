// The reads of a store file and of its header.
import { DkError, DkSession, HEADER_BYTES } from '@digi/dk-session';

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
