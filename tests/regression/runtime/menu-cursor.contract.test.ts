// The host contract of the menu cursor moves (`menu-cursor.ts`): the presses and the end of each over a fake menu. The real firmware's `selected` word is left to the device check of this group.
import { expect, test } from 'vitest';
import { moveCursor, moveCursorTo, type MenuCursor } from './menu-cursor.ts';

type Tap = (key: string, o: { until: { state: () => Promise<number>; done: (n: number) => boolean } }) => Promise<void>;

/** A menu of `rows` rows whose cursor moves on a key, and a Ui whose tap ends only when its `until` holds: a key that does not move the cursor never ends. */
function menu(rows: number, start: number, labels: string[] = []) {
  let at = start;
  const keys: string[] = [];
  const cursor: MenuCursor = { selected: async () => at, rows: async () => rows, labels: async () => labels };
  const tap: Tap = async (key, o) => {
    keys.push(key);
    at = Math.max(0, Math.min(rows - 1, at + (key === 'DOWN' ? 1 : -1)));
    if (!o.until.done(await o.until.state())) throw new Error(`${key} did not end on the row it moves to`);
  };
  return { cursor, keys, rt: { session: {}, ui: { tap } } as never };
}

test('the cursor moves to a row from where it stands, one press per row, each ending on the row it moves to', async () => {
  const m = menu(10, 6);
  await moveCursor(m.rt, 2, m.cursor);
  expect(m.keys).toEqual(['UP', 'UP', 'UP', 'UP']);
  await moveCursor(m.rt, 5, m.cursor);
  expect(m.keys.slice(4)).toEqual(['DOWN', 'DOWN', 'DOWN']);
  await moveCursor(m.rt, 5, m.cursor);
  expect(m.keys).toHaveLength(7);
});

test('a row the menu does not have throws before a key is sent', async () => {
  const m = menu(3, 0);
  await expect(moveCursor(m.rt, 3, m.cursor)).rejects.toThrow(/the menu has 3 rows: no row 3/);
  await expect(moveCursor(m.rt, -1, m.cursor)).rejects.toThrow(/no row -1/);
  expect(m.keys).toEqual([]);
});

test('a row is found by its text from wherever the cursor stands; an unknown text throws before a key is sent', async () => {
  const m = menu(3, 2, ['ABOUT', 'MODULES', 'SHORTCUTS']);
  await moveCursorTo(m.rt, 'MODULES', m.cursor);
  expect(m.keys).toEqual(['UP']);
  await expect(moveCursorTo(m.rt, 'HEALTH', m.cursor)).rejects.toThrow(/no row HEALTH: ABOUT, MODULES, SHORTCUTS/);
  expect(m.keys).toEqual(['UP']);
});
