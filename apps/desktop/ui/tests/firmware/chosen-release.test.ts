import { expect, it } from 'vitest';
import { chosenRelease } from '../../src/firmware/explore/chosen-release';

const releases = [{ sha256: 'aa' }, { sha256: 'bb' }];

it.each([
  { when: 'the user chose one', chosen: 'bb', all: releases, target: 'aa', expected: 'bb' },
  { when: 'the target is identified', chosen: undefined, all: releases, target: 'BB', expected: 'bb' },
  { when: 'the target is none of them', chosen: undefined, all: releases, target: 'cc', expected: 'aa' },
  { when: 'the target is not identified', chosen: undefined, all: releases, target: undefined, expected: 'aa' },
  { when: 'there is no release', chosen: undefined, all: [], target: 'aa', expected: undefined },
])('when $when: $expected', ({ chosen, all, target, expected }) => {
  expect(chosenRelease(chosen, all, target)).toBe(expected);
});
