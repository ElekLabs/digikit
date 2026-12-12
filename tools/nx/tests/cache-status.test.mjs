import { describe, expect, it } from 'vitest';
import { cacheLines, localCacheDir, parseHashes, reruns, statusOf } from '../cache-status.mjs';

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

describe('cache status when a lookup cannot tell', () => {
  it('marks a hash the lookup could not answer unknown, and counts it apart', () => {
    const status = statusOf(['a', 'b'], { a: 'h1', b: 'h2' }, (h) => (h === 'h1' ? true : undefined));
    expect(status).toEqual({ a: 'hit', b: 'unknown' });
    expect(cacheLines(status).at(-1)).toContain('1 hits, 0 reruns, 1 unknown of 2 tasks');
  });
});

describe('parseHashes', () => {
  it('reads the last line as an object and returns null for anything else', () => {
    expect(parseHashes('noise\n{"a":"h"}\n')).toEqual({ a: 'h' });
    expect(parseHashes('Error: boom\n    at x (y.js:1)')).toBeNull();
    expect(parseHashes('')).toBeNull();
    expect(parseHashes('[1]')).toBeNull();
  });
});

describe('localCacheDir', () => {
  const read = (text) => () => text;
  it('takes the environment, then nx.json, then the default', () => {
    expect(localCacheDir('/r', { NX_CACHE_DIRECTORY: '/c' }, read('{}'))).toBe('/c');
    expect(localCacheDir('/r', {}, read('{"cacheDirectory":"x/cache"}'))).toBe('/r/x/cache');
    expect(localCacheDir('/r', {}, read('{}'))).toBe('/r/.nx/cache');
  });
  it('is unknown when nx.json cannot be read', () => {
    expect(localCacheDir('/r', {}, read('{oops'))).toBeNull();
  });
});
