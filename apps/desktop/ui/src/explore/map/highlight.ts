// Which functions light up, how brightly and in what order. It says nothing of where that comes from: a
// parameter's recorded runs make one here, and a window of a live measurement makes the same type.
import type { FirmwareCpu, FirmwareParameter, FirmwareResponder } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';

/** `state`: it works state out. `signal`: the values it makes keep changing. `ran`: it ran. */
export type LightKind = 'state' | 'signal' | 'ran';

export interface Light {
  kind: LightKind;
  /** How brightly, from 0 to 1: a share, or how long ago. Full when nothing says. */
  strength?: number;
  /** Its place when the lights come on one after another, from 0. Without one it is on at once. */
  order?: number;
  /** What was measured of this function, in words. */
  note: string;
}

export interface Highlight {
  /** The processors it speaks of: of another, no light says nothing. Absent: all of them. */
  cpus?: readonly FirmwareCpu[];
  /** By `functionKey`. */
  lights: ReadonlyMap<string, Light>;
  /** What each kind that can light here means. */
  labels: Partial<Record<LightKind, string>>;
  /** What no light means here. */
  unlit: string;
  /** What was measured, in words. */
  summary: string;
}

/** Whether the highlight says nothing of a processor, lit or not. */
export const unmeasured = (highlight: Highlight | undefined, cpu: FirmwareCpu) =>
  !!highlight?.cpus && !highlight.cpus.includes(cpu);

const LABELS = { state: 'works it out', signal: 'its sound changes' };
const count = (n: number) => `${n} ${n === 1 ? 'function' : 'functions'}`;
const after = (ms: number | null) => (ms === null ? '' : `, first after ${Number(ms.toPrecision(3))} ms`);

/** The functions seen to respond to the parameter, in the order of their first response; the unmeasured last. */
export function runHighlight(parameter: FirmwareParameter, release: string): Highlight {
  const seen = new Map<string, { kind: keyof typeof LABELS; found: FirmwareResponder }>();
  const add = (kind: keyof typeof LABELS) => (found: FirmwareResponder) => {
    const key = functionKey({ release, cpu: found.cpu, entry: found.entry });
    if (!seen.has(key)) seen.set(key, { kind, found });
  };
  parameter.derives.forEach(add('state'));
  parameter.signal.forEach(add('signal'));
  const time = (ms: number | null) => ms ?? Infinity;
  const ordered = [...seen].toSorted(
    ([, a], [, b]) => time(a.found.firstMs) - time(b.found.firstMs) || a.found.entry - b.found.entry,
  );
  const lights = new Map(
    ordered.map(([key, { kind, found }], order): [string, Light] => [
      key,
      { kind, strength: kind === 'state' ? 1 : 0.75, order, note: `${LABELS[kind]}${after(found.firstMs)}` },
    ]),
  );
  const states = ordered.filter(([, { kind }]) => kind === 'state').length;
  const name = `${parameter.page} · ${parameter.name}`;
  const summary = lights.size
    ? `${name}: ${count(states)} work${states === 1 ? 's' : ''} it out, ${lights.size - states} change${
        lights.size - states === 1 ? 's' : ''
      } the sound. Seen in recorded emulator runs that changed this parameter.`
    : `${name}: ${parameter.respondsNote ?? 'no recorded run shows a response.'}`;
  return { lights, labels: LABELS, unlit: 'no response seen', summary };
}

/** A replay shows the lights one after another, all of them within this time. */
const REPLAY_MS = 1600;
const STEP_MS = 90;

/** When the light of a place in the order comes on. */
export const revealAt = (order: number, lights: number) => order * Math.min(STEP_MS, REPLAY_MS / Math.max(1, lights));
