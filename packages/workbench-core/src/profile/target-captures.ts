// The last capture of the sound chip of each target, for as long as the app runs.
import { createSignal } from 'solid-js';
import type { Target } from '../transfer/target.ts';

export interface TargetCapture {
  /** A `dk.profile/1` document. */
  profile: { run?: { target?: string; firmware_sha256?: string }; sharc?: unknown };
  takenAt: number;
}

export type TargetCaptures = ReturnType<typeof createTargetCaptures>;

export const targetKey = (target: Target) => (target.kind === 'midi' ? `midi:${target.port}` : target.kind);

export function createTargetCaptures(now: () => number = Date.now) {
  const [last, setLast] = createSignal<ReadonlyMap<string, TargetCapture>>(new Map());
  return {
    /** Keeps the capture in place of the one before; a profile without DSP blocks of the sound chip is not one. */
    keep(target: Target, profile: TargetCapture['profile']) {
      const sharc = profile.sharc as { metrics?: { name: string; value?: number }[] } | undefined;
      if (!sharc?.metrics?.some((metric) => metric.name === 'sharc.blocks' && (metric.value ?? 0) > 0)) return;
      setLast((before) => new Map(before).set(targetKey(target), { profile, takenAt: now() }));
    },
    last: (target: Target) => last().get(targetKey(target)),
  };
}
