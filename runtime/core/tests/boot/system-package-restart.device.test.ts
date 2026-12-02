import fs from 'node:fs';
import { bootProgress } from '@digi/dk-session';
import { BOOT_LEVEL } from '@digi/dk-session/gen_host_dir';
import { expect, test } from 'vitest';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { emulatorDk, pollEmulated } from '@digi/regression/runtime/waits.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { systemPackageFile } from '@digi/regression/runtime/system-package.ts';
import { activateSystemPackage } from '../../../../packages/workbench-core/src/runtime/activate-system-package.ts';

/**
 * Install, restart, module support: the Workbench's `activateSystemPackage` itself, over the emulator's USB session. The card boots core-only (no package), so the
 * boot cache holds that boot for the card. The package is put and verified, then the guest restarts (a soft reset) and the daemon boots the card again with the package in
 * its store: the new boot must be a boot of the card as it is now, not the cached one from before the install, so the runtime reports module support.
 *
 * Firmware: the restart is the firmware's own RESTART after the package landed in the store, and module support is what the resident runtime answers on that boot.
 */
const { SAFE_CORE_ONLY, CORE_MISSING } = BOOT_LEVEL;
/** Failure bound, in emulated ms, of the new boot (a cold boot of the card with the package runs on the daemon's worker while the old runtime still steps). */
const BOOT_EMULATED_MS = 300_000;

cardRigs('system package install, restart and module support', { dsp: 'sharc', roots: RT, symbols: CARD_SYMBOLS, uploads: true }, (h) => {
  test('after the install the restart boots the card with the package and the runtime reports module support', async () => {
    await h.boot(await h.card({ selection: [], systemPackage: false }));
    expect(await h.ready(true), 'the first boot is core-only: no package on the card').toMatchObject({
      safe: 1,
      reason: SAFE_CORE_ONLY,
      coreCause: CORE_MISSING,
    });
    // the restart runs on an emulator that runs free: the guest's reset boots on the daemon's clock, which a stepping session cannot advance
    await rpc(h.session, 'run.mode', { mode: 'free' });
    const dk = emulatorDk(h.session);
    const initial = await dk.info();
    const bootBefore = initial.boot;

    // the Workbench's own step: put and verify the package, restart, then confirm module support of the new boot. The planner is the host's (Rust); this is its core-only plan.
    // The restart evidence is the one the emulator controller gives the app (`beforePackageRestart`): a higher epoch with the main screen reached.
    const pkg = {
      runtime: initial.runtime,
      bytes: fs.readFileSync(systemPackageFile()),
      plan: async () => ['put', 'verify', 'restart', 'confirm_support'] as const,
    };
    const progress: string[] = [];
    const changed = await activateSystemPackage(dk, pkg, {
      check: () => {},
      // the app's signal: the daemon's status says a boot job runs and moves
      stillBooting: bootProgress(() => h.session.status()),
      progress: (_fraction, detail) => progress.push(detail),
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
    expect(progress, 'the app path ran restart and confirmation').toContain('Restarting for system package');
    const current = await dk.info();

    const info = current;
    expect(info.boot, 'the new boot is not the one before the install').not.toEqual(bootBefore);
    expect(info.boot, 'the new boot runs the package').toMatchObject({ reason: 0, coreCause: 0 });
    expect(info.safe_mode, 'not safe mode').toBeFalsy();
  });
});
