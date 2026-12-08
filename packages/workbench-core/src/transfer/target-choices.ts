// What the target pickers offer, from the app's state: pure, so the select of the site pages and the title bar's Target menu list the same
// things and a test reads them without a DOM. A MIDI target whose port is gone (unplugged) stays listed until another is picked.
import { targetLabel, type Target } from './target.ts';

export const VALUE_EMULATOR = 'emulator';
export const VALUE_NONE = '';

export interface TargetChoices {
  /** The emulator, when the app has one. */
  emulator: boolean;
  /** The MIDI ports to list: the scan, with the current port first when the scan lacks it. */
  ports: string[];
  /** The label of each port. */
  labels: Record<string, string>;
}

export function targetChoices(input: { emulator: boolean; ports: readonly string[]; current: Target }): TargetChoices {
  const { current } = input;
  const ports =
    current.kind === 'midi' && !input.ports.includes(current.port) ? [current.port, ...input.ports] : [...input.ports];
  return {
    emulator: input.emulator,
    ports,
    labels: Object.fromEntries(ports.map((port) => [port, targetLabel({ kind: 'midi', port })])),
  };
}

/** The select value of a target: `emulator`, the port, or empty for none. */
export function targetValue(t: Target): string {
  return t.kind === 'emulator' ? VALUE_EMULATOR : t.kind === 'none' ? VALUE_NONE : t.port;
}

export function targetFromValue(value: string): Target {
  return value === VALUE_EMULATOR
    ? { kind: 'emulator' }
    : value === VALUE_NONE
      ? { kind: 'none' }
      : { kind: 'midi', port: value };
}
