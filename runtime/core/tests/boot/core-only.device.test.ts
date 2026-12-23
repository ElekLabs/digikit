import fs from 'node:fs';
import { bootProgress, fileHashHex } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { expect, test } from 'vitest';
import { currentRecord } from '@digi/regression/runtime/card-record.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { emulatorDk, pollEmulated } from '@digi/regression/runtime/waits.ts';
import { coreFrame, introNow } from '@digi/regression/runtime/intro-frame.ts';
import { SYSTEM_PACKAGE_STORE_PATH, systemPackageFile } from '@digi/regression/runtime/system-package.ts';
import { activateSystemPackage } from '../../../../packages/workbench-core/src/runtime/activate-system-package.ts';
import { deviceNeeds } from '@digi/test-support/device-needs';

export const needs = deviceNeeds({
  firmware:
    "a core-only boot of the real firmware: the reported cause, the core-only frame in place of the intro, the resident store answering, and the counter cleared on the card by an upload of the package or by RETRY, and the firmware's own restart after the Workbench installs the package into the store (the card boots again with the package and the runtime reports module support; a restored boot from before the install would not)",
  sources: [
    'runtime/core/tests/fixtures/safe-counter.bin',
    'runtime/core/tests/fixtures/core-crashes.bin',
    'runtime/core/tests/fixtures/core-missing.bin',
  ],
  plusdrive: true,
});

/**
 * Core-only boots and their recovery on the firmware (the level ladder, the counter rules and RETRY are host tests of `runtime/core`: `level.rs`, `boot.rs`,
 * `package_counter_tests.rs`). What only the device shows: a boot that finds the counter at the threshold or no package reports core-only (`DkrtBootInfo.core_cause`)
 * and draws the core-only frame in place of the stock intro, the resident store and transport answer in that boot, core-only boots do not count (two in a row leave the
 * counter in the selection record where it was), an upload of `digikit/system.dksp` or a RETRY command clears the counter in that record, and the next boot runs the package.
 * The reason and cause codes and the threshold come from the generated ABI (`BOOT_LEVEL`).
 *
 * The counter is cleared by the same core path for an upload and for RETRY, and for a card that crashed as for one without the package: RETRY is run on the crash card
 * (the only one with a counter to clear); the missing-package card shows that nothing is counted and that the Workbench's install recovers it.
 *
 * The install is the Workbench's own `activateSystemPackage` over the emulator's USB session: put and verify the package, the firmware's own restart (a soft reset)
 * and the confirmation of module support (the order of its steps is a workbench-core unit test). The new boot must be a boot of the card as it is now, not the cached core-only one from before the install.
 */
const { SAFE_CORE_ONLY, CORE_CRASHES, CORE_MISSING, CORE_ONLY_AFTER } = BOOT_LEVEL;
const PACKAGE = SYSTEM_PACKAGE_STORE_PATH;
/** Failure bound, in emulated ms, of the new boot (a cold boot of the card with the package runs on the daemon's worker while the old runtime still steps). */
const BOOT_EMULATED_MS = 300_000;

cardRigs('core-only boots and recovery', { uploads: true, roots: RT, symbols: CARD_SYMBOLS }, (h) => {
  type Running = Parameters<typeof h.restart>[0];
  const package_ = () => fs.readFileSync(systemPackageFile());

  /** The counter of the selection record on the card: the card must hold one. */
  const counter = async (): Promise<number> => {
    const record = currentRecord(await h.records());
    expect(record, 'the card holds a selection record').not.toBeNull();
    return record!.counter;
  };

  /** The boot that just ran is core-only: its boot info and the core-only frame. */
  const expectCoreOnly = async (cause: number, frame: 'crashes' | 'missing') => {
    const info = await h.ready(true);
    expect(info, 'the boot is core-only, loads nothing and reports its cause').toMatchObject({
      safe: 1,
      reason: SAFE_CORE_ONLY,
      coreCause: cause,
      uiReached: 1,
      loaded: 0,
    });
    expect((await introNow(h.session)).equals(coreFrame(frame)), `the intro shows the core-only frame (${frame})`).toBe(true);
    // the protocol calls below step the emulator themselves
    await rpc(h.session, 'run.mode', { mode: 'paused' });
  };

  /** A core-only boot of `card`. */
  const coreOnly = async (card: string, cause: number, frame: 'crashes' | 'missing') => {
    const rt = await h.boot(card);
    await expectCoreOnly(cause, frame);
    return rt;
  };

  /** Two core-only boots in a row leave the counter at `expected`: the second boot reads the record the first one left. */
  const twiceCoreOnly = async (rt: Running, expected: number, cause: number, frame: 'crashes' | 'missing') => {
    expect(await counter(), 'the first core-only boot does not count itself').toBe(expected);
    const again = await h.restart(rt, { coreOnly: true });
    await expectCoreOnly(cause, frame);
    expect(await counter(), 'the second core-only boot does not count either').toBe(expected);
    return again;
  };

  /** The restart after a recovery: the package runs (a normal boot, no cause, the counter starts from zero) and the intro is not a reason frame. */
  const normalAfter = async (rt: Running) => {
    await h.restart(rt);
    const info = await h.ready();
    expect(info, 'the next boot runs the package: not safe, not core-only, counter 0').toMatchObject({
      safe: 0,
      reason: 0,
      coreCause: 0,
      counter: 0,
    });
    expect((await introNow(h.session)).equals(coreFrame('crashes')), 'no core-only frame').toBe(false);
  };

  test('at CORE_ONLY_AFTER the boot is core-only and stays so without counting; an upload of the package clears the counter', async () => {
    const first = await coreOnly(await h.card({ selection: [], counter: CORE_ONLY_AFTER }), CORE_CRASHES, 'crashes');
    const rt = await twiceCoreOnly(first, CORE_ONLY_AFTER, CORE_CRASHES, 'crashes');
    // the resident store and transport answer: the host lists the package that is on the card and uploads it again
    const listed = await h.usb(rt, (dk) => dk.list());
    expect(listed.map((e) => e.path), 'LIST works in a core-only boot and shows the package').toContain(PACKAGE);
    const bytes = package_();
    await h.usb(rt, (dk) => dk.put(PACKAGE, bytes));
    expect((await h.usb(rt, (dk) => dk.verify(PACKAGE))), 'the uploaded package is whole').toBe(fileHashHex(bytes));
    expect(await counter(), 'writing the package clears the counter').toBe(0);
    await normalAfter(rt);
  });

  test('RETRY clears the counter without an upload, and the next boot runs the package', async () => {
    const rt = await coreOnly(await h.card({ selection: [], counter: CORE_ONLY_AFTER }), CORE_CRASHES, 'crashes');
    expect(await h.usb(rt, (dk) => dk.info()), 'resident INFO reports the boot without a debug log sink').toMatchObject({
      safe_mode: true,
      log_sink: false,
      boot: { reason: SAFE_CORE_ONLY, coreCause: CORE_CRASHES, counter: CORE_ONLY_AFTER, selected: 0, loaded: 0 },
    });
    const before = await h.usb(rt, (dk) => dk.list());
    await h.usb(rt, (dk) => dk.retry());
    expect(await counter(), 'RETRY clears the counter').toBe(0);
    expect(await h.usb(rt, (dk) => dk.list()), 'and writes no file').toEqual(before);
    await normalAfter(rt);
  });

  test('a card without the package is core-only at once, not counted; the Workbench install and the firmware restart boot it with the package and module support', async () => {
    const first = await coreOnly(await h.card({ selection: [], systemPackage: false }), CORE_MISSING, 'missing');
    const rt = await twiceCoreOnly(first, 0, CORE_MISSING, 'missing');
    expect((await h.usb(rt, (dk) => dk.list())).map((e) => e.path), 'the store has no package').not.toContain(PACKAGE);
    // the restart runs on an emulator that runs free: the guest's reset boots on the daemon's clock, which a stepping session cannot advance
    await rpc(h.session, 'run.mode', { mode: 'free' });
    const dk = emulatorDk(h.session);
    const initial = await dk.info();
    const bootBefore = initial.boot;
    // the Workbench's own step: put and verify the package, restart, then confirm module support of the new boot. The planner is the host's (Rust); this is its core-only plan.
    // The restart evidence is the one the emulator controller gives the app (`beforePackageRestart`): a higher epoch with the main screen reached.
    const pkg = {
      runtime: initial.runtime,
      bytes: package_(),
      plan: async () => ['put', 'verify', 'restart', 'confirm_support'] as const,
    };
    const changed = await activateSystemPackage(dk, pkg, {
      check: () => {},
      // the app's signal: the daemon's status says a boot job runs and moves
      stillBooting: bootProgress(() => h.session.status()),
      beforeRestart: async () => {
        const epochBefore = Number((await h.session.status()).epoch);
        return async () => {
          await pollEmulated(
            h.session,
            async () => {
              const status = await h.session.status();
              return Number(status.epoch) > epochBefore && status.cf?.main_ui_reached === true;
            },
            Boolean,
            { emulatedMs: BOOT_EMULATED_MS, intervalMs: 500, message: 'the daemon installed the new boot and it reached its main screen' },
          );
        };
      },
    });
    expect(changed, 'the package was installed').toBe(true);
    const info = await dk.info();
    expect(info.boot, 'the new boot is not the one before the install').not.toEqual(bootBefore);
    expect(info.boot, 'the new boot runs the package').toMatchObject({ reason: 0, coreCause: 0 });
    expect(info.safe_mode, 'not safe mode').toBeFalsy();
  });
});
