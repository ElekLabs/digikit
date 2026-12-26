import { pollUntil, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import type { DkLogEvent } from '@digi/dk-session';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { decodeSettings, idHash, settingsMap, settingsRecord } from '@digi/regression/runtime/project-kit.ts';
import { packageSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * The shortcut manager on the device: DIGIKIT > SHORTCUT MANAGER over the shortcuts service and the binding list. The page's rules are host tests (tests/logic.hostc.test.ts); what the
 * firmware shows here is that the module's row opens its view and NO closes it, that new keys recorded on the page fire the action and survive a restart, and that the module's keys
 * come back with [FUNC]+[NO]. The action is `hint` of the fixture `test/shortcut-demo` ([TRK]+[YES]; its `on` logs "on"). No SHARC. Waits are on log events, on the identity of the top
 * view, on the picture the page draws and on the settings record.
 */
const MODULE = 'digikit/shortcut-manager';
const ACTIONS = 'test/shortcut-demo';
const ROW = 'SHORTCUT MANAGER';
const WORD_ON = 0x6f6e0000; // "on\0\0": the first word of the MOD_LOG message
const WITHIN = { withinMs: 20_000 } as const;

const isOn = (e: DkLogEvent) => (e.args[0]! | 0) === WORD_ON;

async function boot(h: CardRig): Promise<TestRuntime> {
  const selection = [ACTIONS, MODULE].map((m) => moduleStorePath(h.device, m));
  const rt = await h.load('shortcut-manager', { modules: [ACTIONS, MODULE], selection });
  const info = await bootInfo(rt.session, h.plan);
  expect(info.results.slice(0, 2), 'the fixture and the module load').toEqual([0, 0]);
  return rt;
}

/** The saved form of the fixture's bindings (`saved_bindings.rs`): version 1 alone, or with the one entry "`hint` has TRK + LEFT" (10 bytes, the action, a key source, state 0, keys 16 and 13). */
const NO_ENTRY = '01';
const hintHash = (idHash('hint') >>> 0).toString(16).padStart(8, '0');
const RECORDED = `${NO_ENTRY}0a${hintHash}01000010000d`;

/** The saved changes of the fixture's bindings in the settings record, as hex, or null when it has none. A read that fails is an error, not a value. */
async function savedKeys(h: CardRig, rt: TestRuntime): Promise<string | null> {
  const record = decodeSettings((await h.usb(rt, settingsRecord)).raw);
  if (!record) throw new Error('the settings record of the device is not a valid record');
  return settingsMap(record)[`~b/${ACTIONS}`] ?? null;
}

/** A key whose effect is a new picture of the page. */
async function pageKey(rt: TestRuntime, key: string, what: string, held?: string): Promise<void> {
  const before = await rt.session.frameHash();
  await rt.ui.tap(key, { held, until: { state: () => rt.session.frameHash(), done: (now: string) => now !== before, what } });
}

/** DIGIKIT > SHORTCUT MANAGER from a closed menu, then YES on the module's row: the page is open on the modules with actions. Returns the view stack of the menu under it. */
async function openPage(rt: TestRuntime) {
  await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
  const root = await rt.ui.stack();
  const menu = await rt.session.frameHash();
  await rt.ui.tap('YES', { until: { stack: (now) => now.length === root.length + 1, what: 'the page opened' } });
  await pollUntil(rt.clock, () => rt.session.frameHash(), (now) => now !== menu, { ...WITHIN, message: 'the page was not drawn' });
  return root;
}

/** NO until the menu is gone. */
async function closePage(rt: TestRuntime, root: Awaited<ReturnType<TestRuntime['ui']['stack']>>) {
  await rt.ui.tap('NO', { until: { stack: (now) => stackKey(now) === stackKey(root), what: 'the page closed' } });
  await rt.ui.tap('NO', { until: { stack: (now) => now.length < root.length, what: 'the DIGIKIT menu closed' } });
}

cardRigs('shortcut manager', { dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), uploads: true, relaxFs: true }, (h) => {
  test('new keys recorded on the page fire the action after a restart, and FUNC+NO gives the module keys back', async () => {
    let rt = await boot(h);

    // the row opens the page, NO closes it, twice: the second open needs the first view's state free
    await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
    const root = await rt.ui.stack();
    for (const turn of ['first', 'second']) {
      await rt.ui.tap('YES', { until: { stack: (now) => now.length === root.length + 1, what: `the page opened, the ${turn} time` } });
      await rt.ui.tap('NO', { until: { stack: (now) => stackKey(now) === stackKey(root), what: `the page closed, the ${turn} time` } });
    }
    expect(await word(rt.session, await packageSymbol(rt.session, h.plan, 'MENU_POPUPS')), 'the menu opened no dialog').toBe(0);
    await rt.ui.tap('NO', { until: { stack: (now) => now.length < root.length, what: 'the DIGIKIT menu closed' } });

    // record TRK+LEFT for the fixture's first action and keep it for every project
    let menu = await openPage(rt);
    await pageKey(rt, 'YES', 'the actions of the fixture');
    await pageKey(rt, 'YES', 'the page records keys');
    await pageKey(rt, 'LEFT', 'the page asks where to save', 'TRK');
    await rt.ui.tap('YES', { until: { state: () => savedKeys(h, rt), done: (v: string | null) => v === RECORDED, ...WITHIN, what: 'the new keys in the settings record' } });
    await closePage(rt, menu);

    // the keys survive a restart and fire (that the old ones do not is the assembly test of the binding list)
    rt = await h.restart(rt);
    let events = await ringWatch(rt, h.plan);
    await events.tap(rt.ui, 'LEFT', 'MOD_LOG', isOn, { held: 'TRK' });

    // FUNC+NO on the action gives the module's keys again
    menu = await openPage(rt);
    await pageKey(rt, 'YES', 'the actions of the fixture');
    await rt.ui.tap('NO', { held: 'FUNC', until: { state: () => savedKeys(h, rt), done: (v: string | null) => v === NO_ENTRY, ...WITHIN, what: 'the reset in the settings record' } });
    await closePage(rt, menu);
    events = await ringWatch(rt, h.plan);
    await events.tap(rt.ui, 'YES', 'MOD_LOG', isOn, { held: 'TRK' });
    await rt.session.expectNoFault('shortcut manager');
  });
});
