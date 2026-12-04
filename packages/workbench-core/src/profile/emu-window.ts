// What the emulator counts over the window of one calibration capture besides the runtime's own DSP rows: the DSP instruction counts per pc
// (`sharc.profile`, as raw counters). The window is the capture's: it opens when the
// runner clears its counters (after the warm-up) and closes when the runner stops them. A decorator of the runner's `StatsSource`; no module state, the
// controller call is an argument.
import type { StatsSource } from '../calibration/stats.ts';
import type { SharcAnswer } from './profile-artifact.ts';

export type EmuCall = <T>(method: string, params?: Record<string, unknown>) => Promise<T>;

/** One capture window of the emulator. */
export interface EmuWindow {
  sharc: SharcAnswer;
}

/** `stats` counts as `base` does and also records the emulator window of each capture; `window()` is the last one that closed. */
export function emuWindowStats(
  base: StatsSource,
  call: EmuCall,
): { stats: StatsSource; window(): EmuWindow | undefined } {
  let opened = false;
  let last: EmuWindow | undefined;
  const stats: StatsSource = {
    ...base,
    async clear() {
      const cleared = await base.clear();
      await call('sharc.profile', { enable: true });
      opened = true;
      return cleared;
    },
    async stop() {
      if (opened) {
        const sharc = await call<SharcAnswer>('sharc.profile');
        opened = false;
        await call('sharc.profile', { enable: false });
        // the counts of a window that a new runtime cut (a restart) are only a part of it: refused, not reported
        if (sharc.restarts) throw new Error(`the emulator restarted ${sharc.restarts} time(s) in the capture window`);
        last = { sharc };
      }
      await base.stop();
    },
  };
  return { stats, window: () => last };
}
