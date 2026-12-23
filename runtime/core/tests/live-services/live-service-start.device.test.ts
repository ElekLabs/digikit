import fs from 'node:fs';
import { expect } from 'vitest';
import { poolOf } from '@digi/dk-session';
import { word } from '@digi/test-support';
import { pollEmulated } from '@digi/regression/runtime/waits.ts';
import { portAnchorAddress } from '@digi/regression/runtime/device-data.ts';
import { cardPortFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "a live load with a DSP section starts a service that was not selected at boot: the DSP part is sent and acknowledged on the code channel (the link responder answers, no DSP code runs) and the service rows reach the firmware's tables; the check, the service bring-up order and the refusal detail are host and assembly tests (live.rs, live_dsp_owner.rs)",
  dsp: 'link',
  modules: ['digikit/debug', 'test/sine', 'core/services/machines'],
  patchSets: ['device'],
  incidental: [
    { module: 'digikit/debug', reason: 'the only module selected at boot; its log gives the boot-ready event' },
  ],
  plusdrive: true,
});

/** The waiter word of the BgWorker's job loop, from its object (the semaphore is at object + 0x14). */
const BGWORKER_WAITER = 0x18;

/**
 * A live load that starts a service (docs/plans/extension-model.md, live load): the card holds `services/machines.dks` and its port file, but the boot selection is the debug
 * module alone, so the machines service is not up. `LOAD` of the machine `test/sine` (it has a DSP section and its owner is the startable machines service) ends with result 0,
 * the module is in MODULES and the machine row exists (`machines.types` is the machines service's pool, so a row there says the service came up and its rows reached the firmware).
 * The same load used to end in a refusal (the DSP check saw no owner) and, once past it, left the service half up (no `services_up`).
 *
 * Firmware fact: a live start's DSP part is sent over the code channel and acknowledged, and the service's rows reach the firmware's tables. The test reads no DSP state, so it runs on the
 * link responder (`dsp: 'link'`); that the SHARC runs the part is not asserted here. The check and the bring-up order are host and assembly tests.
 */
runtimeTests(
  'a live load of a machine with a DSP part starts the machines service that the boot did not select',
  async ({ session, dk }) => {
    const device = session.options.device;
    await installWithDebug({ session, dk } as Parameters<typeof installWithDebug>[0]);
    const before = await dk.capacity();
    expect(poolOf(before, 'machines.types')?.used ?? 0, 'no machine row before the load: the service is not up').toBe(0);

    // the files the load needs are on the card, not selected: the port file, the service and the module
    const port = cardPortFile(device);
    await dk.put(port.name, fs.readFileSync(port.file));
    const service = fs.readFileSync(moduleArtifact(device, 'core/services/machines'));
    await dk.put(servicePath('machines'), service);
    const bytes = fs.readFileSync(moduleArtifact(device, 'test/sine'));
    const path = moduleStorePath(device, 'test/sine');
    await dk.put(path, bytes);
    expect(await dk.verifyFile(path, bytes), 'the module reads back from the card').toBe(true);

    // the install of a service's firmware hooks is refused (E_BUSY, not retried) while the BgWorker is inside a job: the load starts when it waits at its job loop again, the
    // rule of the installer's gate (a waiter word that holds its own TCB). The boot's project load can still run when the runtime reports ready.
    // This wait fixes a real race that exists on `sharc` too: the boot's project load keeps the BgWorker busy for about 0.6 s of emulated time after ready (measured, finding 190: 602 ms on sharc,
    // 612 ms on link), and a load placed inside that window gets E_BUSY. The gate's refusal itself is covered by `park_tests` (loader/tests/park_tests.rs); no lower-level test of the race.
    const anchor = (name: string) => portAnchorAddress(device, session.options.firmware, name);
    const bgObject = await word(session, anchor('cf.rtos.value.bgworker.cell'));
    expect(bgObject, 'the BgWorker object exists after the boot').not.toBe(0);
    await pollEmulated(session, () => word(session, bgObject + BGWORKER_WAITER), (w) => w === anchor('cf.rtos.value.bgworker.tcb'), {
      emulatedMs: 30_000,
      message: 'the BgWorker waits at its job loop before the load',
    });
    const ended = await dk.loadAndWait(path);
    expect(ended, 'the load ended with the module in').toEqual({ result: 0, unloaded: false });
    expect((await dk.modules()).map((m) => m.name), 'the module is loaded').toContain('test/sine');
    const after = await dk.capacity();
    expect(poolOf(after, 'machines.types')?.used, 'the machine row of the module exists: the machines service is up').toBeGreaterThan(0);
    await session.expectNoFault('live load that starts a service');
  },
  { dsp: 'link' },
);
