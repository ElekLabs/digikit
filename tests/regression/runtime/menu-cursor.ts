import { readTopMenuItems, readTopMenuSelected, viewClassOf, viewStackFacts, type Device } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { viewChanged } from '@digi/test-support/rig/runtime-views';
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
}

/** The cursor of the top view's stock menu in guest memory. */
export const guestCursor = (rt: CursorRt): MenuCursor => {
  const device = rt.session.options.device as Device;
  const facts = viewStackFacts(device);
  if (!facts) throw new Error(`${device} has no [ui] facts in its device file`);
  const read = emulatorRead(rt.session);
  return { selected: () => readTopMenuSelected(read, facts), rows: () => readTopMenuItems(read, facts) };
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

/** Close views with NO until the top view is the main screen: each NO ends on the VIEW_CHANGED that replaces the view that was on top. */
export async function closeToMain(rt: Pick<TestRuntime, 'session' | 'ui' | 'views'>): Promise<void> {
  const main = viewClassOf(rt.session.options.device as Device, 'main');
  const watch = await rt.views.watch();
  for (let top = await watch.current(); top.classId !== main; top = await watch.current()) {
    const open = top;
    await rt.ui.tap('NO', { until: viewChanged(watch, (c) => c.oldView === open.object && c.view !== open.object) });
  }
}
