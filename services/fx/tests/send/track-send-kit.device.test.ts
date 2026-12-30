import { FXR } from '@digi/regression/runtime/dsp-state.ts';
import path from 'node:path';
import { savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { encoder, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { stackChanged } from '@digi/regression/runtime/ui.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX_COUNTS } from '@digi/regression/runtime/fx-pages-ui.ts';
import { FX } from '@digi/regression/runtime/fixtures.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { amountShown, halfword, kitMenu, kitSlotOne, selectTrack, setAmount } from '@digi/regression/runtime/fx-track-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { closeToMain, guestPanelCursor } from '@digi/regression/runtime/menu-cursor.ts';
import { lockCheck } from '@digi/regression/runtime/project-kit.ts';
import { SEEDED, sendKey, trackRouteSuite } from './track-send-support.ts';

// Track FX send page (setup: track-send-support.ts), kit and lock legs: kit loading keeps the amounts and the project save controls stay ordered. What the host proves is listed in send-pcm.device.test.ts.

/** The class (vtable + 8) of the Save Kit list, which the device files do not name. */
const SAVE_KIT_LIST = { dn2: 0x401e67c4, dt2: 0x401fdbc8 } as const;

/** KIT > SAVE into the first slot of the +Drive: the slot list, the name editor, and the popup that says the file is saved, which closes by itself. */
async function saveKitToSlotOne(runtime: TestRuntime) {
  const list: number = SAVE_KIT_LIST[runtime.session.options.device as keyof typeof SAVE_KIT_LIST];
  await kitMenu(runtime, 1);
  await runtime.ui.tap('YES', { until: { stack: (now) => now[0]?.vptr === list, what: 'the Save Kit list' } });
  await kitSlotOne(runtime);
  await runtime.ui.tap('YES', { until: { view: 'name_editor' } });
  await runtime.ui.tap('YES', { until: { view: 'popup' } });
  const saved = (await runtime.ui.stack())[0]!.vptr;
  await runtime.ui.wait({ stack: (now) => now.every((v) => v.vptr !== saved), what: 'the SAVED popup is closed' });
}

trackRouteSuite('route-kit', { machines: [], initial: 'send', presets: ['send', 'seeded'], dsp: 'link', savesProject: true }, (t) => {
  const { device, context, locks, sym, chain, amounts, settings, pageTwo } = t;
  const boot = t.booter('send');
  test('each pattern keeps its own amounts and a loaded kit file gets the start amounts', async () => {
    // A kit assigned to the live kit is what a hook tells from the stock loads: only the firmware shows where that happens
    console.info('track FX leg:', 'kit loading and another pattern');
    {
      const { runtime } = await boot('kit', [FX], 'send');
      const { session } = runtime;
      const { profile, artifacts } = context;
      await pageTwo(runtime);
      await setAmount(runtime, profile, 'ENC A', 0, 40);
      await saveKitToSlotOne(runtime);
      await selectTrack(runtime, 2);
      await pageTwo(runtime);
      await setAmount(runtime, profile, 'ENC A', 1, 100);
      await runtime.ui.wait({ ms: 2600, why: SETTLE });
      // the list reads kit files with the stock loader (DN2; DT2 shows names only) and assigns none: the live kit keeps its amounts
      await kitMenu(runtime, 0);
      await runtime.ui.tap('YES', { until: { stack: (now, before) => now[0]?.view !== before[0]?.view, what: 'the Load Kit list' } });
      await kitSlotOne(runtime);
      await closeToMain(runtime);
      expect((await amounts(runtime)).slice(0, 2), 'the list leaves the amounts').toEqual([40, 100]);
      await selectTrack(runtime, 1);
      expect(await amountShown(session, profile, 0)).toBe(40);
      await selectTrack(runtime, 2);
      await pageTwo(runtime);
      const nload = await word(session, sym('fxp_nload'));
      await kitMenu(runtime, 0);
      await runtime.ui.tap('YES', { until: { ms: 700, why: REDRAW } });
      await kitSlotOne(runtime);
      const seen: [number, number][] = [];
      try {
        await session.client.inputButton(session.key('YES'), true);
        for (let ms = 0; ms < 700; ms += 2) {
          await runtime.ui.wait({ ms: 2, why: SETTLE });
          const value = (await chain(runtime))[0]![FXR.AMT0]!;
          if (!seen.length || seen.at(-1)![1] !== value) seen.push([ms, value]);
          if (ms === 60) await session.client.inputButton(session.key('YES'), false);
        }
      } finally {
        await session.client.inputButton(session.key('YES'), false);
      }
      await runtime.ui.wait({ ms: 500, why: SETTLE });
      expect(await word(session, sym('fxp_nload'))).not.toBe(nload);
      expect(await word(session, sym('DKRT_FX_COUNTS') + FX_COUNTS.restores)).toBeGreaterThan(0);
      // the kit file holds no amount and this card holds no device amount: every track gets 0
      expect(await amountShown(session, profile, 0)).toBe(0);
      expect(await amountShown(session, profile, 1)).toBe(0);
      expect((await amounts(runtime)).slice(0, 2)).toEqual([0, 0]);
      expect(seen.length).toBeGreaterThan(0);
      record(artifacts, 'kit-2ms-amount-observations', seen);
      await selectTrack(runtime, 1);
      await pageTwo(runtime);
      await setAmount(runtime, profile, 'ENC A', 0, 30);
      const firstKit = await word(session, profile.fx.kit_ptr);
      await runtime.ui.tap('PTN', { until: { ms: 800, why: REDRAW } });
      await runtime.ui.tap('TRIG 2', { until: { ms: 300, why: REDRAW } });
      await runtime.ui.wait({ ms: 1500, why: SETTLE });
      expect(await word(session, profile.fx.kit_ptr), 'A02 owns another kit object').not.toBe(firstKit);
      expect(await amountShown(session, profile, 0), 'A02 has its own amounts').toBe(0);
      expect((await amounts(runtime))[0]).toBe(0);
      await runtime.ui.tap('PTN', { until: { ms: 800, why: REDRAW } });
      await runtime.ui.tap('TRIG 1', { until: { ms: 1500, why: REDRAW } });
      expect(await amountShown(session, profile, 0)).toBe(30);
      expect((await amounts(runtime))[0]).toBe(30);
      expect((await settings(runtime, 'kit-after')).entries.get(sendKey), 'a turn writes no setting').toBeUndefined();
    }
  });

  // The kits of empty patterns are written by a plain copy of the firmware, which a hook sees: only the firmware shows where that happens
  test('a kit loaded to all empty patterns gets the start amounts', async () => {
    console.info('track FX leg:', 'load to all empty patterns');
    const { runtime } = await boot('empty', [FX], 'seeded');
    const { session } = runtime;
    const { profile, artifacts } = context;
    await pageTwo(runtime);
    await saveKitToSlotOne(runtime);
    await closeToMain(runtime);
    const kit = () => word(session, profile.fx.kit_ptr);
    const selectPattern = async (n: number) => {
      const before = await kit();
      await runtime.ui.tap('PTN', { until: { stack: stackChanged, what: 'the pattern view' } });
      await runtime.ui.tap(`TRIG ${n}`, { until: { state: kit, done: (now) => now !== before, what: 'another kit' } });
      await closeToMain(runtime);
    };
    await selectPattern(2);
    await pageTwo(runtime);
    await setAmount(runtime, profile, 'ENC A', 0, 50);
    await selectPattern(1);
    // KIT > MANAGE, the first slot, its menu, LOAD TO EMPTY
    await kitMenu(runtime, 2);
    await runtime.ui.tap('YES', { until: { stack: stackChanged, what: 'the kit manager' } });
    await kitSlotOne(runtime);
    const panel = guestPanelCursor(runtime);
    for (const [key, row] of [['RIGHT', 0], ['DOWN', 1], ['DOWN', 2], ['DOWN', 3]] as const)
      await runtime.ui.tap(key, {
        until: { state: panel.selected, done: (at) => at === row, what: `the slot menu is on row ${row}` },
      });
    await runtime.ui.tap('YES', { until: { stack: stackChanged, what: 'the question' } });
    await shot(session, artifacts, 'load-to-empty');
    // the job copies the file's kit into the kit of each empty pattern, A02's (the next object) among them
    const a02 = (await kit()) + (session.options.device === 'dn2' ? 0x5d71 : 0x5574);
    const a02Amount = () => halfword(session, a02 + profile.fx.sound_off + 0x14 + 2 * profile.fx.send_indices[0]!);
    await runtime.ui.tap('YES', {
      until: { state: a02Amount, done: (raw) => raw === SEEDED << 8, what: 'the kit of A02 is loaded and has the start amount' },
    });
    await closeToMain(runtime);
    await selectPattern(2);
    await expect
      .poll(() => amountShown(session, profile, 0), { message: 'the copied kit gets the start amounts' })
      .toBe(SEEDED);
  });

  test('project save controls stay ordered: base, none, amount, send', async () => {
    for (const turn of ['base', 'none', 'amount', 'send'] as const) {
      // Project save controls stay ordered: base, none, amount, send.
      console.info('track FX leg:', `project save control: ${turn}`);
      {
        const { runtime } = await boot(`lock-${turn}`, [FX], 'send');
        const { session } = runtime;
        const { artifacts, profile } = context;
        await runtime.ui.tap('NO', { until: { ms: 300, why: REDRAW } });
        if (turn === 'send' || turn === 'amount') await pageTwo(runtime);
        await shot(session, artifacts, `lock-${turn}-page`);
        const held = turn === 'none' || turn === 'send';
        let cc: { hex: string };
        try {
          if (held) {
            await runtime.ui.tap('RECORD', { until: { ms: 200, why: REDRAW } });
            await runtime.ui.tap('TRIG 1', { until: { ms: 200, why: REDRAW } });
            await session.client.inputButton(session.key('TRIG 1'), true);
            await runtime.ui.wait({ ms: 100, why: SETTLE });
          }
          await rpc(session, 'midi.out');
          if (turn === 'amount') await setAmount(runtime, profile, 'ENC A', 0, 40);
          else if (turn === 'send') {
            await session.client.inputTurn(encoder('ENC A'), 11);
            await runtime.ui.wait({ ms: 10, why: SETTLE });
          }
          await runtime.ui.wait({ ms: 300, why: SETTLE });
          await shot(session, artifacts, `lock-${turn}-turned`);
          cc = await rpc<{ hex: string }>(session, 'midi.out');
        } finally {
          if (held) await session.client.inputButton(session.key('TRIG 1'), false);
        }
        if (held) {
          await runtime.ui.wait({ ms: 300, why: SETTLE });
          await runtime.ui.tap('RECORD', { until: { ms: 300, why: REDRAW } });
        }
        const shown = await amountShown(session, profile, 0);
        await savePanelProject(runtime);
        const overlay = path.join(artifacts, `lock-${turn}.overlay.bin`);
        await rpc(session, 'card.overlay', { path: overlay });
        locks.set(turn, { overlay, cc: cc!.hex, shown });
        record(artifacts, `lock-${turn}-result`, { overlay, cc: cc!.hex, shown });
        if (turn === 'send') {
          const result = lockCheck(device, context.baseline('send').cardImage, {
            base: locks.get('base')!.overlay,
            none: locks.get('none')!.overlay,
            amount: locks.get('amount')!.overlay,
            send: locks.get('send')!.overlay,
          });
          record(artifacts, 'lock-project-byte-oracles', result);
          expect(result.trig_changed_bytes, 'panel script records a trig: method control').toBeGreaterThan(0);
          // The legacy script could not produce a stock-knob lock control. Preserve
          // its bounded claim: same pattern bytes, supported by the class flag above.
          expect(result.send_changed_bytes, 'held send turn saves no lock bytes').toBe(0);
          expect(locks.get('amount')!.shown).toBe(40);
          expect(
            (result.amount_diff.differBytes.kit ?? 0) + (result.amount_diff.differBytes.pool ?? 0),
            'amount saves no kit or Sound record bytes',
          ).toBe(0);
          expect(locks.get('send')!.cc, 'send knob emits no MIDI CC').toBe('');
        }
      }
    }
  });
});
