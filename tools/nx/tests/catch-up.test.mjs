import { describe, expect, it } from 'vitest';
import { cacheStatus, catchUpReport, halvesToRerun, pickRecord } from '../catch-up.mjs';

const rec = (commit, extra = {}) => ({
  dir: commit,
  record: { scope: 'owned', commit, halves: [{ id: `p:${commit}` }], ...extra },
});

describe('pickRecord', () => {
  it('refuses when no gate record exists', () => {
    expect(pickRecord([]).error).toContain('gate this branch first');
  });
  it('skips whole-tier records, empty records and earlier catch-ups', () => {
    const r = pickRecord([rec('a'), { dir: 'w', record: { scope: 'all', halves: [] } }, rec('c', { catchUp: {} })]);
    expect(r.record.commit).toBe('a');
  });
  it('takes the newest record whose commit is behind the head, and refuses when none is', () => {
    const records = [rec('a'), rec('b'), rec('c')];
    expect(pickRecord(records, { reaches: (c) => c !== 'c' }).record.commit).toBe('b');
    expect(pickRecord(records, { reaches: () => false }).error).toContain('ancestor');
  });
});

describe('cacheStatus', () => {
  const out = ['> nx run a:t  [local cache]', '> nx run b:t  [remote cache]', '> nx run c:t', 'junk'].join('\n');
  it('reads hits from the task lines and reruns for the rest', () => {
    const s = cacheStatus(out, ['a:t', 'b:t', 'c:t', 'd:t']);
    expect(s).toEqual({ 'a:t': 'hit', 'b:t': 'hit', 'c:t': 'rerun', 'd:t': 'rerun' });
    expect(catchUpReport(s, { from: 'x', to: 'y' }).at(-1)).toContain('2 cache hits, 2 reruns of 4');
  });
  it('lists the record halves in order', () => {
    expect(halvesToRerun({ halves: [{ id: 'p:a' }, { id: 'q:b' }] })).toEqual(['p:a', 'q:b']);
  });
});
