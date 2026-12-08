// What the running image got from the runtime patch and the DSP flag, for the header and the run controls: the controller's `firmware.info`, read
// after a load and after a guest flash. It also tells the app whether the emulator has a runtime (the Transfer pages wait for it).
import { createEffect, createSignal } from 'solid-js';
import { hasFirmwareRuntime } from '@digi/workbench-core/firmware/firmware-image.ts';
import type { FirmwareInfo } from '@digi/workbench-core/runtime/runtime.ts';
import type { TargetApp } from '@digi/workbench-core/transfer/target.ts';

export function createBuildInfo(options: {
  read(): Promise<FirmwareInfo | undefined> | undefined;
  stopped(): boolean;
  setEmulatorRuntime: TargetApp['setEmulatorRuntime'];
}) {
  const [info, setInfo] = createSignal<FirmwareInfo>();
  /** The startup file was not prepatched: a reload with the runtime ticked patches it. Undefined before the first read. */
  const [startupPrepatched, setStartupPrepatched] = createSignal<boolean>();
  /** The patch set a guest flash verified, for the image with this hash. */
  let verifiedFlash: { imageSha256: string; recipe: string } | undefined;

  // Stock and prepatched control images may not contain the runtime. While booting, presence is unknown.
  createEffect(() => {
    const i = info();
    options.setEmulatorRuntime(i === undefined ? 'unknown' : hasFirmwareRuntime(i) ? 'yes' : 'no');
  });

  return {
    info,
    startupPrepatched,
    /** The controller's build info as it is now. `startup`: the read is of the startup file (a reload always uses it, not a firmware a guest flashed). */
    async refresh(startup = false) {
      if (options.stopped()) return;
      try {
        const next = await options.read();
        if (!options.stopped()) {
          if (startup) setStartupPrepatched(next && next.runtime?.patched === false);
          setInfo(
            next?.imageSha256 && next.imageSha256 === verifiedFlash?.imageSha256
              ? { ...next, flashedRecipe: verifiedFlash.recipe }
              : next,
          );
        }
      } catch {
        if (!options.stopped()) {
          if (startup) setStartupPrepatched(undefined);
          setInfo(undefined);
        }
      }
    },
    /** The guest installed a new image in the same controller session. */
    flashed(next: FirmwareInfo) {
      verifiedFlash =
        next.imageSha256 && next.flashedRecipe
          ? { imageSha256: next.imageSha256, recipe: next.flashedRecipe }
          : undefined;
      setInfo(next);
      options.setEmulatorRuntime(hasFirmwareRuntime(next) ? 'yes' : 'no');
    },
    /** A load replaces the running image from the startup file: a flash's patch set is no longer its. */
    forgetFlash() {
      verifiedFlash = undefined;
    },
    /** What the booting image will report is not known yet. */
    unknown: () => setInfo(undefined),
    /** The emulator is closed. */
    clear() {
      verifiedFlash = undefined;
      setStartupPrepatched(undefined);
      setInfo(undefined);
    },
  };
}

export type FirmwareBuildInfo = ReturnType<typeof createBuildInfo>;
