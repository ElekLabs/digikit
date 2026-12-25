import type { DkSession, ModuleState } from '@digi/dk-session';
import { errorText } from '@digi/error-text';

/** How long the clear may take: it is best effort and never holds a stop. */
const CLEAR_MS = 1000;

export interface CleanStopDeps {
  /** The modules of the running boot, answered when none still loads (the stale check). */
  modulesLoaded(): Promise<ModuleState[]>;
  /** Answered when the running boot reached FW_READY; rejects when the boot ends first. */
  firmwareReady(): Promise<unknown>;
  /** The load codes of the boot now, for a boot that is not waited for (a resume of a checkpoint). */
  loadStates(): Promise<ModuleState[]>;
  /** The running emulator's session. */
  session(): Promise<Pick<DkSession, 'info' | 'retry'>>;
  /** A debug line in the Log: the clear that did not happen. */
  debug(text: string, detail: string): void;
}

/**
 * Whether the running boot is known to be healthy, and the clear of the runtime's boot counter that follows from it. The runtime enters safe
 * mode after two boots that end before their stable period, and the workbench's own stops (a reload, a cold boot, a close, a quit) are such
 * ends. A boot that reached FW_READY with no fault on record is cleared just before the workbench stops it (the RETRY command); a boot that has
 * not got there, hung or faulted keeps counting, so safe mode still catches a module that hangs the boot.
 */
export function createCleanStop(deps: CleanStopDeps) {
  let healthy = false;
  /** Names the boot being watched: an answer for an earlier boot is dropped. */
  let boot = 0;

  return {
    /** A boot began: it is healthy once the runtime says its boot is through. */
    watch() {
      const mine = ++boot;
      healthy = false;
      deps.firmwareReady().then(
        () => {
          if (mine === boot) healthy = true;
        },
        () => {},
      );
    },

    /** The workbench is about to stop the running boot on purpose: clear its count when it is healthy. Never rejects, never waits long. */
    async markCleanStop() {
      const ok = healthy;
      boot += 1;
      healthy = false;
      if (!ok) return;
      let timer: ReturnType<typeof setTimeout> | undefined;
      try {
        await Promise.race([
          (async () => {
            const session = await deps.session();
            // a fault on record is not a clean boot
            if ((await session.info(true)).fault_found) return;
            await session.retry();
          })(),
          new Promise<never>((_, reject) => {
            timer = setTimeout(() => reject(new Error('timed out')), CLEAR_MS);
          }),
        ]);
      } catch (error) {
        deps.debug('boot counter not cleared before the stop', errorText(error));
      } finally {
        clearTimeout(timer);
      }
    },
  };
}
