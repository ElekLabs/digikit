import { describe, expect, it } from 'vitest';
import { cacheLines, reruns, statusOf } from '../cache-status.mjs';

describe('cache status', () => {
  const status = statusOf(['a', 'b', 'c'], { a: 'h1', b: 'h2', c: null }, (h) => h === 'h1');
  it('a task is a hit only with a hash found in a cache', () => {
    expect(status).toEqual({ a: 'hit', b: 'rerun', c: 'rerun' });
    expect(reruns(status)).toEqual(['b', 'c']);
  });
  it('counts hits and reruns', () => {
    expect(cacheLines(status).at(-1)).toContain('1 hits, 2 reruns of 3 tasks');
  });
});
