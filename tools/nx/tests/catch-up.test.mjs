import { describe, expect, it } from 'vitest';
import { catchUpPairs, catchUpReport } from '../catch-up.mjs';

const ran = new Set(['a:test-device--x--d1', 'b:test-device--y--d1', 'c:test-conformance']);
const text = (kept, left) =>
  catchUpReport({ kept, left, from: 'B', to: 'M', ownWhy: () => 'owner f', mainWhy: () => 'via p' }).join('\n');

describe('catchUpPairs', () => {
  it('keeps nothing when main touched none of the selected halves', () => {
    const r = catchUpPairs({ ran, reached: new Set(['z:test-device--q--d1']) });
    expect(r.kept).toEqual([]);
    expect(r.left).toHaveLength(3);
    expect(text(r.kept, r.left)).toContain('intersection empty: merge as is');
  });
  it('keeps the halves both sides reach', () => {
    const r = catchUpPairs({ ran, reached: new Set(['b:test-device--y--d1', 'z:other']) });
    expect(r.kept).toEqual(['b:test-device--y--d1']);
    expect(text(r.kept, r.left)).toContain('catch-up b:test-device--y--d1: own owner f; main via p');
  });
  it('keeps every selected half when main changed a hub', () => {
    const r = catchUpPairs({ ran, reached: new Set([...ran, 'z:other']) });
    expect(r.kept).toEqual([...ran]);
    expect(r.left).toEqual([]);
    expect(text(r.kept, r.left)).not.toContain('empty');
  });
});
