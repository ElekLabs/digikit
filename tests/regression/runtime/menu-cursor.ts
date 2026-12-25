import {
  readTopMenuItems,
  readTopMenuLabels,
  readTopMenuPanelSelected,
  readTopMenuScroll,
  readTopMenuSelected,
  viewClassOf,
  viewStackFacts,
} from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * Stock menu navigation that ends on the firmware's own state: the row under the cursor (`selected` of the top view's Menu object) and the top view (the view observer's
 * snapshot). A key whose effect the firmware has not yet applied is not a state to read, so each press waits for the exact row it moves to.
 */
type CursorRt = Pick<TestRuntime, 'session' | 'ui'>;

/** What the cursor moves read: the row under the cursor and the number of rows of the top menu (guest memory; a fake in a host test). */
export interface MenuCursor {
  selected(): Promise<number>;
  rows(): Promise<number>;
  /** The row texts, in row order (menus of core/ui; `readTopMenuLabels`). */
  labels(): Promise<string[]>;
}

/** The cursor of the top view's stock menu in guest memory. */
export const guestCursor = (rt: CursorRt): MenuCursor => {
  const device = rt.session.options.device;
  const facts = viewStackFacts(device);
  if (!facts) throw new Error(`${device} has no [ui] facts in its device file`);
  const read = emulatorRead(rt.session);
  return {
    selected: () => readTopMenuSelected(read, facts),
    rows: () => readTopMenuItems(read, facts),
    labels: () => readTopMenuLabels(read, facts),
  };
};

/** The first row shown of the top view's menu in guest memory: a text page's own state (it moves the scroll word, never the selection). */
export const guestScroll = (rt: CursorRt): (() => Promise<number>) => {
  const device = rt.session.options.device;
  const facts = viewStackFacts(device);
  if (!facts) throw new Error(`${device} has no [ui] facts in its device file`);
  const read = emulatorRead(rt.session);
  return () => readTopMenuScroll(read, facts);
};

/** The cursor of the side panel of the top view's popout menu in guest memory. */
export const guestPanelCursor = (rt: CursorRt): Pick<MenuCursor, 'selected'> => {
  const device = rt.session.options.device;
  const facts = viewStackFacts(device);
  if (!facts) throw new Error(`${device} has no [ui] facts in its device file`);
  const read = emulatorRead(rt.session);
  return { selected: () => readTopMenuPanelSelected(read, facts) };
};

/**
 * Move the cursor of the top menu to row `row`, one UP or DOWN at a time, each press ending when `selected` is the row it moves to. The lists do not wrap and the cursor keeps its row
 * between visits, so the move is from wherever it stands; a row the menu does not have throws before a key is sent.
 */
export async function moveCursor(rt: CursorRt, row: number, cursor: MenuCursor = guestCursor(rt)): Promise<void> {
  const rows = await cursor.rows();
  if (!Number.isInteger(row) || row < 0 || row >= rows) throw new Error(`the menu has ${rows} rows: no row ${row}`);
  for (let at = await cursor.selected(); at !== row; at = await cursor.selected()) {
    const next = row > at ? at + 1 : at - 1;
    await rt.ui.tap(row > at ? 'DOWN' : 'UP', {
      until: {
        state: cursor.selected,
        done: (n: number) => n === next,
        what: `the menu cursor is on row ${next}`,
        withinMs: 5000,
      },
    });
  }
}

/**
 * Move the cursor to the row whose text is `label`, so a row added to the menu does not change where a test ends up, wherever the cursor was left (a menu keeps it between visits).
 * A label the menu does not have throws before a key is sent.
 */
export async function moveCursorTo(rt: CursorRt, label: string, cursor: MenuCursor = guestCursor(rt)): Promise<void> {
  const labels = await cursor.labels();
  const row = labels.indexOf(label);
  if (row < 0) throw new Error(`the menu has no row ${label}: ${labels.join(', ')}`);
  await moveCursor(rt, row, cursor);
}

/**
 * Close views with NO until the firmware is idle: the help bubble is the top view of the stack at rest (it is pushed last when the stack is built; the main screen is the bottom view).
 * Each NO ends when the view that was on top is replaced.
 */
export async function closeToMain(rt: Pick<TestRuntime, 'session' | 'ui'>): Promise<void> {
  const idle = viewClassOf(rt.session.options.device, 'help_bubble');
  for (let top = (await rt.ui.stack())[0]; top?.vptr !== idle; top = (await rt.ui.stack())[0]) {
    if (!top) throw new Error('the view stack is empty');
    await rt.ui.tap('NO', { until: { stack: (now) => now[0]?.view !== top.view, what: 'a view closes on NO' } });
  }
}
