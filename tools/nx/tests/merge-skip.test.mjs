import { describe, expect, it } from 'vitest';
import { takenFromEitherParent } from '../merge-skip.mjs';

describe('files a merge takes unchanged', () => {
  it('skips a staged blob equal to HEAD or MERGE_HEAD, checks one the merge wrote', () => {
    expect(takenFromEitherParent('a1', 'a1', 'b2')).toBe(true);
    expect(takenFromEitherParent('b2', 'a1', 'b2')).toBe(true);
    expect(takenFromEitherParent('c3', 'a1', 'b2')).toBe(false);
  });
  it('checks a file absent from both parents and ignores a missing index entry', () => {
    expect(takenFromEitherParent('c3', null, null)).toBe(false);
    expect(takenFromEitherParent(null, null, null)).toBe(false);
  });
});
