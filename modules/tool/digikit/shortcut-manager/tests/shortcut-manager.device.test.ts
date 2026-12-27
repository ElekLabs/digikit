import { emulatorSetHas, viewClassOf, viewStackFacts, word } from '@digi/test-support';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { emulatorRead } from '@digi/test-support/device';
import { expect, test } from 'vitest';
import type { DkLogEvent } from '@digi/dk-session';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { type CardRig } from '@digi/regression/runtime/card-rig-api.ts';
import { compareToGolden, mismatchesOf, readBoxes, readGolden } from '@digi/regression/runtime/golden-screen.ts';
import { openDigikitRow } from '@digi/regression/runtime/flows/menu.ts';
import { closeToMain } from '@digi/regression/runtime/menu-cursor.ts';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import {
  decodeSettings,
  dkpOf,
  idHash,
  loadProject,
  ProjectLog,
  projectPaths,
  type ProtocolRun,
  readStoreFile,
  savePanelProject,
  saveProjectAs,
  settingsMap,
  settingsRecord,
  slotFile,
} from '@digi/regression/runtime/project-kit.ts';
import { packageSymbol } from '@digi/regression/runtime/runtime-plan.ts';
import { ringWatch } from '@digi/regression/runtime/runtime-menu.ts';
import { stackKey } from '@digi/regression/runtime/ui.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';

/**
 * The shortcut manager on the device: DIGIKIT > Shortcut Manager over the shortcuts service and the binding list. The page's rules are host tests (tests/logic.hostc.test.ts); what the
 * firmware shows here is that the module's row opens its view and NO closes it, that the stock confirm asks about keys the instrument uses, that keys kept for every project fire
 * and survive a restart, that [FUNC]+[NO] gives the module's keys back, and that keys kept for one project go with that project's file. The action is `hint` of the fixture
 * `test/shortcut-demo` ([TRK]+[YES]; its `on` logs "on"). `digikit/debug` is on the card for the log of the project service, `test/project-user` to bring that service. No SHARC.
 *
 * Waits are on log events, on the view stack, on the two lines of the stock confirm, on the settings record, on the project file and on the screen: a key inside the page ends when the
 * screen is the host golden of the state it must lead to (the stories `shortcut-manager-device-*`, sdk/stories/scenarios/shortcut_manager.c, which draw what this card shows).
 * No shown line goes away by itself, so the whole screen is compared (`golden-screen.ts`: exact outside the texts, the same ink rows and columns inside). Every recording is of keys
 * the instrument uses, so the question where to save follows the answer to the confirm.
 */
const MODULE = 'digikit/shortcut-manager';
const ACTIONS = 'test/shortcut-demo';
const DEBUG = 'digikit/debug';
const USER = 'test/project-user';
const ROW = 'Shortcut Manager';
const WORD_ON = 0x6f6e0000; // "on\0\0": the first word of the MOD_LOG message
const WITHIN = { withinMs: 20_000 } as const;
/** The period of the card's selection record (DSP blocks): short, so STABLE ends the wait for the boot's work soon. */
const STABLE_BLOCKS = 300;
/** The slots of the two projects: the one with no keys of its own, and the one that gets them. */
const SLOT_PLAIN = 0;
const SLOT_OWN = 1;
/** The stock combinations the test records, each with [FUNC]: the key (`number` in <dk/shared/keys.h>) and what the instrument does on it. */
const PLAY = { key: 'PLAY', number: 20, stock: 'CLEAR PATTERN' } as const;
const TEMPO = { key: 'TEMPO', number: 9, stock: 'TAP TEMPO' } as const;
const FUNC = 17;
/** The second line of the module's confirm. */
const ASKS = 'USE ANYWAY?';

const isOn = (e: DkLogEvent) => (e.args[0]! | 0) === WORD_ON;
const hex = (v: number, bytes: number) => (v >>> 0).toString(16).padStart(2 * bytes, '0');

/** The saved form of the bindings (`saved_bindings.rs`): version 1 alone, or with the one entry "`hint` has the keys FUNC + `press`" (10 bytes, the action, a key source, state 0). */
const NO_ENTRY = '01';
const entry = (press: number) => `${NO_ENTRY}0a${hex(idHash('hint'), 4)}0100${hex(FUNC, 2)}${hex(press, 2)}`;

async function boot(h: CardRig): Promise<TestRuntime> {
  const modules = [ACTIONS, MODULE, DEBUG, USER];
  const selection = modules.map((m) => moduleStorePath(h.device, m));
  const rt = await h.load('shortcut-manager', { modules, selection, stableBlocks: STABLE_BLOCKS });
  const info = await bootInfo(rt.session, h.plan);
  expect(info.results.slice(0, modules.length), 'the fixtures and the module load').toEqual([0, 0, 0, 0]);
  return rt;
}

const usbOf =
  (h: CardRig, rt: TestRuntime): ProtocolRun =>
  (call) =>
    h.usb(rt, call);

/** The log of the runtime from this boot's first event, once the boot's work is done. */
async function bootLog(h: CardRig, rt: TestRuntime): Promise<ProjectLog> {
  const log = await ProjectLog.openBoot(usbOf(h, rt), rt.clock);
  await log.until('STABLE', () => true, { what: 'STABLE after the boot' });
  return log;
}

/** The saved changes of the fixture's bindings in the settings record of the device, as hex, or null when it has none. A read that fails is an error, not a value. */
async function deviceKeys(h: CardRig, rt: TestRuntime): Promise<string | null> {
  const stored = decodeSettings((await h.usb(rt, settingsRecord)).raw);
  if (!stored) throw new Error('the settings record of the device is not a valid record');
  const map = settingsMap(stored);
  return map[`~b/${ACTIONS}`] ?? null;
}

/** Does the file of the project in `slot` hold the value `saved` (hex) of the fixture's bindings, as the entry of its key? */
async function projectHolds(h: CardRig, rt: TestRuntime, slot: number, saved: string): Promise<boolean> {
  const path = slotFile(await projectPaths(usbOf(h, rt)), slot);
  if (!path) throw new Error(`the project of slot ${slot} has no file`);
  const file = dkpOf(await h.usb(rt, (dk) => readStoreFile(dk, path)));
  const key = Buffer.from(`~b/${ACTIONS}`);
  const value = Buffer.from(saved, 'hex');
  return file.sections.includes(
    Buffer.concat([Buffer.from([key.length]), key, Buffer.from([0, value.length]), value]),
  );
}

/** The states of the page, each the golden of a story `shortcut-manager-device-<state>`. */
type State =
  | 'modules'
  | 'actions'
  | 'recording'
  | 'where-play'
  | 'kept-play'
  | 'where-tempo'
  | 'where-this'
  | 'saved-this';

/** The wait that ends when the screen is the state `state` of the page. */
function screen(rt: TestRuntime, state: State) {
  const device = rt.session.options.device;
  const name = `shortcut-manager-device-${state}`;
  const golden = readGolden(device, name);
  const boxes = readBoxes(device, name).map((box) => [box]);
  const whole = { x: 0, y: 0, w: golden.width, h: golden.height };
  let problems: string[] = [];
  return {
    state: async () =>
      (problems = mismatchesOf(compareToGolden(golden, await rt.session.frameBytes(), whole, boxes))),
    done: (now: string[]) => now.length === 0,
    ...WITHIN,
    get what() {
      return `the page shows ${state} (${problems.join('; ')})`;
    },
  };
}

/** DIGIKIT > Shortcut Manager from a closed menu, then YES on the module's row: the page is open on the modules with actions. Returns the view stack of the menu under it. */
async function openPage(rt: TestRuntime) {
  await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
  const root = await rt.ui.stack();
  await rt.ui.tap('YES', { until: { stack: (now) => now.length === root.length + 1, what: 'the page opened' } });
  await rt.ui.wait(screen(rt, 'modules'));
  return root;
}

/** NO from the actions back to the modules, NO from the page to the menu, then NO until the main screen is on top. */
async function closePage(rt: TestRuntime, root: Awaited<ReturnType<TestRuntime['ui']['stack']>>) {
  await rt.ui.tap('NO', { until: screen(rt, 'modules') });
  await rt.ui.tap('NO', { until: { stack: (now) => stackKey(now) === stackKey(root), what: 'the page closed' } });
  await closeToMain(rt);
}

/** Is the top view a stock confirm with exactly these two lines? The device file says where a ConfirmWindow holds them (`[ui.confirm]`). */
async function confirmShows(rt: TestRuntime, lines: readonly [string, string]): Promise<boolean> {
  const device = rt.session.options.device;
  const at = viewStackFacts(device)?.confirm;
  if (!at) throw new Error(`${device} has no [ui.confirm] facts`);
  const top = (await rt.ui.stack())[0];
  if (top?.vptr !== viewClassOf(device, 'confirm')) return false;
  const read = emulatorRead(rt.session);
  const shown = await Promise.all(
    [at.titleOff, at.textOff].map(async (off, i) => {
      const data = Buffer.from(await read(top.view + off, 4)).readUInt32BE(0);
      const want = Buffer.from(`${lines[i]!}\0`, 'latin1');
      return Buffer.from(await read(data, want.length)).equals(want);
    }),
  );
  return shown.every(Boolean);
}

/**
 * From the modules of the open page: the fixture's first action gets FUNC + `combo`, the stock confirm is answered with YES and the question where to save shows the state
 * `asks`.
 */
async function record(rt: TestRuntime, combo: typeof PLAY | typeof TEMPO, asks: State) {
  await rt.ui.tap('YES', { until: screen(rt, 'actions') });
  await rt.ui.tap('YES', { until: screen(rt, 'recording') });
  const lines = [`USED BY ${combo.stock}`, ASKS] as const;
  await rt.ui.tap(combo.key, {
    held: 'FUNC',
    until: {
      state: () => confirmShows(rt, lines),
      done: (shows: boolean) => shows,
      ...WITHIN,
      what: `the stock confirm "${lines.join(' / ')}"`,
    },
  });
  await rt.ui.tap('YES', { until: screen(rt, asks) });
}

/** FUNC + `combo` fires the action. */
async function fires(h: CardRig, rt: TestRuntime, combo: typeof PLAY | typeof TEMPO) {
  const events = await ringWatch(rt, h.plan);
  await events.tap(rt.ui, combo.key, 'MOD_LOG', isOn, { held: 'FUNC' });
}

/** The module's own keys, TRK + YES, fire the action. */
async function firesByDefault(h: CardRig, rt: TestRuntime) {
  const events = await ringWatch(rt, h.plan);
  await events.tap(rt.ui, 'YES', 'MOD_LOG', isOn, { held: 'TRK' });
}

cardRigs('shortcut manager', { devices: devicesOf((d) => emulatorSetHas(d, 'core/ui')), dsp: 'zero', symbols: CARD_SYMBOLS, initial: () => ({}), project: true, uploads: true, relaxFs: true }, (h) => {
  test('keys recorded for every project survive a restart until FUNC+NO; keys recorded for this project come and go with its file', async () => {
    let rt = await boot(h);
    let log = await bootLog(h, rt);
    // the project gets a slot, so the page asks where to save
    await saveProjectAs(rt, SLOT_PLAIN, { events: log });

    // the row opens the page, NO closes it, twice: the second open needs the first view's state free
    await openDigikitRow(rt, ROW, { moduleRows: [ROW] });
    const root = await rt.ui.stack();
    for (const turn of ['first', 'second']) {
      await rt.ui.tap('YES', { until: { stack: (now) => now.length === root.length + 1, what: `the page opened, the ${turn} time` } });
      await rt.ui.tap('NO', { until: { stack: (now) => stackKey(now) === stackKey(root), what: `the page closed, the ${turn} time` } });
    }
    expect(await word(rt.session, await packageSymbol(rt.session, h.plan, 'MENU_POPUPS')), 'the menu opened no dialog').toBe(0);
    await closeToMain(rt);

    // every project: a combination the instrument uses, kept after its confirm
    let menu = await openPage(rt);
    await record(rt, PLAY, 'where-play');
    await rt.ui.tap('YES', {
      until: { state: () => deviceKeys(h, rt), done: (v: string | null) => v === entry(PLAY.number), ...WITHIN, what: 'the new keys in the settings record' },
    });
    // the row shows the keys once the service has read them
    await rt.ui.wait(screen(rt, 'kept-play'));
    await closePage(rt, menu);

    // the keys survive a restart and fire (that the old ones do not is the assembly test of the binding list)
    rt = await h.restart(rt);
    log = await bootLog(h, rt);
    await fires(h, rt, PLAY);

    // FUNC+NO on the action gives the module's keys again
    menu = await openPage(rt);
    await rt.ui.tap('YES', { until: screen(rt, 'kept-play') });
    await rt.ui.tap('NO', {
      held: 'FUNC',
      until: { state: () => deviceKeys(h, rt), done: (v: string | null) => v === NO_ENTRY, ...WITHIN, what: 'the reset in the settings record' },
    });
    await rt.ui.wait(screen(rt, 'actions'));
    await closePage(rt, menu);
    await firesByDefault(h, rt);

    // this project: the entry is in the file of the project and not in the record of the device
    await saveProjectAs(rt, SLOT_OWN, { events: log, from: SLOT_PLAIN });
    menu = await openPage(rt);
    await record(rt, TEMPO, 'where-tempo');
    await rt.ui.tap('DOWN', { until: screen(rt, 'where-this') });
    await rt.ui.tap('YES', { until: screen(rt, 'saved-this') });
    await closePage(rt, menu);
    await savePanelProject(rt, { events: log, from: SLOT_OWN });
    expect(await projectHolds(h, rt, SLOT_OWN, entry(TEMPO.number)), 'the file of the project has the keys').toBe(true);
    expect(await deviceKeys(h, rt), 'the record of the device has none').toBe(NO_ENTRY);
    await fires(h, rt, TEMPO);

    // another project has the default keys, and the first has its own again
    await loadProject(rt, SLOT_PLAIN, { events: log, from: SLOT_OWN, saved: [SLOT_PLAIN, SLOT_OWN] });
    await firesByDefault(h, rt);
    await loadProject(rt, SLOT_OWN, { events: log, from: SLOT_PLAIN, saved: [SLOT_PLAIN, SLOT_OWN] });
    await fires(h, rt, TEMPO);
    await rt.session.expectNoFault('shortcut manager');
  });
});
