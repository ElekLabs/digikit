import { describe, expect, test } from 'vitest';
import {
  HEADING_HEIGHT as HEAD,
  ROW_HEIGHT as ROW,
  drawnRange,
  layoutOf,
  moveCursor,
  rowsPerView,
  rowsToDraw,
  scrollToShow,
} from '../../src/firmware/explore/list-window';

const layout = layoutOf([
  { id: 'parameters', count: 3 },
  { id: 'dsp', count: 0 },
  { id: 'main', count: 10_000 },
]);
const main = layout.blocks[1]!;

describe('list window', () => {
  test('a section without rows takes no room', () => {
    expect(layout.blocks.map((block) => [block.id, block.first, block.top])).toEqual([
      ['parameters', 0, 0],
      ['main', 3, HEAD + 3 * ROW],
    ]);
    expect(layout.rows).toBe(10_003);
    expect(layout.height).toBe(2 * HEAD + 10_003 * ROW);
  });

  test('only the rows around the view are drawn', () => {
    const [from, to] = drawnRange(layout, main.top + HEAD + 500 * ROW, 10 * ROW);
    expect(from).toBeGreaterThan(480);
    expect(from).toBeLessThanOrEqual(503);
    expect(to).toBeGreaterThanOrEqual(513);
    expect(to).toBeLessThan(540);
    expect(drawnRange(layout, 0, 10 * ROW)[0]).toBe(0);
    expect(drawnRange(layout, layout.height - 10 * ROW, 10 * ROW)[1]).toBe(10_003);
    expect(drawnRange(layoutOf([]), 0, 600)).toEqual([0, 0]);
  });

  test('the row in the tab order stays in the document off screen', () => {
    const at = main.top + HEAD + 500 * ROW;
    const near = rowsToDraw(main, at, 10 * ROW, main.first + 505);
    expect(rowsToDraw(main, at, 10 * ROW, 0)).toEqual(near);
    expect(rowsToDraw(main, at, 10 * ROW, main.first)).toEqual([main.first, ...near]);
    expect(rowsToDraw(main, at, 10 * ROW, main.first + 9000)).toEqual([...near, main.first + 9000]);
  });

  test('a row scrolls into view below the heading', () => {
    const view = HEAD + 5 * ROW;
    expect(scrollToShow(layout, 0, 0, view)).toBe(0);
    // the fifth row of the list is below the view
    const down = scrollToShow(layout, 10, 0, view);
    expect(down).toBe(main.top + HEAD + 8 * ROW - view);
    expect(scrollToShow(layout, 9, down, view)).toBe(down);
    expect(scrollToShow(layout, 4, down, view)).toBe(main.top + ROW);
  });

  test('keys move within the list, and leave it upwards', () => {
    const page = rowsPerView(HEAD + 10 * ROW);
    expect(page).toBe(9);
    expect(moveCursor('ArrowDown', 0, 100, page)).toBe(1);
    expect(moveCursor('ArrowUp', 0, 100, page)).toBe('leave');
    expect(moveCursor('Escape', 50, 100, page)).toBe('leave');
    expect(moveCursor('PageDown', 95, 100, page)).toBe(99);
    expect(moveCursor('PageUp', 4, 100, page)).toBe(0);
    expect(moveCursor('End', 4, 100, page)).toBe(99);
    expect(moveCursor('Home', 4, 100, page)).toBe(0);
    expect(moveCursor('a', 4, 100, page)).toBeUndefined();
  });
});
