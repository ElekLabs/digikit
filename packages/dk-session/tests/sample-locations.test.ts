import { describe, expect, test } from 'vitest';
import { resolveSamplePath, sampleLocations } from '../src/sample-locations.ts';

const info = (over: { card_read_only?: boolean; card_state?: number } = {}) => ({
  card_read_only: false,
  card_state: 0,
  ...over,
});

describe('sampleLocations', () => {
  test('a single-location device offers that location', () => {
    expect(sampleLocations(['stock-rpc'], null)).toMatchObject([
      { kind: 'stock-rpc', label: '+Drive Samples', apply: 'live' },
    ]);
    expect(sampleLocations(['digikit'], info())).toMatchObject([{ kind: 'digikit', apply: 'live', readOnly: false }]);
  });

  test('a slot device lists its slots first and the pool only with the runtime', () => {
    const kinds = ['stock-slots', 'digikit'] as const;
    expect(sampleLocations(kinds, null, 'restart')).toMatchObject([{ kind: 'stock-slots', apply: 'restart' }]);
    const both = sampleLocations(kinds, info(), 'restart');
    expect(both.map((l) => l.kind)).toEqual(['stock-slots', 'digikit']);
    expect(both[1]).toMatchObject({ apply: 'live' });
    expect(both[1]?.description).toMatch(/Sample Slots/);
  });

  test('the pool is read-only or unavailable from the card state', () => {
    const kinds = ['stock-slots', 'digikit'] as const;
    expect(sampleLocations(kinds, info({ card_read_only: true }))[1]).toMatchObject({ readOnly: true });
    expect(sampleLocations(kinds, info({ card_state: 5 }))[1]?.unavailable).toMatch(/too small/);
    expect(sampleLocations(['digikit'], null)[0]?.unavailable).toMatch(/runtime is required/);
  });
});

describe('resolveSamplePath', () => {
  const two = (over = {}) => sampleLocations(['stock-slots', 'digikit'], info(over));

  test('one location takes the path as it is', () => {
    const one = sampleLocations(['stock-rpc'], null);
    expect(resolveSamplePath(one, 'a/b')).toMatchObject({ location: { kind: 'stock-rpc' }, folder: 'a/b' });
    expect(resolveSamplePath(one, '')).toMatchObject({ folder: '' });
  });

  test('several locations: the first segment names the location, the empty path lists them', () => {
    expect(resolveSamplePath(two(), 'digikit/x/y/')).toMatchObject({ location: { kind: 'digikit' }, folder: 'x/y' });
    expect(resolveSamplePath(two(), 'stock-slots')).toMatchObject({ location: { kind: 'stock-slots' }, folder: '' });
    expect(resolveSamplePath(two(), '').location).toBeUndefined();
  });

  test('refuses an unknown location, a write without one, a slot on a folder store, a write to read-only', () => {
    expect(() => resolveSamplePath(two(), 'x/y')).toThrow(/unknown sample location "x"/);
    expect(() => resolveSamplePath(two(), '', { write: true })).toThrow(/name a sample location/);
    expect(() => resolveSamplePath(two(), 'digikit/a', { slot: true })).toThrow(/numbered sample slots/);
    expect(resolveSamplePath(two(), 'stock-slots', { slot: true }).location?.kind).toBe('stock-slots');
    expect(() => resolveSamplePath(two({ card_read_only: true }), 'digikit/a', { write: true })).toThrow(/read-only/);
    expect(resolveSamplePath(two({ card_read_only: true }), 'digikit/a').folder).toBe('a');
    expect(() => resolveSamplePath(two({ card_state: 5 }), 'digikit/a')).toThrow(/too small/);
  });
});
