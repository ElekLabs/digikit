import { withHeapMonitor } from '@digi/dk-session';
import { emulatorSetHas, pollUntil, readTopMenu, readTopMenuItems, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect } from 'vitest';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'patch_sets.emulator', contains: 'core/ui' },
  modules: ['digikit/debug', 'test/ui-demo'],
  sources: ['sdk/decl/imports/ui.toml'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its heap reading (free heap before and after the windows); its own behaviour is not asserted here',
    },
  ],
});

/**
 * What only the firmware shows of the stock Popup and Progress windows of core/ui (`dk_ui_popup_*`, `dk_ui_progress_*`; finding 188), on the rows POPUP and PROGRESS of the fixture
 * `test/ui-demo`. The screen is read from firmware state, never from pixels alone: the view stack (the `[ui]` facts of the device files) says whether a window is pushed, and the
 * Progress window's own fields (`cf.window.struct.ProgressWindow`: value at +0x6c, max at +0x70) say what the firmware was told. Each wait is on the stack or on the module's event
 * counter, in emulated time, never a fixed delay. The firmware's destructor and the allocator are shown here only through the free heap (the debug module's heap monitor, one sample per
 * switch-on, as `reload-menus.device.test.ts` reads it): after a window closed and the firmware's sweep took it off the stack, the free heap is exactly where it was before it opened, which a
 * window that was not destroyed or whose block was not freed would not satisfy. The host test `runtime/platform/ui/host/tests/window_life.rs` proves only our side (pool, handles, call order,
 * our use count released once). The unload with a progress open is shown on the stack and, for the heap, only as "not lower than before": the unload also gives the module's own memory back, so
 * a leaked window cannot be told apart without a second install cycle, which this test does not build. NO closes the popup on each device that runs this test (where the stock key handler
 * is only a loose-hash match, finding 188 section 2.5, this run is what settles it).
 */
const REPORT = 0x0f;
/** The rows of the demo menu (`ui_demo.c` `fill_main`). */
const ROW_POPUP = 11;
const ROW_PROGRESS = 12;
/** `PROGRESS_MAX` of the fixture. */
const PROGRESS_MAX = 10;
/** Offsets of `cf.window.struct.ProgressWindow`. */
const PROGRESS_VALUE = 0x6c;
const PROGRESS_MAX_AT = 0x70;

runtimeTests(
  'SDK stock popup and progress windows',
  async (rt) => {
    const { session, dk } = rt;
    const device = session.options.device;
    const artifacts = liveArtifacts(session, 'sdk-ui-windows');
    await installWithDebug(rt, 'test/ui-demo');
    const events = async () => {
      const reply = await dk.request(REPORT);
      expect(reply.status, 'the module registered its command in init').toBe(0);
      return Buffer.from(reply.body).readInt32BE(16);
    };
    const frame = (tag: string) => shot(session, artifacts, tag);
    const facts = viewStackFacts(device);
    if (!facts) throw new Error(`${device} has no [ui] facts`);
    const readMem = emulatorRead(session);
    const stack = () => readViewStack(readMem, facts, 32);
    const depth = async () => (await stack()).length;
    // an input waits for its result: a view opened or closed (the depth), the menu cursor on its row, or the row's event
    const untilDepth = (n: number, what: string) => ({ state: depth, done: (d: number) => d === n, what });
    const selected = async () => (await readTopMenu(readMem, facts)).selected;
    const step = (key: 'UP' | 'DOWN', to: number) =>
      rt.ui.tap(key, { until: { state: selected, done: (n: number) => n === to, what: `the menu cursor on row ${to}` } });
    const depthIs = (n: number, message: string) => pollEmulated(session, depth, (d) => d === n, { emulatedMs: 20_000, message, retry: true });
    const freeHeap = async (): Promise<number> => {
      let listened = await rt.listen();
      const source = {
        listen: async () => {
          listened = await rt.listen();
        },
        until: (...args: Parameters<typeof listened.until>) => listened.until(...args),
      };
      return withHeapMonitor(dk, source, async (sample) => sample.free);
    };
    const heapBackAt = (start: number, message: string) => pollUntil(rt.clock, freeHeap, (free) => free === start, { withinMs: 30_000, message });
    const word = async (view: number, at: number) => Buffer.from(await readMem(view + at, 4)).readUInt32BE(0);

    // SETTINGS, then the module's row (the last), then the demo menu
    const main = await pollEmulated(session, depth, (n) => n > 0, { emulatedMs: 30_000, message: 'the main screen is not on the view stack', retry: true });
    await rt.ui.tap('SETTINGS', { until: { state: depth, done: (n: number) => n > main, withinMs: 10_000, what: 'SETTINGS on the view stack' } });
    const rows = await readTopMenuItems(readMem, facts);
    for (let at = await selected(); at > 0; at--) await step('UP', at - 1);
    for (let at = 0; at < rows - 1; at++) await step('DOWN', at + 1);
    const settingsDepth = await depth();
    await rt.ui.tap('YES', { until: { state: depth, done: (d: number) => d > settingsDepth, what: 'the demo menu on the view stack' } });
    const go = async (target: number) => {
      for (let at = await selected(); at !== target; at += at < target ? 1 : -1) await step(at < target ? 'DOWN' : 'UP', at + (at < target ? 1 : -1));
    };
    const menuDepth = await depth();

    // the Popup: one new view on the stack, gone by itself when the firmware's countdown ends
    await go(ROW_POPUP);
    const beforePopup = await events();
    await rt.ui.tap('YES', { until: { state: events, done: (n: number) => n === beforePopup + 1, what: 'the row ran' } });
    await depthIs(menuDepth + 1, 'the popup is not on the view stack');
    const popup = await frame('popup');
    const popupVptr = (await stack())[0]!.vptr;
    await depthIs(menuDepth, 'the popup did not close by itself');
    expect(await frame('popup-timed-out')).not.toBe(popup);
    // the heap after one full cycle holds still: the warm-up took the lazy one-time allocations; this is the level every later close must return to
    let last = -1;
    const start = (
      await pollUntil(
        rt.clock,
        async () => {
          const free = await freeHeap();
          const same = free === last;
          last = free;
          return { free, same };
        },
        (v) => v.same,
        { withinMs: 30_000, message: 'the heap after the first popup holds still' },
      )
    ).free;

    // and on NO: the same window, closed by its own key handler before the countdown ends
    await rt.ui.tap('YES', { until: untilDepth(menuDepth + 1, 'the second popup on the view stack') });
    expect((await stack())[0]!.vptr, 'the same window class again').toBe(popupVptr);
    await rt.ui.tap('NO', { until: untilDepth(menuDepth, 'the popup closed on NO') });
    await heapBackAt(start, 'after the popup closed on NO and was swept the free heap is back at its start');

    // the Progress: a new top view whose own fields follow what the module sets, closed by the module when the bar is full
    await go(ROW_PROGRESS);
    const beforeProgress = await events();
    await rt.ui.tap('YES', { until: untilDepth(menuDepth + 1, 'the progress on the view stack') });
    const progress = (await stack())[0]!;
    expect(progress.vptr, 'a different window class from the popup').not.toBe(popupVptr);
    expect(await word(progress.view, PROGRESS_MAX_AT), 'the module set the bar to its range').toBe(PROGRESS_MAX);
    const first = await frame('progress');
    const seen = await pollEmulated(session, () => word(progress.view, PROGRESS_VALUE), (v) => v >= 3, { emulatedMs: 30_000, message: 'the progress value did not rise' });
    expect(seen).toBeLessThanOrEqual(PROGRESS_MAX);
    expect(await frame('progress-advanced'), 'the bar moved').not.toBe(first);
    // a window that takes every key: NO does not close it (the module does)
    // NO has no result of its own on a window that takes every key: the result to wait on is that the same progress view is still on top after the key (a bar step proves nothing, the bar advances by itself)
    const onTop = async () => (await stack())[0]?.view;
    await rt.ui.tap('NO', { until: { state: onTop, done: (v: number | undefined) => v === progress.view, what: 'the progress still on top after NO' } });
    expect(await depth(), 'the progress took the key').toBe(menuDepth + 1);
    await depthIs(menuDepth, 'the module did not close the progress when the bar was full');
    expect((await events()) - beforeProgress, 'one event for the open and one per step').toBe(PROGRESS_MAX + 1);
    await heapBackAt(start, 'after the progress closed and was swept the free heap is back at its start');

    // an unload with a progress open closes it: the window is modal and the module that would close it is gone
    await go(ROW_PROGRESS);
    await rt.ui.tap('YES', { until: untilDepth(menuDepth + 1, 'the second progress on the view stack') });
    const second = (await stack())[0]!;
    expect(await dk.unloadAndWait(moduleStorePath(device, 'test/ui-demo')), 'the unload of a module with a progress open').toEqual({ result: 0, unloaded: true });
    // the unload takes the module's own menu off the stack as well, below the progress: the progress is gone when no stack entry is its view, and the depth ends one under the menu's
    const progressGone = async () => (await stack()).every((v) => v.view !== second.view);
    await pollEmulated(session, progressGone, (gone) => gone, { emulatedMs: 20_000, message: 'the unload did not close the progress', retry: true });
    await depthIs(menuDepth - 1, 'the unload took the progress and the module menu off the view stack');
    // not lower than before the window opened: the unload gives the module's memory back as well, so this cannot show a leak of the window alone (see the header)
    await pollUntil(rt.clock, freeHeap, (free) => free >= start, { withinMs: 30_000, message: 'after the unload the free heap is not below its start' });
    await session.expectNoFault('popup and progress windows and the unload of the module that owned one');
  },
  { dsp: 'zero', devices: devicesOf((device) => emulatorSetHas(device, 'core/ui')) },
);
