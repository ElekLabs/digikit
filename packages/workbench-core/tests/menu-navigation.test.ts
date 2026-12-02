import { expect, test } from 'vitest';
import type { MenuItem } from '../ui/menu/menu-item.ts';
import { firstIndex, lastIndex, nextIndex, previousIndex, typeaheadIndex } from '../ui/menu/menu-navigation.ts';

const action = (label: string, disabled = false): MenuItem => ({
  kind: 'action',
  id: label,
  label,
  disabled,
  run() {},
});
const items: MenuItem[] = [
  { kind: 'header', label: 'Head' },
  action('New'),
  { kind: 'separator' },
  action('Open', true),
  action('Save'),
  { kind: 'info', label: 'Nothing' },
  { kind: 'submenu', label: 'Save Recent', items: [] },
];

test('next and previous skip what cannot be chosen and wrap', () => {
  expect(nextIndex(items, -1)).toBe(1);
  expect(nextIndex(items, 1)).toBe(4);
  expect(nextIndex(items, 6)).toBe(1);
  expect(previousIndex(items, 4)).toBe(1);
  expect(previousIndex(items, 1)).toBe(6);
  expect(previousIndex(items, -1)).toBe(6);
});

test('first and last, and a list with nothing to choose', () => {
  expect(firstIndex(items)).toBe(1);
  expect(lastIndex(items)).toBe(6);
  const none: MenuItem[] = [{ kind: 'info', label: 'No attachments' }];
  expect(nextIndex(none, -1)).toBe(-1);
  expect(firstIndex(none)).toBe(-1);
  expect(nextIndex([], -1)).toBe(-1);
});

test('typeahead goes to the next label with that letter, wrapping, and skips disabled items', () => {
  expect(typeaheadIndex(items, 1, 's')).toBe(4);
  expect(typeaheadIndex(items, 4, 's')).toBe(6);
  expect(typeaheadIndex(items, 6, 'S')).toBe(4);
  expect(typeaheadIndex(items, 1, 'o')).toBe(-1);
  expect(typeaheadIndex(items, 1, 'ab')).toBe(-1);
});
