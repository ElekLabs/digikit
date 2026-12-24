import { fmtVersion } from '@digi/dk-session';
import type { StackView } from '@digi/test-support';
import { stackChanged, stackKey } from '../ui.ts';
import { moveCursor, moveCursorTo } from '../menu-cursor.ts';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { record } from '../artifacts.ts';
import { packageSymbol, type RuntimePlan } from '../runtime-plan.ts';
import { aboutIsComplete, readAboutRows } from '../runtime-menu.ts';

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
 * SETTINGS > DIGIKIT with the cursor on the row `row` (its text), from any state. Every walk of the DIGIKIT menu goes through here or `moveCursorTo`: the menu keeps its
 * cursor between visits, so a count of DOWN presses names no row.
 */
export async function openDigikitRow(
  rt: Rt,
  row: string,
  o: Parameters<typeof openDigikitMenu>[1] = {},
): Promise<void> {
  await openDigikitMenu(rt, o);
  await moveCursorTo(rt, row);
}

/** The ABOUT rows once the page is complete (`fill_about` ends on RAM KEPT); [] while the buffer is empty or half filled. */
async function aboutNow(rt: Rt, plan: RuntimePlan): Promise<string[]> {
  const count = await rt.session.client.memPeek(await packageSymbol(rt.session, plan, 'MENU_ABOUT_N'));
  if (count === null || count < 1 || count > 24) return [];
  return readAboutRows(rt.session, plan);
}

/** YES with the open DIGIKIT menu's cursor on ABOUT (`openDigikitRow`), ending on the complete ABOUT rows. */
async function pressAbout(rt: Rt, plan: RuntimePlan, o: MenuOpts): Promise<string[]> {
  let rows: string[] = [];
  await rt.ui.tap('YES', {
    until: {
      state: async () => (rows = await aboutNow(rt, plan)),
      done: aboutIsComplete,
      withinMs: 10_000,
      what: 'ABOUT page is complete',
    },
    holdMs: o.holdMs,
  });
  return rows;
}

/** The ABOUT page of the DIGIKIT menu, opened through the panel (a session that runs freely or one that steps). */
export async function openAbout(rt: Rt, plan: RuntimePlan, o: MenuOpts = {}): Promise<string[]> {
  await openDigikitRow(rt, 'ABOUT', o);
  return pressAbout(rt, plan, o);
}

/** ABOUT must describe the live runtime: the first open starts from an empty buffer and ends on the runtime row, BOOT and RAM KEPT. */
export async function openRuntimeAbout(
  rt: Rt,
  plan: RuntimePlan,
  artifacts: string,
  o: MenuOpts = {},
): Promise<string[]> {
  let initialCount: number | null | undefined;
  let rows: string[] = [];
  let runtimeRow: string | undefined;
  let failed = true;
  try {
    initialCount = await rt.session.client.memPeek(await packageSymbol(rt.session, plan, 'MENU_ABOUT_N'));
    expect(initialCount, 'ABOUT buffer is empty before its first open').toBe(0);
    runtimeRow = `RUNTIME ${fmtVersion((await rt.dk.info()).runtime)}`;
    rows = await pressAbout(rt, plan, o);
    expect(rows, 'ABOUT describes the live runtime').toContain(runtimeRow);
    failed = false;
    return rows;
  } finally {
    record(artifacts, 'about-before-open', {
      initialCount: initialCount ?? null,
      runtimeRow: runtimeRow ?? null,
      rows,
      expired: failed,
    });
  }
}

/**
 * ABOUT in safe mode: opening DIGIKIT shows a dialog that names the reason (NO closes it), and the first row is the SAFE notice.
 */
export async function openSafeAbout(rt: Rt, plan: RuntimePlan, o: MenuOpts = {}): Promise<string[]> {
  // The SETTINGS list is on top of the stack at the ninth-row checkpoint, just before YES opens DIGIKIT. In safe mode the dialog sits above the menu: the list is then two or more
  // views down (or gone with the menu replacing it and the stack one deeper). NO is only taken then, because on the menu itself it would leave it.
  let list: StackView | undefined;
  await openDigikitMenu(rt, {
    ...o,
    checkpoint: async (name) => {
      if (name === 'settings-ninth-row') list = (await rt.ui.stack())[0];
    },
  });
  const now = await rt.ui.stack();
  const at = list ? now.findIndex((v) => stackKey([v]) === stackKey([list!])) : -1;
  const dialogUp = at >= 2 || (at < 0 && now.length > 1);
  if (dialogUp) await viewKey(rt, 'NO', 'safe-mode dialog closes', o);
  await moveCursorTo(rt, 'ABOUT');
  return pressAbout(rt, plan, o);
}
