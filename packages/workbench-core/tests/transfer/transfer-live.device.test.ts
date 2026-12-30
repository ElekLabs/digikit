import path from 'node:path';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/test-support/device/test-runtime';
import { liveArtifacts, record } from '@digi/regression/runtime/artifacts.ts';
import { cardPortFile } from '@digi/regression/runtime/service-files.ts';
import { SYSTEM_PACKAGE_STORE_PATH } from '@digi/regression/runtime/system-package.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { cliInstall, transferCommand } from '@digi/regression/runtime/transfer-cli.ts';

/** `wb transfer` upload (with services), persistence, delete and restart. The folder mirror and `card.sync` are the controller contract's (packages/emulator/tests/daemon/card-mirror.device.test.ts). */
async function expectTransferLive({ session, dk, listen }: TestRuntime): Promise<void> {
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
  const modulePaths = (files: { path: string }[]) =>
    files
      .map((f) => f.path)
      .filter((p) => !p.endsWith('.dks') && !p.endsWith('.dkport'))
      .toSorted();
  expect(modulePaths(entries), 'upload survives the soft reset').toEqual(
    [debugPath, modulePath, SYSTEM_PACKAGE_STORE_PATH].toSorted(),
  );
  // the services the modules need went on the card with them
  const services = entries.map((e) => e.path).filter((p) => p.startsWith('services/') && p.endsWith('.dks'));
  expect(services, 'the needed services are in the store listing').not.toEqual([]);
  expect(
    entries.map((e) => e.path).filter((p) => p.endsWith('.dkport')),
    'with the port file of the firmware',
  ).toEqual([cardPortFile(device).name]);

  const deleted = await transferCommand(session, ['delete', modulePath], path.join(artifacts, 'delete.log'));
  expect(
    deleted.some((event) => event.event === 'delete'),
    'CLI reports deletion',
  ).toBe(true);
  const emptyStore = await dk.list();
  record(artifacts, 'deleted-store', emptyStore);
  expect(modulePaths(emptyStore), 'CLI delete removes the module and leaves the debug module and the package').toEqual(
    [debugPath, SYSTEM_PACKAGE_STORE_PATH].toSorted(),
  );
  // DELETE keeps the selection, so the next boot names a module that is gone: the runtime logs that load and goes on (runtime/core/src/rs/src/package/loader/tests/manager_assembly_tests.rs,
  // a_selected_file_that_is_not_on_the_card_is_reported_and_the_rest_of_the_selection_loads; the boot on the firmware: runtime/core/tests/boot/module-selection.device.test.ts).
  // Exactly one more protocol restart preserves the original boot-loop history: another early restart could enter safe mode instead of trying the path.
  const before = (await session.status()).epoch as number;
  await transferCommand(session, ['restart'], path.join(artifacts, 'restart.log'), {
    // the firmware logs the failed load of the deleted selection
    expectLog: ['MOD_LOAD'],
  });
  // the restart command ends on the INFO boot report of the new boot, which the MIDI task answers before the UI loop runs: wait for the log event itself
  await (await listen({ fromBoot: true })).untilUiFirst();
  expect((await session.status()).epoch, 'CLI restart ends on the new boot').toBeGreaterThan(before);
}

runtimeTests('CLI transfer installs, deletes and restarts', expectTransferLive);
