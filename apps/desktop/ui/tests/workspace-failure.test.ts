import { expect, test } from 'vitest';
import { imageChanged, onRefusedStart, StartRefused, startFailure } from '../src/workspace-failure';

const STALE = 'the patched image differs from the saved session';

test('a changed image: the unsaved workspace starts again unpinned, a saved one offers the action, anything else fails', () => {
  expect(onRefusedStart(STALE, true)).toBe('retry-unpinned');
  expect(onRefusedStart(STALE, false)).toBe('offer-current');
  expect(onRefusedStart('card is full', true)).toBe('fail');
  expect(onRefusedStart(undefined, false)).toBe('fail');
  expect(imageChanged(`loading fw.syx failed: ${STALE}`)).toBe(true);
});

test('a refused start says why in one short sentence', () => {
  expect(startFailure(new StartRefused(STALE))).toEqual({
    message: 'Firmware changed since this workspace was saved.',
    action: 'use-current-firmware',
  });
  expect(startFailure(new StartRefused('the card is full'))).toEqual({
    message: 'Start failed. the card is full.',
    action: 'show-log',
  });
  expect(startFailure(new StartRefused('x'.repeat(200))).message).toBe('Start failed. See the Log.');
});
