import { trackSetup } from '@digi/dk-session';
import { expect } from 'vitest';
import { machineChooserFacts, pollUntil, word } from '@digi/test-support';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { dynamicRange } from './synth.ts';

/** What the panel helpers need of a runtime: the session, the wait API's `ui` and its clock. */
export type Rt = Pick<TestRuntime, 'session' | 'ui' | 'clock'>;
/** The reason of a fixed wait after a panel input: the firmware redraws, and no page-change event exists. */
export const REDRAW = 'firmware redraw after a panel input (no page-change event)';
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
      const stable = hash === last?.hash && at - last.at >= STILL_MS;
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

/**
 * Choose the original device list hint or a numeric override without asserting selected-track identity.
 * The BASIC chain uses selectSine for DT2 type readback; gain/deselect retains its audible-input contract.
 *
 * The SRC key with FUNC opens the machine chooser (the `machine_list` view); each cursor key ends when the chooser's cursor row (`[ui.machine_chooser]`) has moved the way the key goes, the first YES on its delivery (the keys are one queue), the second YES when the chooser is no longer the top view. `ups` above 0 first moves the cursor to the top of the list, so the
 * `hint` presses of DOWN start there; with none they start where the chooser opened.
 */
export async function pickSine(rt: Rt, selection?: number, ups = 0): Promise<void> {
  const device = rt.session.options.device;
  const hint = selection ?? (device === 'dt2' ? 7 : 5);
  if (!Number.isInteger(hint) || hint < 0) throw new Error('FX input hint must be a nonnegative list position');
  const chooser = machineChooserFacts(device);
  if (!chooser) throw new Error(`${device} has no [ui.machine_chooser] facts in its device file`);
  await rt.ui.tap('SRC', { until: { view: 'machine_list' }, held: 'FUNC' });
  const view = (await rt.ui.stack())[0]!.view;
  const cursor = () => word(rt.session, view + chooser.cursorOff);
  const closed = async () => (await rt.ui.stack())[0]?.view !== view;
  const press = async (key: 'UP' | 'DOWN') => {
    const was = await cursor();
    await rt.ui.tap(key, {
      until: {
        state: cursor,
        done: (now: number) => (key === 'DOWN' ? now > was : now < was),
        what: `the chooser cursor moved ${key}`,
        withinMs: 5000,
      },
    });
  };
  if (ups > 0) while ((await cursor()) > 0) await press('UP');
  for (let i = 0; i < hint; i++) await press('DOWN');
  // the first YES takes the row (the confirm bar) and the second closes the list; the keys are one queue, so the first is handled before the second: its end is the delivery, the second's is the list leaving the stack
  await rt.ui.tap('YES', { until: { drained: true } });
  await rt.ui.tap('YES', { until: { state: closed, done: Boolean, what: 'the chooser closes', withinMs: 5000 } });
}

/**
 * Put the machine of module `module` (its first machine type, from the module list) on track `track` (1 based) through the firmware's own kit commit, awaited on SETUP_DONE. State is set
 * directly here; a test that drives the machine chooser itself (the UI is its subject) uses `pickSine` of panel-waits.ts. Needs the debug module on the card and a daemon that answers
 * protocol calls (not a paused card rig).
 */
export async function setTrackMachine(
  rt: Pick<TestRuntime, 'dk' | 'clock' | 'listen' | 'session'>,
  track: number,
  module = 'test/sine',
): Promise<number> {
  const { dk, clock, session } = rt;
  const found = (await dk.modules()).find((m) => m.name === module);
  expect(found, `${module} is loaded`).toBeDefined();
  const type = found!.types[0];
  expect(type, `${module} has a machine type`).toBeDefined();
  const events = await rt.listen();
  const setup = trackSetup(dk, events, {
    ready: { clock, withinMs: 30_000 },
    runTime: { first: dynamicRange(session.options.device)[0], modules: () => dk.modules() },
  });
  await setup.setMachine(track - 1, type!);
  return type!;
}
