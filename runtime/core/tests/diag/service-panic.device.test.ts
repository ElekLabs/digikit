import { decodeFault, readSettingsRecord, settingsValue } from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect } from 'vitest';
import type { TestRuntime } from '@digi/regression/test-runtime.ts';
import { openSafeAbout } from '@digi/regression/runtime/flows/menu.ts';
import { liveArtifacts } from '@digi/regression/runtime/artifacts.ts';
import { installWithDebug } from '@digi/regression/runtime/debug-install.ts';
import { expectRuntimeReady } from '@digi/regression/runtime/ready.ts';
import { runtimeTests } from '@digi/regression/runtime/runtime-tests.ts';
import { readCrashSeen, RING_SYMBOLS } from '@digi/regression/runtime/runtime-menu.ts';
import { prepareRuntimePlan } from '@digi/regression/runtime/runtime-plan.ts';
import { expectNoDebugModule, waitForSafeMode, waitForSafeUi } from './fault-trace-support.ts';

const SAFE_PANIC = 5;

/**
 * A panic in service code: the service files are built with `-Cpanic=immediate-abort`, so a failed bounds check there is the `trap #7` of the abort and not a call of the runtime's panic
 * (`dkc_panic`). The fixture service `test/local-count` indexes out of bounds on the one record that `test/local-count-poison` emits, while the boot applies it. The outcome is
 * that of a panic of the runtime (`expectRuntimePanic` of fault-trace.device.test.ts): the panic record, the crash capture of the next boot and safe mode, and no CPU fault record.
 * Only the firmware shows it: the trap reaches the runtime through the firmware's exception hook.
 */
async function expectServicePanic(runtime: TestRuntime): Promise<void> {
  const { session, dk } = runtime;
  await expectRuntimeReady(session);
  const plan = await prepareRuntimePlan(session, liveArtifacts(session, 'service-panic'), [
    'DKRT_HOST_DIR',
    'DKRT_BOOT',
    ...RING_SYMBOLS,
  ]);
  // the boot that loads the selection panics inside the service, resets and never reaches the debug module's ready event: the install does not finish. A refusal is another
  // failure (both files were not accepted, so there was nothing to panic) and fails the test with its reason.
  const install = await installWithDebug(runtime, 'test/local-count', 'test/local-count-poison').then(
    () => 'installed',
    (e: unknown) => (e instanceof Error ? e.message : String(e)),
  );
  expect(install, 'the install of both files was accepted').not.toMatch(/refused/);
  expect(install, 'the boot with the poison record must not complete normally').not.toBe('installed');
  await waitForSafeMode(runtime);
  await waitForSafeUi(runtime, plan);

  const fault = decodeFault(settingsValue(await readSettingsRecord(dk), 'dk/fault') ?? new Uint8Array());
  expect(fault, 'dk/fault is in the settings record').not.toBeNull();
  expect(fault, 'the panic record, not a CPU fault').toMatchObject({ kind: 'panic', module: 'runtime' });
  // the abort's own address (`trap #7`, an even address in loaded code) is in the record: the panic record of the runtime has none. The loaded range of local-count is not readable
  // from the safe boot (nothing is loaded), so the address is only known to be one.
  expect(fault?.at, 'the PC of the abort').toBeGreaterThan(0);
  expect(fault!.at % 2, 'a trap sits at an even address').toBe(0);

  const log = await expectNoDebugModule(runtime, plan);
  const found = log.filter((e) => e.kind === LOG_KIND.FAULT_FOUND);
  expect(
    found.map((e) => e.args[0]! & 0xff),
    'FAULT_FOUND of kind panic',
  ).toEqual([3]);
  expect(log.filter((e) => e.kind === LOG_KIND.SAFE).map((e) => e.args[0])).toEqual([SAFE_PANIC]);
  expect((await readCrashSeen(session, plan)).panic, 'the boot found a panic record').toBe(1);

  const rows = await openSafeAbout(runtime, plan);
  expect(rows).toEqual(expect.arrayContaining(['SAFE: CPU PANIC', 'FAULT: CPU PANIC', 'IN RUNTIME']));
  for (const row of rows) expect(row.length, row).toBeLessThanOrEqual(22);
}

// no audio, PCM or DSP path: the panic and the safe boot are ColdFire side only
runtimeTests('a panic in a service file gives safe mode and the panic record, as a panic of the runtime does', expectServicePanic, {
  // the abort is a CPU exception: the emulator hands it to the firmware's vector as the device does (by default it halts), and the session's fault is the scenario
  faults: true,
  deliverExceptions: true,
});
