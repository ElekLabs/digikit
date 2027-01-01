import { expect, test } from 'vitest';

import { strayWrites } from '../runtime/card-writes.ts';

const CARD = { invalid_store: [900], invalid_low: [10, 20], outsideStore: [10, 20] };
const LIBRARY = [[10, 11]] as const;

test('a case without uploads or library saves: every write outside the two policy lists is stray', () => {
  expect(strayWrites(CARD, { uploads: false, library: [] })).toEqual({ inStore: [900], outside: [10, 20] });
});

test('a library save widens the areas outside the store and nothing else', () => {
  expect(strayWrites(CARD, { uploads: false, library: LIBRARY })).toEqual({ inStore: [900], outside: [20] });
});

test('uploads with library saves: the store and the library, both', () => {
  expect(strayWrites(CARD, { uploads: true, library: LIBRARY })).toEqual({ inStore: [], outside: [20] });
  expect(strayWrites(CARD, { uploads: true, library: [] })).toEqual({ inStore: [], outside: [10, 20] });
});
