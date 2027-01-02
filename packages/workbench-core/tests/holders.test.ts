// Who holds a full resource: the claims of the loaded modules' files and the device's counts read into a sentence (src/modules/holders.ts).
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { holdersText, loadedClaims, type Held } from '../src/modules/holders.ts';
import { FakeHeaders } from '../src/modules/fake-headers.ts';
import { libraryModule } from '../src/modules/library-module.ts';
import { refusalReason } from '../src/transfer/refusal-text.ts';
import { dkm, headers } from './library-fixtures.ts';

const lfo = { owner: poolHash('lfo'), pool: poolHash('shapes') };
const count = (used: number): PoolEntry[] => [
  { owner: lfo.owner, name: lfo.pool, limit: 8, used, largest: 0, limitKind: 0 },
];
const holds = (module: string, units: number): Held => ({ module, claims: [{ ...lfo, units }] });
const unread: Held = { module: 'c', claims: null };
const text = (held: Held[], used?: number) =>
  holdersText(held, lfo.owner, lfo.pool, used === undefined ? null : count(used));

test('the largest share leads, and what the files do not explain is counted', () => {
  expect(text([holds('a', 2), holds('b', 6)], 8)).toBe('b uses 6 shapes, a uses 2 shapes');
  expect(text([holds('a', 1)], 2)).toBe('a uses 1 shape, 1 more in use');
  expect(text([{ module: 'a', claims: [] }], 2)).toBe('2 in use');
});

test('a module whose file is not known is said, and no sum is ever wrong', () => {
  expect(text([holds('a', 6), unread], 8)).toBe('a uses 6 shapes, 2 more in use, what c uses is not known');
  expect(text([holds('a', 8), unread], 8)).toBe('a uses 8 shapes');
  expect(text([holds('a', 6), unread])).toBe('a uses 6 shapes, what c uses is not known');
  // the files claim more than the device counts: they are not what is loaded
  expect(text([holds('a', 8)], 2)).toBeUndefined();
  expect(text([{ module: 'a', claims: [] }])).toBeUndefined();
});

test('a module claims what its card file says, else what the library build of its version does', async () => {
  const onCard = dkm('test/card');
  const built = (await libraryModule(headers, dkm('test/built'), () => ({ claims: [{ ...lfo, units: 3 }] })))!;
  const reader = new FakeHeaders();
  reader.add(onCard, { version: 0x000102, table: { claims: [[lfo.owner, lfo.pool, 5]] } });
  const card = [{ path: 'modules/card.dkm', size: onCard.length, hash: 'h' }];
  const read = { 'modules/card.dkm': { head: onCard } };
  const loaded = ['test/card', 'test/built', 'test/gone'];
  expect(loadedClaims(reader, loaded, {}, card, read, [built]).map((h) => h.claims?.[0]?.units)).toEqual([
    5,
    3,
    undefined,
  ]);
  // another version is loaded than the files are
  const other = { 'test/card': '9.0.0', 'test/built': '9.0.0' };
  expect(loadedClaims(reader, loaded, other, card, read, [built]).every((h) => h.claims === null)).toBe(true);
});

test('a refused load names who holds the pool', () => {
  const word = (5 << 24) | (3 << 16) | (lfo.pool & 0xffff);
  const names = { services: [], held: [holds('lfo_shapes_1', 8)], capacity: count(8) };
  expect(refusalReason(word, 'modules/b.dkm', names)).toBe(
    'Not enough shapes for b: LFO shapes is full: lfo_shapes_1 uses 8 shapes. Unload a module that uses it.',
  );
  expect(refusalReason(word, 'modules/b.dkm', { services: [] })).toBe(
    'Not enough shapes for b: lfo.shapes (LFO shapes) is short. Unload a module that uses it.',
  );
});
