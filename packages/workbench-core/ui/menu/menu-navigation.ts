// Keyboard navigation over a flat menu item list: pure index arithmetic. -1 means no item can be chosen.
import { isNavigable, type MenuItem } from './menu-item.ts';

type Items = readonly MenuItem[];

function step(items: Items, from: number, direction: 1 | -1): number {
  const n = items.length;
  for (let i = 1; i <= n; i++) {
    const at = (((from + direction * i) % n) + n) % n;
    if (isNavigable(items[at]!)) return at;
  }
  return -1;
}

/** The next item the keyboard can choose after `current` (-1: none chosen yet), wrapping at the end. */
export function nextIndex(items: Items, current: number): number {
  return items.length ? step(items, current, 1) : -1;
}

/** The previous item the keyboard can choose before `current` (-1: none chosen yet), wrapping at the start. */
export function previousIndex(items: Items, current: number): number {
  return items.length ? step(items, current < 0 ? 0 : current, -1) : -1;
}

export function firstIndex(items: Items): number {
  return items.findIndex(isNavigable);
}

export function lastIndex(items: Items): number {
  for (let i = items.length - 1; i >= 0; i--) if (isNavigable(items[i]!)) return i;
  return -1;
}

function labelOf(item: MenuItem): string {
  return 'label' in item ? item.label : '';
}

/** The next item after `current` whose label starts with the typed letter, wrapping; -1 when none does. */
export function typeaheadIndex(items: Items, current: number, typed: string): number {
  const letter = typed.toLowerCase();
  if (letter.length !== 1) return -1;
  const n = items.length;
  for (let i = 1; i <= n; i++) {
    const at = (((current + i) % n) + n) % n;
    if (isNavigable(items[at]!) && labelOf(items[at]!).toLowerCase().startsWith(letter)) return at;
  }
  return -1;
}
