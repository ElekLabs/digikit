// Which functions light up, how strongly and in what order. Made from a parameter's recorded runs here; a
// producer of live samples makes the same type.
import type { FirmwareParameter, FirmwareResponder } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey, type FunctionKey } from './code-atlas';

/** `state`: it works state out. `signal`: the values it makes keep changing. */
export type LightKind = 'state' | 'signal';

export interface Light {
  kind: LightKind;
  /** From 0 to 1. */
  strength: number;
  /** The place in the order, from 0. */
  order: number;
  /** What was measured of this function, in words. */
  note: string;
}

export interface Highlight {
  lights: ReadonlyMap<FunctionKey, Light>;
  /** What each kind means here. */
  labels: Record<LightKind, string>;
  /** What was measured, in words. */
  summary: string;
}

const LABELS: Record<LightKind, string> = { state: 'works it out', signal: 'its sound changes' };
const count = (n: number) => `${n} ${n === 1 ? 'function' : 'functions'}`;
const after = (ms: number | null) => (ms === null ? '' : `, first after ${Number(ms.toPrecision(3))} ms`);

/** The functions seen to respond to the parameter, in the order of their first response; the unmeasured last. */
export function runHighlight(parameter: FirmwareParameter): Highlight {
  const seen = new Map<FunctionKey, { kind: LightKind; found: FirmwareResponder }>();
  const add = (kind: LightKind) => (found: FirmwareResponder) => {
    const key = functionKey(found.cpu, found.entry);
    if (!seen.has(key)) seen.set(key, { kind, found });
  };
  parameter.derives.forEach(add('state'));
  parameter.signal.forEach(add('signal'));
  const time = (ms: number | null) => ms ?? Infinity;
  const ordered = [...seen].toSorted(
    ([, a], [, b]) => time(a.found.firstMs) - time(b.found.firstMs) || a.found.entry - b.found.entry,
  );
  const lights = new Map(
    ordered.map(([key, { kind, found }], order): [FunctionKey, Light] => [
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
  return { lights, labels: LABELS, summary };
}

/** A replay shows the lights one after another, all of them within this time. */
const REPLAY_MS = 1600;
const STEP_MS = 90;

/** When the light of a place in the order comes on. */
export const revealAt = (order: number, lights: number) => order * Math.min(STEP_MS, REPLAY_MS / Math.max(1, lights));
