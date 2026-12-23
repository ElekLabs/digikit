import path from 'node:path';
import { describe, expect, test } from 'vitest';
import { withWaitApi } from '@digi/regression/wait-api.ts';
import { type TestRuntime } from '@digi/test-support/device/test-runtime';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { REDRAW } from '@digi/regression/runtime/panel-waits.ts';
import { GAIN, SEND } from '@digi/regression/runtime/fixtures.ts';
import { SEND3, SENDONLY, withRouteFxSession } from '@digi/regression/runtime/fx-route-live.ts';
import { inspectFxBoot } from '@digi/regression/runtime/fx-session.ts';
import { listLine, MASTER, routingUi, SEND_ROUTE } from '@digi/regression/runtime/fx-routing-ui.ts';
import { record } from '@digi/regression/runtime/artifacts.ts';
import { patchkitTools } from '@digi/regression/runtime/patchkit-tools.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import { expectRuntimeUi } from '@digi/regression/runtime/ready.ts';
import { emulatorDk } from '@digi/regression/runtime/waits.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    'the FX ROUTING row in the stock SETTINGS list, an effect moved to the send bus without a restart, the persisted route on the card and the restarted FX pages',
  dsp: 'link',
  modules: ['test/dyn-fx-gain', 'test/dyn-fx-gain-send', 'test/dyn-fx-gain-sendonly', 'core/services/fx'],
  aliases: { 'test/dyn-fx-gain-send-3': 'test/dyn-fx-gain-send' },
  plusdrive: true,
});

const routeKey = `fx/route/${SEND}`;

/** Native store reader observes the card after guest writes; no settings encoding in this test. */
async function storedRoute(runtime: TestRuntime, artifacts: string, tag: string) {
  const base = runtime.session.cardPath;
  if (!base) throw new Error('route persistence needs the loaded base card');
  const overlay = path.join(artifacts, `${tag}.overlay.bin`);
  await rpc(runtime.session, 'card.overlay', { path: overlay });
  const dumped = await patchkitTools(
    ['store', 'dump', base, '--device', runtime.session.options.device, '--overlay', overlay, '--json'],
    { timeout: 30_000 },
  );
  const dump = JSON.parse(dumped.stdout) as {
    settings: { active: 'A' | 'B' | null; copies: { entries: { key: string; value: string }[] }[] };
  };
  record(artifacts, `${tag}-store`, dump);
  expect(dump.settings.active).not.toBeNull();
  return dump.settings.copies[dump.settings.active === 'A' ? 0 : 1]!.entries.find((entry) => entry.key === routeKey)
    ?.value;
}

// The route gain maths (dry, send and master levels after a pick) is proven on the SHARC rig (runtime/platform/fx/tests/fx-send.rig.test.ts; the
// master 0.5 x dry in tests/fixtures/modules/dyn-fx-gain/tests/rig/gain.toml). This file asserts what the ColdFire and the firmware show (the route
// words, the lists, the store, the pages) on the link responder.
for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} FX route persistence, rows`, () => {
    const context = withRouteFxSession(device, 'FX routes dry/apply/back rows', {
      image: 'routes',
      modules: [GAIN, SEND, SENDONLY, SEND3],
      initial: 'dry',
      presets: {
        dry: { selection: [] },
        apply: { selection: ['modules/m1.dkm'] },
        back: { selection: ['modules/m1.dkm'], settings: [[routeKey, '00']] },
      },
      // no PCM here: the route words and pages are the evidence, all ColdFire state (`dsp: 'link'`)
      dsp: 'link',
      requireAudible: false,
    });

    test(
      'a pick in FX ROUTING persists both route directions and a restart boots into the matching FX pages',
      async () => {
      const { fixture, plan, artifacts, slots } = context;
      const inspect = async (runtime: TestRuntime, tag: string, effect: boolean, afterEpoch?: number) => {
        const state = await inspectFxBoot(runtime, plan, effect ? [SEND] : [], artifacts, tag, undefined, {
          afterEpoch,
        });
        return state;
      };
      const expectRoute = async (runtime: TestRuntime, send: boolean) => {
        const ui = routingUi(runtime, plan, artifacts, slots);
        expect(await ui.routes(1)).toEqual([send ? 1 : 0]);
        expect(await ui.countCell()).toBe(send ? 2 : 0);
        expect((await ui.sendUsed())!.used).toBe(send ? 1 : 0);
      };
      const pages = async (runtime: TestRuntime, tag: string, send: boolean) => {
        const ui = routingUi(runtime, plan, artifacts, slots);
        await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
        const first = await ui.shot(`${tag}-fx1`);
        await runtime.ui.tap('FX', { until: { ms: 400, why: REDRAW } });
        const second = await ui.shot(`${tag}-fx2`);
        if (send) expect(second).not.toBe(first);
      };
      const apply = async (runtime: TestRuntime, tag: 'apply' | 'back', send: boolean) => {
        const { session } = runtime;
        const ui = routingUi(runtime, plan, artifacts, slots);
        // the pick: the effect leaves the route it runs on for the other one, at once (a reload of its module, no restart)
        const list = await ui.open();
        const choice = await ui.pickEffect(0, SEND);
        expect(list.items).toEqual([listLine(SEND, send ? MASTER : SEND_ROUTE)]);
        await ui.shot(`${tag}-list`);
        expect(choice.items).toEqual(['SEND', 'MASTER']);
        await ui.shot(`${tag}-choice`);
        const before = await ui.epoch();
        await ui.pickRoute(send ? 0 : 1);
        await ui.waitRoutes(1, [send ? SEND_ROUTE : MASTER]);
        const job = await ui.job();
        expect(job).toMatchObject({ phase: 2, result: 0, op: 3 });
        expect(await ui.epoch(), 'the pick restarts nothing').toBe(before);
        await ui.leave();
        await ui.shot(`${tag}-picked`);
        await context.evidence(runtime, `${tag}-before-restart`);
        session.client.drainEvents();
        await rpc(session, 'run.mode', { mode: 'free' });
        await runtime.dk.restart();
        runtime.dk.cancelPending();
        const dk = emulatorDk(session);
        const reboot = withWaitApi({ session, dk, close: runtime.close });
        try {
          await expectRuntimeUi(session, plan, artifacts, { afterEpoch: before });
          await session.client.guardSet(context.baseline(tag).guard);
          await inspect(reboot, `${tag}-restarted`, true, before);
          await expectRoute(reboot, send);
          expect(await storedRoute(reboot, artifacts, tag)).toBe(send ? 'send' : 'master');
          await pages(reboot, `${tag}-after`, send);
          await context.evidence(reboot, `${tag}-after-restart`);
          // the list shows the route the settings gave the restarted boot
          const afterUi = routingUi(reboot, plan, artifacts, slots);
          expect((await afterUi.open()).items).toEqual([listLine(SEND, send ? SEND_ROUTE : MASTER)]);
          await afterUi.leave();
        } finally {
          dk.cancelPending();
        }
      };

      const dryRuntime = fixture.runtime;
      await inspect(dryRuntime, 'dry-boot', false);
      await context.evidence(dryRuntime, 'dry');
      const sendRuntime = await fixture.reload(context.baseline('apply'));
      await inspect(sendRuntime, 'apply-boot', true);
      await expectRoute(sendRuntime, true);
      await pages(sendRuntime, 'apply-before', true);
      await apply(sendRuntime, 'apply', false);
      // Independent clean baseline: two quick retained restarts would trigger unstable-boot safe mode.
      const masterRuntime = await fixture.reload(context.baseline('back'));
      await inspect(masterRuntime, 'back-boot', true);
      await expectRoute(masterRuntime, false);
      await apply(masterRuntime, 'back', true);
    });
  });
}
