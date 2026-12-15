import { pollUntil } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import type { Until } from './ui.ts';

/** What the panel helpers need of a runtime: the session, the wait API's `ui` and its clock. */
export type Rt = Pick<TestRuntime, 'session' | 'ui' | 'clock'>;
/** The reason of a fixed wait after a panel input: the firmware redraws, and no page-change event exists. */
export const REDRAW = 'firmware redraw after a panel input (no page-change event)';
/** The wait after an input that opens, closes or replaces a view: the firmware's view stack changed (guest memory, emulated time). `what` names the view for a timeout. */
export const viewChange = (what: string): Until => ({ view: 'changed', what });
/** The reason of a fixed wait for the firmware to act on its own (a timer, a retry, a save): nothing observable yet. */
export const SETTLE = 'emulated time for the firmware to act (no observable state)';

/** The frame hash once the screen holds still: two reads at least 100 ms of emulated time apart are equal (a redraw may follow the first tap after a boot).
 * The poll interval is wall time on a free-running emulator, so the emulated gap is read from the clock: a loaded host that ran the emulator less than 100 ms between two reads cannot make the screen look still. */
export async function stableFrameHash(rt: Rt): Promise<string> {
  const STILL_MS = 100;
  let last: { hash: string; at: number } | undefined;
  const { hash } = await pollUntil(
    rt.clock,
    async () => {
      const hash = await rt.session.frameHash();
      const at = await rt.clock.now();
      const stable = last !== undefined && hash === last.hash && at - last.at >= STILL_MS;
      // a changed hash restarts the still period; an equal one keeps the first read of it
      if (last === undefined || hash !== last.hash) last = { hash, at };
      return { hash, stable };
    },
    (r) => r.stable,
    { withinMs: 5000, intervalMs: 100, message: 'the frame holds still for 100 ms of emulated time' },
  );
  return hash;
}

/** How long after a page key the title bar still shows its page popup, in emulated ms: measured with a frame read every 50 ms after the FLTR, SRC and AMP keys. The title bar slides to the
 * page title in 350 ms, holds it, slides back to the sound name from 4000 ms and is back at 4350 ms; the same for each page. No view-stack or runtime event marks the end (the popup is no view of the
 * stack), so the wait is this emulated time from the key. */
export const PAGE_POPUP_CLOSED_MS = 4400;

/** Waits until the title bar's page popup that the key pressed at emulated time `keyAt` opened has closed again, so a frame read after it shows the sound name and the same header in every boot. */
export async function waitPagePopupClosed(rt: Rt, keyAt: number): Promise<void> {
  const remaining = keyAt + PAGE_POPUP_CLOSED_MS - (await rt.clock.now());
  if (remaining > 0) await rt.clock.pause(remaining);
}

/** Choose the original device list hint or a numeric override without asserting selected-track identity.
 * The BASIC chain uses selectSine for DT2 type readback; gain/deselect retains its audible-input contract. */
export async function pickSine(rt: Rt, selection?: number, ups = 0): Promise<void> {
  const hint = selection ?? (rt.session.options.device === 'dt2' ? 7 : 5);
  if (!Number.isInteger(hint) || hint < 0) throw new Error('FX input hint must be a nonnegative list position');
  // The host test of fx-live drives this with a fake session that has no view stack reader, so the list opening keeps its fixed redraw wait.
  await rt.ui.tap('SRC', { until: { drained: true }, held: 'FUNC' });
  await rt.ui.wait({ ms: 200, why: REDRAW });
  // `ups` UP presses first: every try starts from the top of the list
  for (let i = 0; i < ups; i++) {
    await rt.ui.tap('UP', { until: { drained: true } });
    await rt.ui.wait({ ms: 80, why: REDRAW });
  }
  for (let i = 0; i < hint; i++) {
    await rt.ui.tap('DOWN', { until: { drained: true } });
    await rt.ui.wait({ ms: 80, why: REDRAW });
  }
  await rt.ui.tap('YES', { until: { drained: true } });
  await rt.ui.wait({ ms: 300, why: REDRAW });
  await rt.ui.tap('YES', { until: { drained: true } });
  await rt.ui.wait({ ms: 300, why: REDRAW });
}
