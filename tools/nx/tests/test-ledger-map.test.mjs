import { describe, expect, it } from 'vitest';
import { applyMap, parseMap } from '../test-ledger-map.mjs';

const c = (id, extra = {}) => ({ id, level: 'e2e', dsp: 'zero', ...extra });
const run = (oldIds, newIds, map, allow) =>
  applyMap(
    { cases: oldIds.map((i) => (typeof i === 'string' ? c(i) : i)) },
    { cases: newIds.map((i) => (typeof i === 'string' ? c(i) : i)) },
    parseMap(map),
    allow,
  );

describe('ledger rename map', () => {
  it('accepts a plain rename', () => {
    const r = run(['v|a.ts|x'], ['v|b.ts|y'], 'v|a.ts|x -> v|b.ts|y');
    expect(r.errors).toEqual([]);
    expect(r.mapped).toBe(1);
  });

  it('expands a file prefix and keeps the names', () => {
    const r = run(['v|a.ts|x', 'v|a.ts|y'], ['v|b.ts|x', 'v|b.ts|y'], 'v|a.ts|* -> v|b.ts|*');
    expect(r.errors).toEqual([]);
    expect(r.mapped).toBe(2);
  });

  it('accepts a drop covered by a case of NEW and rejects an absent cover', () => {
    expect(run(['v|a|x', 'v|a|y'], ['v|a|y'], 'v|a|x -> dropped: covered by v|a|y').errors).toEqual([]);
    expect(run(['v|a|x'], ['v|a|y'], 'v|a|x -> dropped: covered by v|a|z').errors).toHaveLength(1);
  });

  it('rejects a removed case that is neither mapped nor allowed', () => {
    expect(run(['v|a|x'], [], '').errors).toHaveLength(1);
    expect(run(['v|a|x'], [], '', ['v|a|*']).errors).toEqual([]);
  });

  it('rejects a target absent from NEW', () => {
    expect(run(['v|a|x'], ['v|b|y'], 'v|a|x -> v|b|z').errors.some((e) => e.includes('target absent'))).toBe(true);
  });

  it('requires the marker when devices, dsp or level changed', () => {
    const old = [c('v|a|x', { devices: ['dt2'] })];
    const next = [c('v|b|x', { devices: ['dt2', 'dn2'], level: 'test' })];
    expect(run(old, next, 'v|a|x -> v|b|x').errors).toHaveLength(2);
    const ok = run(old, next, 'v|a|x -> v|b|x [devices,level changed]');
    expect(ok.errors).toEqual([]);
    expect(ok.levelMoves).toBe(1);
  });

  it('rejects a stale line and lists an added case no line explains', () => {
    expect(run(['v|a|x'], ['v|a|x'], 'v|a|x -> v|b|x').errors.some((e) => e.includes('stale'))).toBe(true);
    expect(run([], ['v|n|new'], '').unexplained).toEqual(['v|n|new']);
  });
});
