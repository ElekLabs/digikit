// What the emulator counts over the window of one calibration capture besides the runtime's own DSP rows: the DSP instruction counts per pc
// (`sharc.profile`, as raw counters) and the host time of the DSP worker thread (`status` `audio.dsp_tiers`). The window is the capture's: it opens when the
// runner clears its counters (after the warm-up) and closes when the runner stops them. A decorator of the runner's `StatsSource`; no module state, the
// controller call is an argument.
import type { StatsSource } from '../calibration/stats.ts';
import type { SharcAnswer } from './profile-artifact.ts';

export type EmuCall = <T>(method: string, params?: Record<string, unknown>) => Promise<T>;

/** What the DSP worker has done since it started (`status.audio.dsp_tiers`). */
export interface WorkerClock {
  /** Host CPU seconds of the DSP worker thread. */
  worker_cpu_s: number;
  /** Audio seconds the worker has rendered. */
  audio_s: number;
  /** Guest SHARC instructions it executed. */
  instructions: number;
}

/** The difference of two worker readings: what the window cost on the host. */
export interface HostWindow {
  audio_s: number;
  worker_cpu_s: number;
  guest_insns: number;
}

export function hostWindow(before: WorkerClock, after: WorkerClock): HostWindow {
  return {
    audio_s: after.audio_s - before.audio_s,
    worker_cpu_s: after.worker_cpu_s - before.worker_cpu_s,
    guest_insns: after.instructions - before.instructions,
  };
}

/** One capture window of the emulator. */
export interface EmuWindow {
  sharc: SharcAnswer;
  host: HostWindow;
}

/** `stats` counts as `base` does and also records the emulator window of each capture; `window()` is the last one that closed. */
export function emuWindowStats(
  base: StatsSource,
  call: EmuCall,
): { stats: StatsSource; window(): EmuWindow | undefined } {
  let opened: WorkerClock | undefined;
  let last: EmuWindow | undefined;
  const workerClock = async (): Promise<WorkerClock> => {
    const status = await call<{ audio?: { dsp_tiers?: WorkerClock | null } | null }>('status');
    const t = status.audio?.dsp_tiers;
    if (!t) throw new Error('the emulator reports no DSP worker time (status audio.dsp_tiers): is its DSP running?');
    return { worker_cpu_s: t.worker_cpu_s, audio_s: t.audio_s, instructions: t.instructions };
  };
  const stats: StatsSource = {
    ...base,
    async clear() {
      const cleared = await base.clear();
      await call('sharc.profile', { enable: true });
      opened = await workerClock();
      return cleared;
    },
    async stop() {
      if (opened) {
        const sharc = await call<SharcAnswer>('sharc.profile');
        const host = hostWindow(opened, await workerClock());
        opened = undefined;
        await call('sharc.profile', { enable: false });
        // the counts of a window that a new runtime cut (a restart) are only a part of it: refused, not reported
        if (sharc.restarts) throw new Error(`the emulator restarted ${sharc.restarts} time(s) in the capture window`);
        last = { sharc, host };
      }
      await base.stop();
    },
  };
  return { stats, window: () => last };
}
