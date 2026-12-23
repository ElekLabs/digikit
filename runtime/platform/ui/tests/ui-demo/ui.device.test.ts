import { emulatorSetHas, encoder, hasPeerAudio, renderShots, readTopMenuItems, viewClassOf, viewStackFacts } from '@digi/test-support';
import { withViewObserver } from '@digi/dk-session';
import { emulatorRead } from '@digi/test-support/device';
import { expect } from 'vitest';
import { devicesOf } from '@digi/regression/runtime/devices.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { installModules } from '@digi/regression/runtime/module-install.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { viewChanged, viewWatch } from '@digi/regression/runtime/machine-list.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { guestCursor, guestPanelCursor, guestScroll, moveCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  devices: ['dt2', 'dn2', 'st'],
  modules: ['digikit/debug', 'test/ui-demo'],
  sources: ['sdk/decl/imports/ui.toml'],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its view observer (the VIEW_CHANGED events the test waits on); its own behaviour is not asserted here',
    },
  ],
});

/**
 * What only the firmware shows of the controls of core/ui (docs/TESTING.md, fixture `test/ui-demo`): a content module that adds the SETTINGS row UI DEMO in `init`
 * (`dk_ui_settings_row`) and opens a menu with one row of each kind, a text page, a list with check marks and a side panel, an empty list, a confirm, a choice and a
 * toast. The row is the last of SETTINGS; the module's state (the value, the check marks, the events and the last answer) is read with its command 0x0f.
 */
const REPORT = 0x0f;

type Demo = { value: number; checks: number[]; events: number; answer: number };

runtimeTests(
  'SDK UI without DSP',
  async (rt) => {
    const { session, dk } = rt;
    const device = session.options.device;
    const artifacts = liveArtifacts(session, 'sdk-ui-zero');
    await installModules(
      dk,
      [DEBUG_MODULE, 'test/ui-demo'].map((id) => ({ id, artifact: moduleArtifact(device, id) })),
      { device, session },
    );
    // the status names the mode the session runs (a peer-CPU device answers its mailbox in `zero` too); no DSP code is loaded either way
    expect((await session.status()).dsp).toBe(session.dsp);
    if (!hasPeerAudio(device)) expect((await session.status()).audio).toBeNull();
    const state = async (): Promise<Demo> => {
      const reply = await dk.request(REPORT);
      expect(reply.status, 'the module registered its command in init').toBe(0);
      const b = Buffer.from(reply.body);
      expect(b.length, 'report length').toBe(24);
      return {
        value: b.readInt32BE(0),
        checks: [b.readInt32BE(4), b.readInt32BE(8), b.readInt32BE(12)],
        events: b.readInt32BE(16),
        answer: b.readInt32BE(20),
      };
    };
    const read = async (name: 'value' | 'events' | 'answer' | 'check1' | 'check2') =>
      name === 'check1' ? (await state()).checks[1]! : name === 'check2' ? (await state()).checks[2]! : (await state())[name];
    // a key press ends on its delivery; what it did is then read from the module's state or the frame, each awaited by the helpers below
    const press = (key: string) => rt.ui.tap(key, { until: { drained: true } });
    const frame = (tag: string) => shot(session, artifacts, tag);
    // the frame is the authoritative readback of a redraw (no redraw event exists): poll it until it differs from, or equals, the given hash
    const frameChanged = (tag: string, old: string) =>
      pollEmulated(session, () => frame(tag), (hash) => hash !== old, { emulatedMs: 10_000, message: `the screen did not redraw (${tag})` });
    const frameEquals = (tag: string, expected: string) =>
      pollEmulated(session, () => frame(tag), (hash) => hash === expected, { emulatedMs: 10_000, message: `the screen did not return to the expected frame (${tag})` });
    // the module's state is the readback of a key's effect: press and wait until the named reading is `done`
    const pressUntil = (key: string, name: Parameters<typeof read>[0], done: (n: number) => boolean, what: string) =>
      rt.ui.tap(key, { until: { state: () => read(name), done, withinMs: 10_000, what } });
    // a DOWN or UP ends on the firmware's cursor (the row under it in the top menu's object), the exact state the key sets; the redraw is read from the frame after it
    const cursor = guestCursor(rt);
    const panelCursor = guestPanelCursor(rt);
    const step = async (key: 'UP' | 'DOWN') => {
      const was = await cursor.selected();
      await rt.ui.tap(key, { until: { state: cursor.selected, done: (n: number) => n !== was, what: `the cursor moved on ${key}`, withinMs: 10_000 } });
    };
    // the last frame that is known to show the state reached so far: a frame assertion after an action polls until the screen differs from it (after the state readback matched) or equals the expected one
    let seen = '';
    const showsNew = async (tag: string) => (seen = await frameChanged(tag, seen));
    const showsAgain = async (tag: string, expected: string) => (seen = await frameEquals(tag, expected));
    const facts = viewStackFacts(device);
    if (!facts) throw new Error(`${device} has no [ui] facts`);
    const startTopVptr = viewClassOf(device, 'help_bubble');
    const events = await rt.listen({ fromBoot: true });
    await withViewObserver(dk, events, async (_base, generation) => {
      const watch = viewWatch(dk, generation);
      const changed = viewChanged(watch);
      // a key that opens, closes or replaces a view: the top view becomes the named view (a module's own view has a class of the runtime's copy and no name: the firmware's VIEW_CHANGED ends
      // the wait), then the screen shows the new view (the frame is no longer the old view's)
      const flip = async (key: string, view?: string, tag = 'flip') => {
        await rt.ui.tap(key, { until: view ? { view } : changed });
        return showsNew(tag);
      };
      // the cursor of the top menu goes to the row (each key ends on the firmware's cursor), then the screen shows it
      const go = async (target: number) => {
        if ((await cursor.selected()) === target) return;
        await moveCursor(rt, target, cursor);
        await showsNew(`row-${target}`);
      };

      // The firmware builds its stack in passes after the restore and ends with the help bubble: the view that arrived last is the start of the test, not the first stack that has a view.
      if ((await watch.current()).classId !== startTopVptr)
        await rt.ui.wait(viewChanged(watch, (a) => a.classId === startTopVptr, 30_000));
      // SETTINGS: the module's row is the last (the item count is read from the Menu object of the firmware)
      // the firmware is at rest on the help bubble over the main screen: this frame is the start
      seen = await session.frameHash();
      await flip('SETTINGS', 'settings', 'settings');
      const readMem = emulatorRead(session);
      const rows = await readTopMenuItems(readMem, facts);
      await go(rows - 1);
      const initial = await flip('YES', 'vertical_menu', 'menu');
      const before = await read('events');
      // the row's event and its redraw are what the press waits on, not a fixed redraw time
      await rt.ui.tap('YES', { until: { state: () => read('events'), done: (n: number) => n === before + 1, withinMs: 10_000, what: 'the toggle event' } });
      await showsNew('toggle-off');
      await pressUntil('YES', 'events', (n) => n === before + 2, 'the second toggle event');
      await showsAgain('toggle-on', initial);
      await go(1);
      const value = await read('value');
      const valueFrame = seen;
      // The firmware accelerates encoder events; an isolated event can round to zero.
      for (let i = 0; i < 30; i++) {
        await session.client.inputTurn(encoder('ENC A'), 1);
        await rt.ui.wait({ ms: 2, why: SETTLE });
      }
      // the firmware has applied the turns once the inputs are drained: the value read then is the final one, and the screen shows it
      await rt.ui.wait({ drained: true });
      expect(await read('value'), 'the value rose').toBeGreaterThan(value);
      await showsNew('value-after');
      expect(seen).not.toBe(valueFrame);

      await go(5);
      const page = await flip('YES', undefined, 'text-page');
      // A text page is a scroll view: its DOWN moves the scroll word (Menu +0x14), never the selection, so each press ends on the word that moves (finding 232; the module's page is taller than the screen).
      const scroll = guestScroll(rt);
      for (let i = 0; i < 3; i++) {
        const was = await scroll();
        await rt.ui.tap('DOWN', { until: { state: scroll, done: (n: number) => n > was, what: 'the text page scrolled on DOWN', withinMs: 10_000 } });
      }
      await showsNew('text-page-scrolled');
      expect(seen).not.toBe(page);
      await flip('NO', 'vertical_menu');
      await go(6);
      await flip('YES', undefined, 'list');
      await step('DOWN');
      await showsNew('list-unchecked');
      await pressUntil('YES', 'check1', (n) => n === 1, 'the first check mark');
      await showsNew('list-checked');
      await press('RIGHT');
      await showsNew('list-panel');
      const panelWas = await panelCursor.selected();
      await rt.ui.tap('DOWN', { until: { state: panelCursor.selected, done: (n: number) => n !== panelWas, what: 'the side panel cursor moved on DOWN', withinMs: 10_000 } });
      await showsNew('panel-second');
      const beforePanel = await read('events');
      await pressUntil('YES', 'events', (n) => n === beforePanel + 1, 'the panel action event');
      await step('DOWN');
      await showsNew('list-before-third');
      await pressUntil('YES', 'check2', (n) => n === 1, 'the third check mark');
      const refused = await showsNew('list-third-checked');
      const beforeBack = await read('events');
      await pressUntil('NO', 'events', (n) => n === beforeBack + 1, 'the refused back event');
      await showsAgain('list-refused-back', refused);
      await press('YES');
      await flip('NO', 'vertical_menu');
      await go(7);
      const empty = await flip('YES', undefined, 'empty-list');
      const beforeEmpty = await read('events');
      // both keys are taken by the firmware (the inputs are drained) before the stack and the module are read: an action, a panel or a view that they opened is on the stack by then
      const emptyStack = (await rt.ui.stack()).map((v) => v.view);
      await press('YES');
      await press('RIGHT');
      expect((await rt.ui.stack()).map((v) => v.view), 'the keys opened no view').toEqual(emptyStack);
      expect(await read('events')).toBe(beforeEmpty);
      await showsAgain('empty-list-no-actions', empty);
      await flip('NO', 'vertical_menu');

      // the stock Message window: on the view stack, with the firmware's own countdown that would close it by itself switched off (+0x68, `cf.window.struct.MessageWindow`), until a key closes it
      await go(8);
      const beforeMessage = await read('events');
      const message = await flip('YES', 'message', 'message');
      expect(await read('events')).toBe(beforeMessage + 1);
      const top = await watch.current();
      const countdown = Buffer.from(await readMem(top.object + 0x68, 4)).readUInt32BE(0);
      expect(countdown, 'the countdown that closes the message by itself is off').toBe(0);
      await flip('NO', 'vertical_menu', 'message-dismissed');
      // the render check of the two texts a failed pick can show: lines that do not fit are cut to the box, and the TOO BIG text fits whole
      for (const [target, tag] of [[9, 'message-long'], [10, 'message-too-big']] as const) {
        await go(target);
        expect(await flip('YES', 'message', tag)).not.toBe(message);
        await flip('NO', 'vertical_menu');
      }

      await go(3);
      await flip('YES', 'confirm', 'confirm');
      await flip('NO', 'vertical_menu', 'confirm-dismissed');
      expect(await read('answer')).toBe(0);
      await flip('YES', 'confirm');
      await flip('YES', 'vertical_menu');
      expect(await read('answer')).toBe(1);
      await go(4);
      await flip('YES', 'multi_choice');
      await press('DOWN');
      await press('DOWN');
      await flip('YES', 'vertical_menu');
      expect(await read('answer')).toBe(2);
      const choice = await flip('YES', 'multi_choice', 'choice');
      const beforeCancel = await read('events');
      await flip('NO', 'vertical_menu');
      expect(await read('events')).toBe(beforeCancel);
      await flip('YES', 'multi_choice');
      await showsAgain('choice-reopened', choice);
      await flip('NO', 'vertical_menu');

      await go(2);
      const beforeToast = await read('events');
      await pressUntil('YES', 'events', (n) => n === beforeToast + 1, 'the toast event');
      // the main screen draws the toast (finding 71: a menu does not): back out of the menus, see it, and wait for the firmware to take it off
      await flip('NO', 'settings');
      // the toast event was read; the main screen then shows it
      const toast = await flip('NO', 'help_bubble', 'toast');
      await pollEmulated(session, () => frame('toast-expired'), (hash) => hash !== toast, {
        emulatedMs: 20_000,
        message: 'the toast is still on the main screen',
      });
    });
    await session.expectNoFault('SDK row/list/dialog/toast interactions without DSP');
    if (!hasPeerAudio(device)) expect((await session.status()).audio).toBeNull();
    // the frames as PNG for a look (copied to DIGIKIT_SHOTS when set)
    renderShots(artifacts);
  },
  { dsp: 'zero', devices: devicesOf((device) => emulatorSetHas(device, 'core/ui')) },
);
