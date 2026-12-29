// Where the rows of the list lie, and which of them are on screen: every section has a heading and then
// its rows, all of one height. A row is named by its index over all sections.
import type { FirmwareSection, FirmwareSectionId } from '@digi/workbench-core/host/firmware-index.ts';

export const ROW_HEIGHT = 38;
export const HEADING_HEIGHT = 36;
/** Rows drawn beyond each edge of the view, so that a scroll finds them there. */
const OVERSCAN = 8;

export interface Block {
  id: FirmwareSectionId;
  /** The index of its first row. */
  first: number;
  count: number;
  top: number;
  height: number;
}

export interface Layout {
  blocks: Block[];
  rows: number;
  height: number;
}

/** A section without rows has no heading either. */
export function layoutOf(sections: readonly FirmwareSection[]): Layout {
  const blocks: Block[] = [];
  let rows = 0;
  let top = 0;
  for (const { id, count } of sections) {
    if (!count) continue;
    const height = HEADING_HEIGHT + count * ROW_HEIGHT;
    blocks.push({ id, first: rows, count, top, height });
    rows += count;
    top += height;
  }
  return { blocks, rows, height: top };
}

/** The indexes of the block's rows that a view of `viewport` pixels at `scrollTop` draws. */
export function drawnRows(block: Block, scrollTop: number, viewport: number): [from: number, to: number] {
  const at = (y: number) => Math.min(block.count, Math.max(0, y - block.top - HEADING_HEIGHT) / ROW_HEIGHT);
  const from = Math.max(0, Math.floor(at(scrollTop)) - OVERSCAN);
  const to = Math.min(block.count, Math.ceil(at(scrollTop + viewport)) + OVERSCAN);
  const visible = scrollTop + viewport > block.top && scrollTop < block.top + block.height;
  return visible ? [block.first + from, block.first + to] : [block.first, block.first];
}

/** The rows of the block to put in the document: those on screen, and the one in the tab order, which keeps the focus. */
export function rowsToDraw(block: Block, scrollTop: number, viewport: number, tabRow: number): number[] {
  const [from, to] = drawnRows(block, scrollTop, viewport);
  const rows = Array.from({ length: to - from }, (_, i) => from + i);
  if (tabRow >= block.first && tabRow < block.first + block.count) {
    if (tabRow < from) rows.unshift(tabRow);
    else if (tabRow >= to) rows.push(tabRow);
  }
  return rows;
}

/** The first and one past the last index that is on screen, with the rows beyond the edges. */
export function drawnRange(layout: Layout, scrollTop: number, viewport: number): [from: number, to: number] {
  const ranges = layout.blocks.map((block) => drawnRows(block, scrollTop, viewport)).filter(([a, b]) => b > a);
  return ranges.length ? [ranges[0]![0], ranges.at(-1)![1]] : [0, 0];
}

/** The scroll position that shows the whole row, below the heading that stays at the top. */
export function scrollToShow(layout: Layout, index: number, scrollTop: number, viewport: number): number {
  const block = layout.blocks.find((item) => index < item.first + item.count);
  if (!block) return scrollTop;
  const top = block.top + HEADING_HEIGHT + (index - block.first) * ROW_HEIGHT;
  if (top - HEADING_HEIGHT < scrollTop) return top - HEADING_HEIGHT;
  return Math.max(scrollTop, top + ROW_HEIGHT - viewport);
}

/** The rows that Page Up and Page Down move by. */
export const rowsPerView = (viewport: number) => Math.max(1, Math.floor((viewport - HEADING_HEIGHT) / ROW_HEIGHT) - 1);

/** Where a key moves the row with the focus; `leave` is back to the search field. */
export function moveCursor(key: string, cursor: number, rows: number, perView: number): number | 'leave' | undefined {
  if (key === 'Escape' || (key === 'ArrowUp' && cursor === 0)) return 'leave';
  const to = {
    ArrowDown: cursor + 1,
    ArrowUp: cursor - 1,
    PageDown: cursor + perView,
    PageUp: cursor - perView,
    Home: 0,
    End: rows - 1,
  }[key];
  return to === undefined ? undefined : Math.max(0, Math.min(to, rows - 1));
}
