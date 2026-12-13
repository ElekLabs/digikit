// device-literals: allow
import { describe, expect, it } from 'vitest';
import { coverage, ringOf, windowOf } from '../rotating-runs.mjs';

const projects = [
  {
    name: 'p',
    targets: ['test-device--a--dn2', 'test-device--a--dt2', 'test-device--b--st', 'build', 'test-device-full--c--dn2'],
  },
  { name: 'q', targets: ['test-device--dn2'] },
  { name: 'basicCheck', targets: ['test-device--s--dn2'] },
];

describe('ringOf', () => {
  it('lists the device runs of the graph by id, not by file path, leaving the excluded project out', () => {
    const ring = ringOf(projects, ['basicCheck']);
    expect([...ring].sort()).toEqual([
      'p:test-device--a--dn2',
      'p:test-device--a--dt2',
      'p:test-device--b--st',
      'q:test-device--dn2',
    ]);
  });
});

describe('windowOf', () => {
  const ring = ['h0', 'h1', 'h2', 'h3', 'h4'];
  it('takes successive windows that wrap and cover the ring', () => {
    expect(windowOf(ring, 0, 2)).toEqual(['h0', 'h1']);
    expect(windowOf(ring, 2, 2)).toEqual(['h4', 'h0']);
    const seen = new Set([0, 1, 2].flatMap((p) => windowOf(ring, p, 2)));
    expect(seen.size).toBe(5);
  });
  it('is empty when off and never exceeds the ring', () => {
    expect(windowOf(ring, 3, 0)).toEqual([]);
    expect(windowOf(ring, 3, 9)).toHaveLength(5);
  });
});

describe('coverage', () => {
  it('counts the device runs of the last gates and names those not covered', () => {
    const ring = ['h0', 'h1', 'h2', 'h3', 'h4'];
    const c = coverage(ring, 3, 2, 2);
    expect(c.covered).toBe(4);
    expect(c.never).toHaveLength(1);
    expect(c.gatesToCover).toBe(3);
  });
});
