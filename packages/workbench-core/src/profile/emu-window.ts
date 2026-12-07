// What the emulator counts over the window of one calibration capture besides the runtime's own DSP rows: the DSP instruction counts per pc
// (`sharc.profile`, as raw counters) and the report of the SHARC fast tier over it (`sharc.tier_report`, kept as the daemon answered it:
// the adapter in packages/sharc-rig-kit turns it into series). The window is the capture's: it opens when the
// runner clears its counters (after the warm-up) and closes when the runner stops them. A decorator of the runner's `StatsSource`; no module state, the
// controller call is an argument.
import type { StatsSource } from '../calibration/stats.ts';
import type { SharcAnswer } from './profile-artifact.ts';

export type EmuCall = <T>(method: string, params?: Record<string, unknown>) => Promise<T>;

/** One capture window of the emulator. */
export interface EmuWindow {
  sharc: SharcAnswer;
  /** `sharc.tier_report` of the window: the decline and exit counters cover it, `calls` and `insns` are since the start. */
  tier: unknown;
}

/** `stats` counts as `base` does and also records the emulator window of each capture; `window()` is the last one that closed. */
export function emuWindowStats(
  base: StatsSource,
  call: EmuCall,
): { stats: StatsSource; window(): EmuWindow | undefined } {
  let opened = false;
  // the coverage switch as the window found it: a long-lived daemon keeps counting (and printing) after the window otherwise
  let priorCov = false;
  let last: EmuWindow | undefined;
  const stats: StatsSource = {
    ...base,
    async clear() {
      const cleared = await base.clear();
      await call('sharc.profile', { enable: true });
      priorCov = Boolean((await call<{ cov?: boolean }>('sharc.tier_report')).cov);
      // counting on and cleared: the exits and declines read at the stop are this window's
      await call('sharc.tier_report', { cov: true, reset: true });
      opened = true;
      return cleared;
    },
    async stop() {
      if (opened) {
        opened = false;
        try {
          const sharc = await call<SharcAnswer>('sharc.profile');
          const tier = await call<unknown>('sharc.tier_report');
          // the counts of a window that a new runtime cut (a restart) are only a part of it: refused, not reported
          if (sharc.restarts) throw new Error(`the emulator restarted ${sharc.restarts} time(s) in the capture window`);
          last = { sharc, tier };
        } finally {
          await call('sharc.tier_report', { cov: priorCov });
          await call('sharc.profile', { enable: false });
        }
      }
      await base.stop();
    },
  };
  return { stats, window: () => last };
}
