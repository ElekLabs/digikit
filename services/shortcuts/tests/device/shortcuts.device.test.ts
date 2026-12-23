import { emulatorSetHas, pollUntil, readViewStack, viewStackFacts } from '@digi/test-support';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import type { DkLogEvent } from '@digi/dk-session';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: { where: 'patch_sets.emulator', contains: 'core/input' },
  modules: ['test/shortcut-demo', 'core/services/shortcuts'],
  sources: ['sdk/decl/services/shortcuts.toml'],
});

/**
 * The `shortcuts` service on the device (docs/plans/track-manager.md, phase 3): its key routine, subscribed to core/input's walker at the entry of the firmware's key walker.
 * Only what the firmware shows is asserted here; the swallow and release rules are unit tests of the crate (`tests/state.rs`).
 * The fixture `test/shortcut-demo` binds [TRK]+[YES]; its `on` logs "on" with the selected track as the value (`dk_selected_track`), its `off` logs "off" (error-level MOD_LOG events).
 * No SHARC. Waits are on log events, on the drained input queue and on the identity of the top view of the firmware's view stack (`readViewStack`); never a count of views.
 *
 * One boot with the fixture, with SETTINGS open (YES on its first row opens a submenu):
 * - [TRK]+[YES] calls `on` and `off`, and SETTINGS stays the top view: YES did not reach it;
 * - [YES] alone passes to SETTINGS (a submenu opens) and calls nothing;
 * - on the main screen [TRK]+[TRIG 3] still selects track 3: the next [TRK]+[YES] logs track 2 (0-based).
 *
 * A second boot has the page of the fixture (`show`, [TRK]+[UP], opens it) and its page-scoped action `page-hint` ([FUNC]+[DOWN], logs "pg"): what the firmware shows is that the service asks core/ui which page is on top through the firmware's own view stack when the chord starts (the FUNC press, before the firmware pushes its own view over the page), so the shortcut fires when the page was the top view then, and not when the page is closed or a stock window covers it.
 */
const FIXTURE = 'test/shortcut-demo';
const WORD_ON = 0x6f6e0000; // "on\0\0": the first word of the MOD_LOG message
const WORD_OFF = 0x6f666600; // "off\0"
const WORD_PAGE = 0x70670000; // "pg\0\0": the page's own shortcut
const DRAINED = { drained: true } as const;
const WITHIN = { withinMs: 10_000, intervalMs: 100 } as const;

const isCall = (word: number) => (e: DkLogEvent) => (e.args[0]! | 0) === word;

async function boot(h: CardRig): Promise<TestRuntime> {
  const rt = await h.load('shortcut-demo', { modules: [FIXTURE], selection: [moduleStorePath(h.device, FIXTURE)] });
  const info = await bootInfo(rt.session, h.plan);
  expect(info.results.slice(0, 1), 'the fixture loads, so shortcuts.dks accepted its record').toEqual([0]);
  return rt;
}

cardRigs('shortcuts: the key hook', { devices: devicesOf((d) => emulatorSetHas(d, 'core/input')), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('TRK+YES calls on and off and SETTINGS does not get the YES; YES alone does; a trig key under TRK still selects its track', async () => {
    const rt = await boot(h);
    // a card has no debug module, so no log commands: the events are read from the runtime's small ring in memory (error-level events, which the fixture and core/ui log)
    const events = await ringWatch(rt, h.plan);
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    /** The top view of the stack: its object and class. */
    const top = async () => (await readViewStack(read, facts))[0];
    const topIs = (view: number | undefined) => (v: Awaited<ReturnType<typeof top>>) => v?.view === view;
    const anyCall = (e: DkLogEvent) => isCall(WORD_ON)(e) || isCall(WORD_OFF)(e);
    const none = (why: string) => expect(events.none('MOD_LOG', anyCall), why).resolves.toBeUndefined();

    // SETTINGS is open when the top view is not the main screen's
    const main = await top();
    await rt.ui.tap('SETTINGS', { until: DRAINED });
    const settings = await pollUntil(rt.clock, top, (v) => v !== undefined && v.view !== main?.view, {
      ...WITHIN,
      message: 'SETTINGS did not open',
    });

    // TRK+YES: `on` and `off` run; when both keys are up the top view is the same SETTINGS view (the stock track selection that TRK pushed is gone again)
    await rt.ui.tap('YES', { until: DRAINED, held: 'TRK' });
    await events.next('MOD_LOG', isCall(WORD_ON), 3000);
    await events.next('MOD_LOG', isCall(WORD_OFF), 3000);
    await none('one on and one off, no more');
    await pollUntil(rt.clock, top, topIs(settings!.view), { ...WITHIN, message: 'SETTINGS is not the top view again' });
    expect(await top(), 'YES did not reach SETTINGS: no submenu opened').toEqual(settings);

    // YES alone is not bound: it reaches SETTINGS, which opens a submenu (another top view), and the service calls nothing
    await rt.ui.tap('YES', { until: DRAINED });
    await pollUntil(rt.clock, top, (v) => v !== undefined && v.view !== settings!.view, { ...WITHIN, message: 'YES alone did not open the submenu' });
    await none('YES alone calls nothing');
    await rt.ui.tap('NO', { until: DRAINED });
    await pollUntil(rt.clock, top, topIs(settings!.view), { ...WITHIN, message: 'NO did not close the submenu' });
    await rt.ui.tap('NO', { until: DRAINED });
    await pollUntil(rt.clock, top, topIs(main?.view), { ...WITHIN, message: 'NO did not leave SETTINGS' });

    // TRK+TRIG 3 selects track 3 as stock; the next TRK+YES logs the selected track (0-based)
    await rt.ui.tap('TRIG 3', { until: DRAINED, held: 'TRK' });
    await rt.ui.tap('YES', { until: DRAINED, held: 'TRK' });
    const on = await events.next('MOD_LOG', isCall(WORD_ON), 3000);
    expect(on.args[4]! | 0, 'the selected track when the combination completed').toBe(2);
    await events.next('MOD_LOG', isCall(WORD_OFF), 3000);
    await rt.session.expectNoFault('shortcut hook');
  });

  test('a page shortcut fires while its page is the top view, and not when the page is closed or a stock window covers it', async () => {
    const rt = await boot(h);
    const events = await ringWatch(rt, h.plan);
    const facts = viewStackFacts(h.device);
    if (!facts) throw new Error(`${h.device} has no [ui] facts`);
    const read = emulatorRead(rt.session);
    const top = async () => (await readViewStack(read, facts))[0];
    const topIs = (view: number | undefined) => (v: Awaited<ReturnType<typeof top>>) => v?.view === view;
    const isPage = isCall(WORD_PAGE);
    const none = (why: string) => expect(events.none('MOD_LOG', isPage), why).resolves.toBeUndefined();
    const pageHint = () => rt.ui.tap('DOWN', { until: DRAINED, held: 'FUNC' });

    const main = await top();
    await pageHint();
    await none('the page is not open: its shortcut does not fire');

    // [TRK]+[UP] opens the page
    await rt.ui.tap('UP', { until: DRAINED, held: 'TRK' });
    const page = await pollUntil(rt.clock, top, (v) => v !== undefined && v.view !== main?.view, { ...WITHIN, message: 'the page did not open' });
    await pageHint();
    await events.next('MOD_LOG', isPage, 3000);

    // YES on the page opens a stock message window over it: the page is covered
    await rt.ui.tap('YES', { until: DRAINED });
    await pollUntil(rt.clock, top, (v) => v !== undefined && v.view !== page!.view, { ...WITHIN, message: 'the message window did not open over the page' });
    await pageHint();
    await none('a stock window covers the page: its shortcut does not fire');

    // NO dismisses the message: the page is on top again and its shortcut fires again
    await rt.ui.tap('NO', { until: DRAINED });
    await pollUntil(rt.clock, top, topIs(page!.view), { ...WITHIN, message: 'NO did not dismiss the message window' });
    await pageHint();
    await events.next('MOD_LOG', isPage, 3000);

    // NO closes the page: its shortcut is off again
    await rt.ui.tap('NO', { until: DRAINED });
    await pollUntil(rt.clock, top, topIs(main?.view), { ...WITHIN, message: 'NO did not close the page' });
    await pageHint();
    await none('the page is closed: its shortcut does not fire');
    await rt.session.expectNoFault('page shortcut');
  });
});
