import { expect, test } from 'vitest';
import { placePopover } from '../ui/menu/popover-position.ts';

const viewport = { width: 800, height: 600 };
const size = { width: 240, height: 200 };

test('below the anchor, flipped above when there is no room below', () => {
  expect(placePopover({ left: 100, top: 50, width: 80, height: 30 }, size, viewport, 'below')).toEqual({
    left: 100,
    top: 84,
  });
  expect(placePopover({ left: 100, top: 560, width: 80, height: 30 }, size, viewport, 'below')).toEqual({
    left: 100,
    top: 356,
  });
});

test('beside the anchor, flipped left when there is no room, clamped into the viewport', () => {
  expect(placePopover({ left: 100, top: 100, width: 240, height: 26 }, size, viewport, 'right')).toEqual({
    left: 344,
    top: 95,
  });
  expect(placePopover({ left: 500, top: 100, width: 240, height: 26 }, size, viewport, 'right')).toEqual({
    left: 256,
    top: 95,
  });
  expect(placePopover({ left: 700, top: 590, width: 80, height: 30 }, size, viewport, 'below')).toEqual({
    left: 552,
    top: 386,
  });
});
