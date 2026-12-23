// Pause and Run of the emulator: when it can be done and doing it. The router reads `state` and calls `run` (commands/command-router.ts);
// the Run controls' button goes through the router too.
import type { RunOps } from '@digi/workbench-core/target-ops/ops.ts';
import type { ActionOwner } from '../commands/command-router';
import type { EmulatorFirmware } from './firmware';

export function createPauseControl(options: {
  firmware: Pick<EmulatorFirmware, 'emulatorLoaded' | 'paused'>;
  /** The selected target's operations: only an emulator has pause and resume. */
  run(): Pick<RunOps, 'pause' | 'resume'>;
  /** The target is switching. */
  switching(): boolean;
  busy(group: 'emulator'): boolean;
  report(error: unknown): void;
}): ActionOwner {
  const { firmware, run, switching, busy, report } = options;
  return {
    state: () => ({ enabled: firmware.emulatorLoaded() && !switching() && !busy('emulator') && !!run().pause }),
    run() {
      void (async () => {
        try {
          await run()[firmware.paused() ? 'resume' : 'pause']?.();
        } catch (error) {
          report(error);
        }
      })();
    },
  };
}
