import { stackChanged } from '../ui.ts';
import { moveCursor } from '../menu-cursor.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/** The panel flows of the DIGIKIT menu. Each takes `rt` and uses only `rt.ui` and state reads (docs/plans/test-architecture.md, T2 step 3). */

type Rt = Pick<TestRuntime, 'session' | 'dk' | 'ui' | 'clock'>;

/**
 * `holdMs`: how long a key is held (default 20 ms). The cursor moves end on the row the menu reports (`moveCursor`), so an input path whose keys do not pass the daemon's
 * input queue (remote and probe keys) needs no gap.
 */
export interface MenuOpts {
  holdMs?: number;
}

/** A key that opens or closes a view: ends when the firmware's view stack changes (guest memory; the test loads no debug module). */
const viewKey = async (rt: Rt, k: string, what: string, o: MenuOpts): Promise<void> => {
  await rt.ui.tap(k, { until: { stack: stackChanged, what }, holdMs: o.holdMs });
};

/**
 * SETTINGS > DIGIKIT, from any state. `checkpoint` runs after the cursor reached the ninth row and after the menu opened.
 * NO may find the main screen already (no view change), so it keeps a fixed wait; SETTINGS and YES wait on the view stack; the cursor moves end on the row it moves to.
 */
export async function openDigikitMenu(
  rt: Rt,
  o: MenuOpts & { checkpoint?: (name: string) => Promise<void> } = {},
): Promise<void> {
  const { checkpoint } = o;
  await rt.ui.tap('NO', { until: { ms: 2000, why: 'the menu page change has no state row' }, holdMs: o.holdMs });
  await viewKey(rt, 'SETTINGS', 'SETTINGS list', o);
  await moveCursor(rt, 8);
  if (checkpoint) {
    await rt.ui.wait({ ms: 300, why: 'the cursor redraw before a frame checkpoint' });
    await checkpoint('settings-ninth-row');
  }
  await viewKey(rt, 'YES', 'DIGIKIT page', o);
  await checkpoint?.('digikit-main');
}

/**
 * The rows of the DIGIKIT root that are always there, in order (`runtime/core/menu-list/src/root.rs`; safe mode puts a SAFE row above them, which no walk here meets). Under them
 * stands one row for each loaded module that has a page, by name. The root is a view of our own, not a stock menu: no state that a test can read names its rows or its cursor.
 */
const FIXED_ROWS = ['ABOUT', 'HEALTH', 'MEMORY', 'MODULES', 'SHORTCUTS'];

/** The order of the module rows: by name, the case of letters aside, equal names in load order. */
const byName = (a: string, b: string): number => {
  const [x, y] = [a.toUpperCase(), b.toUpperCase()];
  return x < y ? -1 : x > y ? 1 : 0;
};

/**
 * SETTINGS > DIGIKIT with the cursor on the row labelled `row`, from a state with the DIGIKIT menu closed (a new view has its cursor on the first row). Every walk to a row of the
 * menu goes through here. `moduleRows`: the labels of the module rows the test's loaded modules publish, in load order. Each DOWN ends when the picture changes.
 */
export async function openDigikitRow(
  rt: Rt,
  row: string,
  o: Parameters<typeof openDigikitMenu>[1] & { moduleRows?: readonly string[] } = {},
): Promise<void> {
  const rows = [...FIXED_ROWS, ...(o.moduleRows ?? []).toSorted(byName)];
  const at = rows.indexOf(row);
  if (at < 0) throw new Error(`the DIGIKIT root has no row ${row}: ${rows.join(', ')}`);
  await openDigikitMenu(rt, o);
  for (let i = 0; i < at; i++) {
    const before = await rt.session.frameHash();
    await rt.ui.tap('DOWN', {
      until: {
        state: () => rt.session.frameHash(),
        done: (now: string) => now !== before,
        what: `the cursor moved towards ${row}`,
      },
      holdMs: o.holdMs,
    });
  }
}

/** YES on the first row of the DIGIKIT root, ending on the ABOUT view. Its texts are host-tested (`runtime/core/menu-list` `about`); the device shows that it opens. */
export async function openAbout(rt: Rt, o: MenuOpts = {}): Promise<void> {
  await viewKey(rt, 'YES', 'ABOUT page', o);
}
