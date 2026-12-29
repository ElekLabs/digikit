import { expect, it } from 'vitest';
import { shownPage, shownResults } from '../../src/firmware/explore/shown-answer';

const asked = { sha256: 'aa' };

it.each([
  { when: 'it answers the question', wanted: asked, expected: { found: 1, stale: false } },
  { when: 'a later question is out', wanted: { sha256: 'aa' }, expected: { found: 1, stale: true } },
  { when: 'the release changed', wanted: { sha256: 'bb' }, expected: undefined },
  { when: 'nothing is asked', wanted: undefined, expected: undefined },
])('results when $when', ({ wanted, expected }) => {
  expect(shownResults({ request: asked, found: 1 }, wanted)).toEqual(expected);
});

const item = { id: 'p' };
const page = { sha256: 'aa', open: item };

it.each([
  { when: 'it is what is open', open: item, sha256: 'aa', shown: true },
  { when: 'another thing is open', open: { id: 'p' }, sha256: 'aa', shown: false },
  { when: 'the release changed', open: item, sha256: 'bb', shown: false },
  { when: 'nothing is open', open: undefined, sha256: 'aa', shown: false },
])('a page when $when: $shown', ({ open, sha256, shown }) => {
  expect(shownPage(page, open, sha256)).toBe(shown ? page : undefined);
});
