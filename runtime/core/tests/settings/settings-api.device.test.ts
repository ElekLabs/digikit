import type { DkSession } from '@digi/dk-session';
import { describe, expect, test } from 'vitest';
import { createModuleClient, decodeDescriptor, settingValueCodec, type ModuleFileClient } from '@digi/module-ui';
import { createDeviceModuleChannel } from '../../../../packages/workbench-core/src/module-ui/device-module-channel.ts';
import { deviceQueryChannel } from '../../../../packages/workbench-core/src/module-ui/device-queries.ts';
import { deviceSettingsChannel } from '../../../../packages/workbench-core/src/module-ui/device-settings.ts';
import { SettingsA } from '../../../../tests/fixtures/modules/settings-a/workbench/gen/settings_a_pb.js';
import { bootInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { cardRig } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { cardStore } from '@digi/regression/runtime/device-data.ts';
import { SETTLE } from '@digi/regression/runtime/panel-waits.ts';
import { DEVICES, FIRMWARE } from '@digi/regression/runtime/devices.ts';
import {
  decodeSettings,
  E_SET_NOKEY,
  settingsMap,
  settingsRecord,
} from '@digi/regression/runtime/project-kit.ts';
import { RING_SYMBOLS } from '@digi/regression/runtime/runtime-menu.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({ modules: ['test/settings-a', 'test/settings-b'], plusdrive: true });

/**
 * The module settings API (api 1.9, <dk/platform/settings.h>). The fixtures test/settings-a and test/settings-b are one source: a service command queues a put, get
 * or remove request, `tick` runs it in the UI task, and `init` reads the key "boot". Keys are stored as `<module name>/<key>`.
 *
 * The key rules, the record per module and the range check of a typed value are host tests (`settings.rs` tests, `dkrt_sdk::settings`, `package/module_ui/tests.rs` with the shared
 * vectors); what the device shows is that `init` of a module sees the stored value on a real boot and that the module UI session reaches the settings on the real USB.
 */

const A = 'test/settings-a';
const B = 'test/settings-b';
const CMD = { [A]: 0x38, [B]: 0x3a };
const PUT = 1;
const GET = 2;
const DELAY_MS = 2000; // the runtime writes the record this long after the last change
const unused = async (): Promise<never> => {
  throw new Error('this test uses no module files');
};
const noFiles: ModuleFileClient = { list: unused, read: unused, send: unused, remove: unused };
const text = (s: string) => Buffer.from(s);
const hex = (s: string) => text(s).toString('hex');

for (const device of DEVICES) {
  describe(`${device.toUpperCase()} ${FIRMWARE[device]} module settings API`, () => {
    const s = cardStore(device);
    const kit = cardRig(device, 'settings-api', {
      dsp: 'zero',
      roots: RT,
      symbols: ['DKRT_MAILBOX', 'DKRT_CARD', ...RING_SYMBOLS],
      initial: () => ({ selection: [] }),
      storeExtra: [s.setA, s.setB],
    });
    const spec = { modules: ['test/settings-a', 'test/settings-b'], selection: ['test/settings-a', 'test/settings-b'].map((id) => kit.mod(id).name) };

    /** One request of a fixture module: queued by the service command, run by `tick`, then read back. */
    async function call(
      rt: TestRuntime,
      module: typeof A | typeof B,
      op: number,
      key: string,
      value = Buffer.alloc(0),
    ) {
      const usb = <T>(run: (dk: DkSession) => Promise<T>) => kit.usb(rt, run);
      const body = Buffer.concat([Buffer.from([op, key.length]), text(key), value]);
      expect((await usb((dk) => dk.request(CMD[module], body))).status, 'the request is queued').toBe(0);
      // tick runs about 120 times a second; right after a boot the first passes can take longer, so the answer is asked again (emulated time) until the request ran
      let b = Buffer.alloc(0);
      for (let tries = 0; tries < 10; tries++) {
        await rt.ui.wait({ ms: 200, why: SETTLE });
        b = Buffer.from((await usb((dk) => dk.request(CMD[module] + 1))).body);
        if (b[0] === 0) break;
      }
      expect(b[0], 'tick ran the request').toBe(0);
      const rc = b.readInt32BE(1);
      return { rc, initRc: b.readInt32BE(5), init: b.subarray(9, 25), val: b.subarray(25, 25 + Math.max(rc, 0)) };
    }
    const record = async (rt: TestRuntime) =>
      settingsMap(decodeSettings((await kit.usb(rt, settingsRecord)).raw));

    test('a value put through the API is on the card after a restart and is read in init', async () => {
      const rt = await kit.load('persist', spec);
      expect((await bootInfo(rt.session, kit.plan)).results, 'both modules load').toEqual([0, 0]);
      const first = await call(rt, A, GET, 'boot');
      expect([first.initRc, first.rc], 'nothing is saved yet: init and get answer E_SET_NOKEY').toEqual([
        E_SET_NOKEY,
        E_SET_NOKEY,
      ]);
      expect((await call(rt, A, PUT, 'boot', text('xyz'))).rc, 'put').toBe(0);
      expect((await call(rt, A, GET, 'boot')).val, 'get gives the value back').toEqual(text('xyz'));
      expect(await record(rt), 'the stored key has the module name in front').toEqual({ [`${A}/boot`]: hex('xyz') });
      await rt.ui.wait({ ms: DELAY_MS + 500, why: SETTLE });
      const reboot = await kit.restart(rt);
      const again = await call(reboot, A, GET, 'boot');
      expect(again.initRc, 'init read 3 bytes').toBe(3);
      expect(again.init.subarray(0, 3), 'the value of the earlier boot').toEqual(text('xyz'));
      expect(await record(reboot), 'the record is as it was').toEqual({ [`${A}/boot`]: hex('xyz') });
      kit.allowStoreWrites(await kit.storeWrites());
    });

    /** BootAtInit of settings-a through the module UI session: the handler runs on the UI task in the module's own code. */
    const bootAtInit = (rt: TestRuntime) =>
      kit.usb(rt, async (dk) => {
        const mod = (await dk.modules()).find((m) => m.name === A);
        const channel = createDeviceModuleChannel({
          settings: deviceSettingsChannel(A),
          queries: deviceQueryChannel(async () => dk.moduleQueries(mod!.index, mod!.uiInstance!, () => true)),
          files: noFiles,
        });
        return createModuleClient(channel).service(SettingsA).bootAtInit({});
      });

    test('the BootAtInit query answers the boot value init read: unset on the first boot, the saved value after a restart', async () => {
      const rt = await kit.load('boot-query', spec);
      expect((await bootInfo(rt.session, kit.plan)).results, 'both modules load').toEqual([0, 0]);
      expect(await bootAtInit(rt), 'nothing was saved when init read it').toMatchObject({
        ok: true,
        value: { present: false, value: '' },
      });
      expect((await call(rt, A, PUT, 'boot', text('xyz'))).rc, 'put').toBe(0);
      await rt.ui.wait({ ms: DELAY_MS + 500, why: SETTLE });
      const reboot = await kit.restart(rt);
      expect(await bootAtInit(reboot), 'init of the new boot read the saved value').toMatchObject({
        ok: true,
        value: { present: true, value: 'xyz' },
      });
      kit.allowStoreWrites(await kit.storeWrites());
    });

    test('a typed integer put through the module UI session is accepted and read back', async () => {
      const rt = await kit.load('typed', spec);
      expect((await bootInfo(rt.session, kit.plan)).results, 'both modules load').toEqual([0, 0]);
      // the endpoint lives only inside one USB session, so the whole exchange runs in it
      const r = await kit.usb(rt, async (dk) => {
        const mod = (await dk.modules()).find((m) => m.name === A);
        const ui = dk.moduleSettings(mod!.index, mod!.uiInstance!, () => true);
        const schema = decodeDescriptor(await ui.describe());
        const field = schema.settings.findIndex((x) => x.id === 'gain');
        const setting = schema.settings[field]!;
        const before = await ui.get(field);
        // gain has two decimals: the display value 0.75 is the stored i32 75, big endian
        const stored = settingValueCodec.encode(setting, 0.75);
        const put = await ui.put(field, stored, before.revision);
        const got = await ui.get(field);
        return { uiInstance: mod?.uiInstance, field, stored, before, put, got };
      });
      expect(r.uiInstance, 'settings-a registered its public settings').toBeTruthy();
      expect(r.field, 'the descriptor lists gain').toBeGreaterThanOrEqual(0);
      expect([...r.stored], 'stored i32 BE').toEqual([0, 0, 0, 75]);
      expect(r.put.revision, 'the put makes a new revision').not.toBe(r.before.revision);
      expect([...(r.got.value ?? [])], 'get returns the stored value').toEqual([0, 0, 0, 75]);
      expect(r.got.revision, 'get returns the new revision').toBe(r.put.revision);
      await rt.ui.wait({ ms: DELAY_MS + 500, why: SETTLE });
      kit.allowStoreWrites(await kit.storeWrites());
    });
  });
}
