// What a card file is (card/contents.ts) by what the one reader (card/read.ts) got of it, over a session of two methods.
import { DkError, HEADER_BYTES, type DkSession } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { readCardFile } from '../src/card/read.ts';
import { FakeHeaders } from '../src/modules/fake-headers.ts';

const file = new Uint8Array(700);
file.set(new TextEncoder().encode('a/x'), 0x40);
const headers = new FakeHeaders();
headers.add(file, { size: file.length });
const other = new Uint8Array(700).fill(9);

/** A card with `bytes` at every path; `refuse` names the status that a read from `from` on is answered with. */
const card = (bytes: Uint8Array, refuse?: { status: 'E_READ' | 'E_BUSY'; from: number }) => {
  const read = async (_path: string, from: number, len: number) => {
    if (refuse && from + len > refuse.from) throw new DkError({ error: 'no', kind: 'device', status: refuse.status });
    return { size: bytes.length, bytes: bytes.subarray(from, from + len) };
  };
  return { read, header: async (path: string) => (await read(path, 0, HEADER_BYTES)).bytes } as unknown as DkSession;
};
const what = async (s: DkSession, size: number) =>
  (await readCardFile(s, headers, { path: 'modules/x.dkm', size, hash: 'h' })).state;

test('a file that is all there is whole; one of another format is foreign', async () => {
  expect(await what(card(file), 700)).toBe('whole');
  expect(await what(card(other), 700)).toBe('foreign');
});

test('cut short, on a bad sector or empty: damaged', async () => {
  expect(await what(card(file.subarray(0, 512)), 512)).toBe('damaged');
  expect(await what(card(file, { status: 'E_READ', from: 0 }), 700)).toBe('damaged');
  expect(await what(card(new Uint8Array(0)), 0)).toBe('damaged');
});

test('a busy device says nothing of the file: the read throws', async () => {
  await expect(what(card(file, { status: 'E_BUSY', from: 0 }), 700)).rejects.toThrow('no');
});
