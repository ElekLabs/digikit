import path from 'node:path';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect } from 'vitest';
import type { PatchedSession } from '@digi/test-support/device/test-runtime';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardPortFile } from '@digi/regression/runtime/service-files.ts';
import { SYSTEM_PACKAGE_STORE_PATH } from '@digi/regression/runtime/system-package.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { cliInstall, transferCommand } from '@digi/regression/runtime/transfer-cli.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  modules: ['digikit/debug', 'test/sine', 'core/services/machines'],
  sources: [
    'tools/devtools/wb.mjs',
    'tools/devtools/wb_transfer.mjs',
    'packages/devices/src/node.ts',
    'packages/devices/src/parse.ts',
    'packages/workbench-core/src/modules/dktransfer.ts',
    'packages/workbench-core/src/node/node-host.ts',
    'packages/workbench-core/src/node/stock-image.ts',
  ],
  incidental: [
    {
      module: 'digikit/debug',
      reason:
        'loaded for its debug service (log and panel hooks the test uses); its own behaviour is not asserted here',
    },
    {
      module: 'core/services/machines',
      reason: 'loaded as the machine host the fixtures need; the machines service is not exercised here',
    },
  ],
});

/** `wb transfer` upload (with services), persistence and the selected-but-missing module boot. The folder mirror and `card.sync` are the controller contract's (packages/emulator/tests/daemon/card-mirror.device.test.ts). */
async function expectTransferLive({ session, dk }: PatchedSession): Promise<void> {
  const artifacts = liveArtifacts(session, 'transfer-live');
  const device = session.options.device as 'dt2' | 'dn2';
  const modulePath = moduleStorePath(device, 'test/sine');
  // the debug module is installed next to it: the log of the last boot is read at the end
  const debugPath = moduleStorePath(device, DEBUG_MODULE);

  await expectRuntimeReady(session);
  const epoch = (await session.status()).epoch;
  if (typeof epoch !== 'number') throw new Error('daemon status must report a numeric epoch');
  await cliInstall(session, 'test/sine', artifacts, [DEBUG_MODULE]);
  expect((await session.status()).epoch, 'CLI RESTART boots another epoch').toBeGreaterThan(epoch);
  const entries = await dk.list();
  record(artifacts, 'installed-store', entries);
  const modulePaths = (files: { path: string }[]) => files.map((f) => f.path).filter((p) => !p.endsWith('.dks') && !p.endsWith('.dkport')).toSorted();
  expect(modulePaths(entries), 'upload survives the soft reset').toEqual([debugPath, modulePath, SYSTEM_PACKAGE_STORE_PATH].toSorted());
  // the services the modules need went on the card with them
  const services = entries.map((e) => e.path).filter((p) => p.startsWith('services/') && p.endsWith('.dks'));
  expect(services, 'the needed services are in the store listing').not.toEqual([]);
  expect(entries.map((e) => e.path).filter((p) => p.endsWith('.dkport')), 'with the port file of the firmware').toEqual([cardPortFile(device).name]);

  const deleted = await transferCommand(session, ['delete', modulePath], path.join(artifacts, 'delete.log'));
  expect(
    deleted.some((event) => event.event === 'delete'),
    'CLI reports deletion',
  ).toBe(true);
  const emptyStore = await dk.list();
  record(artifacts, 'deleted-store', emptyStore);
  expect(modulePaths(emptyStore), 'CLI delete removes the module and leaves the debug module and the package').toEqual([debugPath, SYSTEM_PACKAGE_STORE_PATH].toSorted());
  // DELETE keeps the selection. Exactly one more protocol restart preserves the original
  // boot-loop history: another early restart could enter safe mode instead of trying the path.
  await transferCommand(session, ['restart'], path.join(artifacts, 'restart.log'));
  const events = await dk.readLog();
  record(artifacts, 'missing-module-boot', events);
  expect(
    events.some((event) => event.kind === LOG_KIND.MOD_LOAD && event.args[1] === 0xffffffff),
    'selected missing path logs MOD_LOAD E_NOT_FOUND; see missing-module-boot.json',
  ).toBe(true);
  expect(
    events.some((event) => event.kind === LOG_KIND.UI_FIRST),
    'boot reaches UI_FIRST after the missing module',
  ).toBe(true);
  const modules = await dk.modules();
  record(artifacts, 'missing-module-loaded', modules);
  expect(
    modules.map((module) => module.name).filter((name) => name === 'test/sine' || name === DEBUG_MODULE),
    'boot skips the missing selected module',
  ).toEqual([DEBUG_MODULE]);
}

runtimeTests('CLI transfer survives restart and skips a deleted selection', expectTransferLive);
