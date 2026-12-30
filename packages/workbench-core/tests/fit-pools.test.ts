// The fit request and the needs rows are built from the live pools and the catalogue; the rule is Rust (`pk_fit`), so a fake reader stands in for it.
import { expect, test } from 'vitest';
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { fitPools, needRows, poolTitle } from '../src/modules/fit-pools.ts';
import { fitsNow, setFitReader, type FitRequest } from '../src/modules/fit.ts';
import type { PoolInfo } from '../src/gen_resources.ts';

const entry = (id: string, limit: number, used: number, largest: number): PoolEntry => ({
  owner: poolHash(id.split('.')[0]!),
  name: poolHash(id.split('.')[1]!),
  limit,
  used,
  largest,
  limitKind: 2,
});

/** A catalogue of one core pool, a counted pool and a per-voice cost pool that draws from the DSP load. */
const info = (id: string, over: Partial<PoolInfo>): PoolInfo => ({
  id,
  ownerHash: poolHash(id.split('.')[0]!),
  hash: poolHash(id.split('.')[1]!),
  limit: null,
  limitKind: 'budget',
  label: null,
  unit: 'rows',
  title: null,
  aggregate: null,
  scale: null,
  drawsFrom: null,
  ...over,
});
const CATALOGUE: PoolInfo[] = [
  info('core.dsp_cost', { unit: 'instructions', title: 'DSP load', label: 'LOAD' }),
  info('machines.types', { label: 'MACH', aggregate: 'sum' }),
  info('machines.voice_cost', { aggregate: 'max', scale: 'profile:dsp_voices', drawsFrom: 'core.dsp_cost' }),
];

test('a pool takes its words from the catalogue; a pool it does not know is passed as it is', () => {
  const [dsp, types, other] = fitPools(
    [entry('core.dsp_cost', 1000, 0, 0), entry('machines.types', 8, 2, 6), entry('x.unknown', 1, 0, 1)],
    undefined,
    CATALOGUE,
  );
  expect(dsp).toMatchObject({ title: 'DSP load', label: 'LOAD', limit: 1000 });
  expect(types).toMatchObject({ label: 'MACH', used: 2 });
  expect(types).not.toHaveProperty('scale');
  expect(other).toEqual({ owner: poolHash('x'), name: poolHash('unknown'), limit: 1, used: 0, largest: 1 });
});

test('a pool that counts its largest claim for every voice has the voices as its scale, and draws from its parent', () => {
  const voice = entry('machines.voice_cost', 0xffffffff, 400, 100);
  const [withVoices] = fitPools([voice], 8, CATALOGUE);
  expect(withVoices).toMatchObject({
    scale: 8,
    parentOwner: poolHash('core'),
    parentName: poolHash('dsp_cost'),
  });
  // without the profile's voices they are read back from the pool: used units are largest * scale
  expect(fitPools([voice], undefined, CATALOGUE)[0]!.scale).toBe(4);
  // nothing loaded says nothing: the pool stays a sum
  expect(fitPools([entry('machines.voice_cost', 0xffffffff, 0, 0)], undefined, CATALOGUE)[0]).not.toHaveProperty(
    'scale',
  );
});

test('the claims of a module are rows named from the catalogue, with hashes for a pool it lacks', () => {
  const rows = needRows(
    [
      { owner: poolHash('machines'), pool: poolHash('types'), units: 1 },
      { owner: 1, pool: 0xab, units: 5 },
    ],
    CATALOGUE,
  );
  expect(rows[0]).toEqual({ pool: 'MACH', units: 1, unit: 'rows', limitKind: 'budget' });
  expect(rows[1]).toEqual({ pool: '0x00000001.0x000000ab', units: 5, unit: '', limitKind: null });
});

test("the fit request carries the live pools and the needs; the verdict is the reader's", () => {
  let seen: FitRequest | undefined;
  setFitReader({
    fit: (req) => {
      seen = req;
      return { each: [null], set: null, line: '' };
    },
  });
  expect(fitsNow({ ARENA: 32, claims: [] }, [entry('core.arena', 100, 10, 90)], true)).toBeNull();
  expect(seen?.empty).toBe(true);
  expect(seen?.pools[0]).toMatchObject({ limit: 100, used: 10, largest: 90 });
  expect(seen?.needs).toEqual([{ ARENA: 32, claims: [] }]);
  expect(poolTitle(poolHash('core'), poolHash('arena'))).toBe('CPU memory');
  expect(poolTitle(1, 2)).toBeUndefined();
});

test('a pool of a service is named from the generated catalogue by the two hashes the device reports', () => {
  // the default catalogue path (`poolByHash`): the effect slots of the fx service, as a CAPACITY reply names them
  const [slots] = fitPools([entry('fx.slots', 3, 3, 0)]);
  expect(slots).toMatchObject({ label: 'FX', title: 'effects in the chain', limit: 3, used: 3 });
  expect(poolTitle(slots!.owner, slots!.name)).toBe('effects in the chain');
});

test('a claim on a resource that a loaded service does not offer is in the request; no other claim adds a pool', () => {
  let seen: FitRequest | undefined;
  setFitReader({
    fit: (req) => {
      seen = req;
      return { each: [null], set: null, line: '' };
    },
  });
  const claim = (owner: string, pool: string) => ({ owner: poolHash(owner), pool: poolHash(pool), units: 1 });
  const live = [entry('core.arena', 100, 10, 90), entry('fx.slots', 3, 1, 3)];
  // offered, not offered (twice: one pool), a service that is not loaded, an unknown core name
  const claims = [claim('fx', 'slots'), claim('fx', 'widgets'), claim('fx', 'widgets')];
  fitsNow({ claims: [...claims, claim('lfo', 'shapes'), claim('core', 'record')] }, live);
  expect(seen?.pools.slice(live.length)).toEqual([
    { owner: poolHash('fx'), name: poolHash('widgets'), limit: 0, used: 0, largest: 0, notOffered: true },
  ]);
});
