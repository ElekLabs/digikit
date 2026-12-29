// What the last windows of a live measurement light up: what ran now at its full strength, what ran before
// fading, and with a measured cost the more of the instructions the brighter.
import { functionKey } from '@digi/workbench-core/function-id.ts';
import type { FirmwareCpu } from '@digi/workbench-core/host/firmware-index.ts';
import type { LiveFunction, LiveWindow } from '@digi/workbench-core/live/live-window.ts';
import type { Highlight, Light } from '../map/highlight';

/** By the age of a window in windows: how much of its light is left. */
const FADE = [1, 0.6, 0.35, 0.2];
export const RECENT_WINDOWS = FADE.length;
/** The dimmest light of a function that has a share, so that it is still seen as running. */
const LEAST = 0.4;

export interface RecentFunction {
  of: LiveFunction;
  /** 0 in the newest window. */
  age: number;
  /** The largest share of its window. */
  most: number;
}

/** Each function of the windows once, as the newest window that saw it has it. The windows are newest last. */
export function recentFunctions(windows: readonly LiveWindow[]): RecentFunction[] {
  const found = new Map<string, RecentFunction>();
  for (let age = 0; age < Math.min(windows.length, RECENT_WINDOWS); age++) {
    const window = windows[windows.length - 1 - age]!;
    const most = Math.max(0, ...window.functions.map((of) => of.share ?? 0));
    for (const of of window.functions) {
      const key = functionKey(of.id);
      if (!found.has(key)) found.set(key, { of, age, most });
    }
  }
  return [...found.values()];
}

export const percent = (share: number) => `${(share * 100).toFixed(share < 0.001 ? 2 : 1)} %`;

function lightOf({ of, age, most }: RecentFunction): Light {
  // a root: a share of a hundredth of the largest still shows a difference from none
  const strength = of.share !== undefined && most ? LEAST + (1 - LEAST) * Math.sqrt(of.share / most) : 1;
  // one window is one second
  const when = age ? `Ran ${age} s ago` : 'Ran';
  const note = of.share === undefined ? when : `${when}, ${percent(of.share)} of instructions`;
  return { kind: 'ran', strength: strength * FADE[age]!, note };
}

/** The mean share of each function over the windows that measured cost; 0 in one that did not see it. */
export function smoothedShares(windows: readonly LiveWindow[]): Map<string, number> {
  const costed = windows.slice(-RECENT_WINDOWS).filter((window) => window.measures.share);
  const shares = new Map<string, number>();
  for (const window of costed)
    for (const of of window.functions) {
      const key = functionKey(of.id);
      shares.set(key, (shares.get(key) ?? 0) + (of.share ?? 0) / costed.length);
    }
  return shares;
}

/** `cpus`: the processors the measurement speaks of. */
export function liveHighlight(windows: readonly LiveWindow[], cpus?: readonly FirmwareCpu[]): Highlight {
  const recent = recentFunctions(windows);
  const shares = recent.some(({ of }) => of.share !== undefined);
  return {
    cpus,
    lights: new Map(recent.map((found) => [functionKey(found.of.id), lightOf(found)])),
    labels: { ran: shares ? 'Ran (brighter = more instructions)' : 'Ran' },
    // samples show that a function ran, not that it did not
    unlit: windows.at(-1)?.measures.ran ? 'Not run' : 'Not sampled',
    summary: '',
  };
}
