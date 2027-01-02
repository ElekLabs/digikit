import { expect, test } from 'vitest';
import { sameRelease } from '../src/data/firmware-hash.ts';

const releases = [{ sha256: 'aa', boot: { mainSha256: 'ab' } }, { sha256: 'cc' }];

test('the stock hash and the main hash name one release, and no hash names none', () => {
  expect(sameRelease(releases, 'AB', 'aa')).toBe(true);
  expect(sameRelease(releases, 'aa', 'cc')).toBe(false);
  expect(sameRelease(releases, undefined, undefined)).toBe(false);
  // a release that the registry does not list is only itself
  expect([sameRelease(releases, 'dd', 'dd'), sameRelease(releases, 'dd', 'ee')]).toEqual([true, false]);
});
