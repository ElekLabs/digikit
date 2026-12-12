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
    const old = [c('v|a|x', { devices: ['a'] })];
    const next = [c('v|b|x', { devices: ['a', 'b'], level: 'test' })];
    expect(run(old, next, 'v|a|x -> v|b|x').errors).toHaveLength(2);
    const ok = run(old, next, 'v|a|x -> v|b|x [devices,level changed]');
    expect(ok.errors).toEqual([]);
    expect(ok.levelMoves).toBe(1);
  });

  it('rejects a stale line and lists an added case no line explains', () => {
    expect(run(['v|a|x'], ['v|a|x'], 'v|a|x -> v|b|x').errors.some((e) => e.includes('stale'))).toBe(true);
    expect(run([], ['v|n|new'], '').unexplained).toEqual(['v|n|new']);
  });

  describe('pins', () => {
    const f = (file, name) => c(`v|${file}|${name}`, { file });
    const pinRun = (oldPins, newPins, map = '') =>
      applyMap(
        { cases: [f('m/tests/rig/a.rig.test.ts', 'x')] },
        { cases: [f('n/tests/rig/a.rig.test.ts', 'x')] },
        parseMap(`v|m/tests/rig/a.rig.test.ts|x -> v|n/tests/rig/a.rig.test.ts|x\n${map}`),
        [],
        { old: oldPins, new: newPins },
      );
    const pin = 'm/tests/rig/fingerprint/mod.x.case.json';

    it('accepts a pin that moved with its tests', () => {
      const r = pinRun([pin], ['n/tests/rig/fingerprint/mod.x.case.json']);
      expect(r.errors).toEqual([]);
      expect(r.pinsMoved).toBe(1);
    });

    it('rejects an orphaned pin and accepts it when the line declares the new name', () => {
      expect(pinRun([pin], []).errors).toHaveLength(1);
      const renamed = 'n/tests/rig/fingerprint/mod.x.new-case.json';
      expect(pinRun([pin], [renamed], `pin ${pin} -> ${renamed}`).errors).toEqual([]);
    });

    it('requires the fingerprint of the new key when a rig case title changes in place', () => {
      const file = 'm/tests/rig/a.rig.test.ts';
      const old = `m/tests/rig/fingerprint/mod.x.old-title.json`;
      const run = (newPins, map = '') =>
        applyMap(
          { cases: [{ ...f(file, 'mod a old title'), name: 'mod a old title' }] },
          { cases: [{ ...f(file, 'mod a new title'), name: 'mod a new title' }] },
          parseMap(`v|${file}|mod a old title -> v|${file}|mod a new title\n${map}`),
          [],
          { old: [old], new: newPins },
        );
      expect(run([old]).errors).toHaveLength(1);
      expect(run(['m/tests/rig/fingerprint/mod.x.new-title.json']).errors).toEqual([]);
      expect(run([old, 'm/tests/rig/fingerprint/mod.x.new-title.json']).errors).toHaveLength(1);
    });

    it('rejects a pin left at the old place', () => {
      expect(pinRun([pin], [pin, 'n/tests/rig/fingerprint/mod.x.case.json']).errors).toHaveLength(1);
    });
  });
});
