import { describe, expect, it } from 'vitest';
import { classifyService, type Surface } from '../src/index.ts';

const surface = (imports: [string, string][], records: [string, number, number][] = [], claims = 'a'): Surface => ({
  service: 'samples',
  imports: imports.map(([name, sig]) => ({ name, sig })),
  records: records.map(([name, kind, len]) => ({ name, kind, len })),
  declared: Object.fromEntries(
    records.map(([name, kind, len]) => [`record:${name}`, JSON.stringify({ kind, len, claims })]),
  ),
});

describe('service surface classes', () => {
  const base = surface([['dk_a', 'i32 (u32)']], [['rec', 1, 16]]);
  it('is none for the same surface', () => {
    expect(classifyService(base, structuredClone(base)).class).toBe('none');
  });
  it('is additive when an import is added', () => {
    const r = classifyService(
      base,
      surface(
        [
          ['dk_a', 'i32 (u32)'],
          ['dk_b', 'void ()'],
        ],
        [['rec', 1, 16]],
      ),
    );
    expect(r).toEqual({
      class: 'additive',
      reasons: [{ id: 'samples:import:dk_b', class: 'additive', what: 'added' }],
    });
  });
  it('is breaking when a signature or a record length changes, or an import goes', () => {
    expect(classifyService(base, surface([['dk_a', 'i32 (u32, u32)']], [['rec', 1, 16]])).class).toBe('breaking');
    expect(classifyService(base, surface([['dk_a', 'i32 (u32)']], [['rec', 1, 20]])).class).toBe('breaking');
    expect(classifyService(base, surface([], [['rec', 1, 16]])).class).toBe('breaking');
  });
  it('is breaking when a record field the surface file does not carry changes', () => {
    const r = classifyService(base, surface([['dk_a', 'i32 (u32)']], [['rec', 1, 16]], 'b'));
    expect(r.class).toBe('breaking');
    expect(r.reasons[0]?.id).toBe('samples:record:rec');
  });
});
