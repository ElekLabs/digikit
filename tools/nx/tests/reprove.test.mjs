import { describe, expect, it } from 'vitest';
import { provenLines, splitReprove } from '../reprove.mjs';

const set = (...a) => new Set(a);

describe('splitReprove', () => {
  it('reruns only tasks that moved and are selected since the gated head', () => {
    const r = splitReprove({
      tasks: ['a', 'b', 'c', 'd'],
      moved: set('a', 'b', 'c'),
      selectedSince: set('a', 'd'),
    });
    expect(r.rerun).toEqual(['a']);
    expect(r.proven).toEqual(['b', 'c']);
  });

  it('keeps a task whose key could not be computed as a rerun', () => {
    const r = splitReprove({ tasks: ['a'], moved: set(), selectedSince: set(), unkeyed: set('a') });
    expect(r.rerun).toEqual(['a']);
  });
});

describe('provenLines', () => {
  it('counts, or lists under why', () => {
    expect(provenLines([], 'abc')).toEqual([]);
    expect(provenLines(['a', 'b'], 'abc')).toHaveLength(1);
    expect(provenLines(['a', 'b'], 'abc', true)).toEqual([
      '  reproved by the gate at abc: a',
      '  reproved by the gate at abc: b',
    ]);
  });
});
