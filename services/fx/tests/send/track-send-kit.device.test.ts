import path from 'node:path';
import { savePanelProject } from '@digi/regression/runtime/project-menus.ts';
import { encoder, word } from '@digi/test-support';
import { expect, test } from 'vitest';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { REDRAW, SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { FX_COUNTS } from '@digi/regression/runtime/fx-pages-ui.ts';
import { FX } from '@digi/regression/runtime/fixtures.ts';
import { shot } from '@digi/regression/runtime/fx-session.ts';
import { amountShown, kitMenu, kitSlotOne, selectTrack, setAmount } from '@digi/regression/runtime/fx-track-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { lockCheck } from '@digi/regression/runtime/project-kit.ts';
import { sendKey, trackRouteSuite } from './track-send-support.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'send cells of the Sound array, track DSP amounts and project saves written into firmware memory, and the stock FX pixels and PCM (the host cannot reach those raw addresses; route flags, the send limit and the saved send value are host-tested: services/fx/tests/builder.rs, table.rs, src/sends/tests.rs; the gain law is on the rig)',
  modules: ['test/dyn-fx-gain-both', 'core/services/fx'],
  aliases: { 'test/dyn-fx-gain-both-2': 'test/dyn-fx-gain-both', 'test/dyn-fx-gain-both-3': 'test/dyn-fx-gain-both' },
  sources: ['tools/patchkit/hook_ab.py'],
  plusdrive: true,
});

// Track FX send page (setup: track-send-support.ts), kit and lock legs: kit loading keeps the amounts and the project save controls stay ordered. What the host proves is listed in track-send-pcm.device.test.ts.

trackRouteSuite('route-kit', { machines: [], initial: 'send', presets: ['send'], base: false, dsp: 'link' }, (t) => {
  const { device, context, locks, sym, chain, amounts, settings, pageTwo } = t;
  const boot = t.booter('send');
  test('kit loading never zeros amounts and another pattern receives the same settings', async () => {
    // kit loading never zeros amounts and another pattern receives the same settings
    console.info('track FX leg:', 'kit loading never zeros amounts and another pattern receives the same settings');
    {
      const { runtime } = await boot('kit', [FX], 'send');
      const { session } = runtime;
      const { profile, artifacts } = context;
      await pageTwo(runtime);
      await setAmount(runtime, profile, 'ENC A', 0, 40);
      await kitMenu(runtime, 1);
      await runtime.ui.tap('YES', { until: { ms: 600, why: REDRAW } });
      await kitSlotOne(runtime);
      await shot(session, artifacts, 'kit-save-slot');
      await runtime.ui.tap('YES', { until: { ms: 600, why: REDRAW } });
      await runtime.ui.tap('YES', { until: { ms: 1500, why: REDRAW } });
      await shot(session, artifacts, 'kit-saved');
      await runtime.ui.wait({ ms: 500, why: SETTLE });
      await selectTrack(runtime, 2);
      await pageTwo(runtime);
      await setAmount(runtime, profile, 'ENC A', 1, 100);
      await runtime.ui.wait({ ms: 2600, why: SETTLE });
      const nload = await word(session, sym('fxp_nload'));
      await kitMenu(runtime, 0);
      await runtime.ui.tap('YES', { until: { ms: 700, why: REDRAW } });
      await kitSlotOne(runtime);
      const seen: [number, number][] = [];
      try {
        await session.client.inputButton(session.key('YES'), true);
        for (let ms = 0; ms < 700; ms += 2) {
          await runtime.ui.wait({ ms: 2, why: SETTLE });
          const value = (await chain(runtime))[0]![19]!;
          if (!seen.length || seen.at(-1)![1] !== value) seen.push([ms, value]);
          if (ms === 60) await session.client.inputButton(session.key('YES'), false);
        }
      } finally {
        await session.client.inputButton(session.key('YES'), false);
      }
      await runtime.ui.wait({ ms: 500, why: SETTLE });
      expect(await word(session, sym('fxp_nload'))).not.toBe(nload);
      expect(await word(session, sym('DKRT_FX_COUNTS') + FX_COUNTS.restores)).toBeGreaterThan(0);
      expect(await amountShown(session, profile, 0)).toBe(40);
      expect(await amountShown(session, profile, 1)).toBe(100);
      expect(seen.length).toBeGreaterThan(0);
      expect(seen.every(([, value]) => value === seen[0]![1])).toBe(true);
      expect(seen[0]![1] & 0xffff).toBe((100 << 8) | 40);
      record(artifacts, 'kit-2ms-amount-observations', seen);
      const firstKit = await word(session, profile.fx.kit_ptr);
      await runtime.ui.tap('PTN', { until: { ms: 800, why: REDRAW } });
      await runtime.ui.tap('TRIG 2', { until: { ms: 300, why: REDRAW } });
      await runtime.ui.wait({ ms: 1500, why: SETTLE });
      expect(await word(session, profile.fx.kit_ptr), 'A02 owns another kit object').not.toBe(firstKit);
      expect(await amountShown(session, profile, 0)).toBe(40);
      expect(await amountShown(session, profile, 1)).toBe(100);
      expect((await amounts(runtime)).slice(0, 2)).toEqual([40, 100]);
      await runtime.ui.tap('PTN', { until: { ms: 800, why: REDRAW } });
      await runtime.ui.tap('TRIG 1', { until: { ms: 1500, why: REDRAW } });
      expect(await amountShown(session, profile, 0)).toBe(40);
      expect(await amountShown(session, profile, 1)).toBe(100);
      await runtime.ui.wait({ ms: 2600, why: SETTLE });
      expect((await settings(runtime, 'kit-after')).entries.get(sendKey)?.slice(0, 4)).toBe('2864');
    }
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
