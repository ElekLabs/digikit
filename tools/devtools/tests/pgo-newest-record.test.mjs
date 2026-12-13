import { describe, expect, it } from 'vitest';
import { pickNewest } from '../pgo/newest-record.mjs';

const by = (name, trainedAt, fileTime = 0) => ({ record: { name }, trainedAt, fileTime });

describe('pickNewest', () => {
  it('takes the by-key record with the latest training time', () => {
    expect(pickNewest(undefined, [by('a', 5), by('b', 9), by('c', 7)])).toEqual({ name: 'b' });
  });

  it('breaks a tie of training times by file time, and keeps the first of equal ones', () => {
    expect(pickNewest(undefined, [by('a', 0, 3), by('b', 0, 8)])).toEqual({ name: 'b' });
    expect(pickNewest(undefined, [by('a', 4, 1), by('b', 4, 1)])).toEqual({ name: 'a' });
  });

  it('takes the manifest unless a by-key record is newer than it', () => {
    const manifest = { record: { name: 'manifest' }, time: 10 };
    expect(pickNewest(manifest, [by('a', 10), by('b', 3)])).toEqual({ name: 'manifest' });
    expect(pickNewest(manifest, [by('a', 11)])).toEqual({ name: 'a' });
  });

  it('counts a record from before the time was recorded as oldest', () => {
    expect(pickNewest({ record: { name: 'manifest' }, time: 2 }, [by('old', 0, 99)])).toEqual({ name: 'manifest' });
  });

  it('has no record when the device has no profile at all', () => {
    expect(pickNewest(undefined, [])).toBeUndefined();
  });
});
