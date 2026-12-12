import { describe, expect, it } from 'vitest';
import { poolHash, type PoolEntry } from '@digi/dk-session';
import { arenaOf } from '../src/dev/arena.ts';

const pool = (owner: string, name: string, limit: number, used: number, largest: number): PoolEntry => ({
  owner: poolHash(owner),
  name: poolHash(name),
  limit,
  used,
  largest,
  limitKind: 0,
});

describe('arenaOf', () => {
  it('reads total, free and the largest block from the core arena pool', () => {
    const pools = [pool('core', 'store', 1, 1, 0), pool('core', 'arena', 1000, 300, 450)];
    expect(arenaOf(pools)).toEqual({ total: 1000, free: 700, largest: 450 });
  });
  it('is null when the reply has no arena pool', () => {
    expect(arenaOf([pool('core', 'store', 1, 1, 0)])).toBeNull();
  });
});
