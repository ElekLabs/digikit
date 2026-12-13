import { describe, expect, it } from 'vitest';
import { ProfileKey, changedComponents, keyOf } from '../pgo/profile-key.mjs';

const targets = {
  dn2: { manifest: 'apps/d/Cargo.toml', features: 'f' },
  dt2: { manifest: 'c/Cargo.toml', features: 'f' },
  both: { manifest: 'c/Cargo.toml', features: 'f' },
};

const make = ({ rustc = 'rustc 1', reset = false, lock = 'L', sources = 'S', cores = { dn2: 'G1', dt2: 'G2' } } = {}) =>
  new ProfileKey({
    root: '/r',
    targets,
    graphs: { load: () => ({ packages: ['packages/a'], locked: lock }) },
    digests: {
      tree: (top) => ({ digest: top.endsWith('/a') ? sources : `core:${top}`, count: 2 }),
      treeIfPresent: (top) => ({ digest: top ? `core:${top}` : 'absent', count: 1 }),
      save: () => {},
      list: () => [],
      file: () => '',
    },
    toolchain: { rustcVersion: () => rustc, triple: 'T' },
    workloads: () => ({ dt2: [['s.json', ['x', 'y']]] }),
    resetFixture: () => reset,
    desktopDir: 'apps/d',
    cores: {
      select: (device, given) => ({
        gen: given.gen ?? cores.dn2,
        gen2: device === 'both' ? (given.gen2 ?? cores.dt2) : undefined,
      }),
    },
  });

const keyFor = (key, device = 'dn2', cores) => key.compute(device, cores).key;

describe('ProfileKey.compute', () => {
  it('moves with the sources, the lock entries, the core and the compiler', () => {
    const base = keyFor(make());
    expect(keyFor(make({ sources: 'S2' }))).not.toBe(base);
    expect(keyFor(make({ lock: 'L2' }))).not.toBe(base);
    expect(keyFor(make({ rustc: 'rustc 2' }))).not.toBe(base);
    expect(keyFor(make(), 'dn2', { gen: '/other' })).not.toBe(base);
    expect(keyFor(make())).toBe(base);
  });

  it('names the workload of each target, so no two targets share a key', () => {
    const key = make();
    const keys = ['dn2', 'dt2', 'both'].map((d) => keyFor(key, d));
    expect(new Set(keys).size).toBe(3);
  });

  it('holds the second core and the reset input in the key of both only', () => {
    const base = keyFor(make(), 'both');
    expect(keyFor(make(), 'both', { gen2: '/other' })).not.toBe(base);
    expect(keyFor(make({ reset: true }), 'both')).not.toBe(base);
    expect(keyFor(make({ reset: true }), 'dn2')).toBe(keyFor(make(), 'dn2'));
  });

  it('is the same for the same components in any order', () => {
    expect(keyOf({ a: '1', b: '2' })).toBe(keyOf({ b: '2', a: '1' }));
  });
});

describe('changedComponents', () => {
  it('names the components that are new or hold another value', () => {
    expect(changedComponents({ a: '1', b: '2', c: '3' }, { a: '1', b: 'x' })).toEqual(['b', 'c']);
    expect(changedComponents({ a: '1' }, undefined)).toEqual(['a']);
  });
});
