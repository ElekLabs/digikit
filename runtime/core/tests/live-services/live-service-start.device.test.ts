import fs from 'node:fs';
import { expect } from 'vitest';
import { poolOf } from '@digi/dk-session';
import { cardPortFile, servicePath } from '@digi/regression/runtime/service-files.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';

/**
 * A live load that starts a service (docs/plans/extension-model.md, live load): the card holds `services/machines.dks` and its port file, but the boot selection is the debug
 * module alone, so the machines service is not up. `LOAD` of the machine `test/sine` (it has a DSP section and its owner is the startable machines service) ends with result 0,
 * the module is in MODULES and the machine row exists (`machines.types` is the machines service's pool, so a row there says the service came up and its rows reached the firmware).
 * The same load used to end in a refusal (the DSP check saw no owner) and, once past it, left the service half up (no `services_up`).
 *
 * Firmware fact: the DSP part and the service's rows reach the SHARC and the firmware's tables on a live start. The check and the bring-up order are host and assembly tests.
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

    expect(await dk.loadAndWait(path), 'the load ended with the module in').toEqual({ result: 0, unloaded: false });
    expect((await dk.modules()).map((m) => m.name), 'the module is loaded').toContain('test/sine');
    const after = await dk.capacity();
    expect(poolOf(after, 'machines.types')?.used, 'the machine row of the module exists: the machines service is up').toBeGreaterThan(0);
    await session.expectNoFault('live load that starts a service');
  },
  { dsp: 'sharc' },
);
