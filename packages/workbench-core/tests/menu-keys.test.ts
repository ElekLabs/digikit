import { expect, test } from 'vitest';
import { menuKeyAction } from '../ui/menu/menu-keys.ts';
import type { MenuItem } from '../ui/menu/menu-item.ts';

const plain: MenuItem = { kind: 'action', id: 'a', label: 'A', run() {} };
const sub: MenuItem = { kind: 'submenu', label: 'S', items: [] };

test('an unmatched letter in a submenu is consumed; at the top it may bubble', () => {
  expect(menuKeyAction('x', { item: plain, isSubmenu: true })).toEqual({ action: 'typeahead', stop: true });
  expect(menuKeyAction('x', { item: plain, isSubmenu: false })).toEqual({ action: 'typeahead', stop: false });
});

test('ArrowRight opens a submenu row and does nothing on a plain row, consumed in a submenu', () => {
  expect(menuKeyAction('ArrowRight', { item: sub, isSubmenu: false }).action).toBe('openSubmenu');
  expect(menuKeyAction('ArrowRight', { item: plain, isSubmenu: true })).toEqual({ action: 'ignore', stop: true });
  expect(menuKeyAction('ArrowRight', { item: plain, isSubmenu: false })).toEqual({ action: 'ignore', stop: false });
});

test('Tab closes the whole chain at any level and bubbles so focus moves on', () => {
  expect(menuKeyAction('Tab', { item: plain, isSubmenu: true })).toEqual({ action: 'closeAll', stop: false });
  expect(menuKeyAction('Tab', { item: undefined, isSubmenu: false })).toEqual({ action: 'closeAll', stop: false });
});

test('Left and Escape close one submenu level, or the menu at the top', () => {
  expect(menuKeyAction('Escape', { item: plain, isSubmenu: true }).action).toBe('closeSubmenu');
  expect(menuKeyAction('ArrowLeft', { item: plain, isSubmenu: false }).action).toBe('closeAll');
});

test('other keys in a submenu are consumed', () => {
  expect(menuKeyAction('F5', { item: plain, isSubmenu: true })).toEqual({ action: 'ignore', stop: true });
  expect(menuKeyAction('F5', { item: plain, isSubmenu: false })).toEqual({ action: 'ignore', stop: false });
});
