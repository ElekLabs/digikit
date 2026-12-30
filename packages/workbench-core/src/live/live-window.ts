// One window of a live measurement, in code instead of addresses: the sums of the samples, what ran, and the calls of the watched function.
// Pure. A function is listed when it ran; a share says how much of the window's instructions were its own (not of what it called).
import type { FirmwareFunctionRef } from '../host/firmware-index.ts';
import { functionKey, type CodeNames, type CodeUnit, type FunctionId } from './code-names.ts';
import type { LiveProcessor, LiveReading, Measures } from './live-source.ts';

export interface LiveEntry {
  /** Instructions attributed to it over the window's instructions; absent when not measured or nothing was sampled in it. */
  share?: number;
}

export interface LiveFunction extends LiveEntry {
  id: FunctionId;
  ref: FirmwareFunctionRef;
}

export interface LiveModuleCode extends LiveEntry {
  module?: string;
  name: string;
}

export interface LiveCalls {
  entry: number;
  calls: number;
  /** Calls whose caller is known: the first of the window. */
  seen: number;
  /** Most calls first. */
  callers: { unit: CodeUnit; calls: number }[];
}

export interface LiveWindow {
  /** Counts up from 1 in one measurement. */
  number: number;
  durationMs: number;
  processor: LiveProcessor;
  release?: string;
  measures: Measures;
  instructions?: number;
  functions: LiveFunction[];
  modules: LiveModuleCode[];
  /** Addresses that ran or were sampled and that nothing names. */
  unidentified: LiveEntry & { addresses: number };
  idleShare?: number;
  /** Instructions no sample row holds (the emulator keeps the heaviest rows). */
  unlistedShare?: number;
  calls?: LiveCalls;
  /** A module was loaded or unloaded in this window: the code that changed is unidentified in it. */
  modulesChanged?: true;
}

export type Ran = 'ran' | 'not-run' | 'unknown';

/** Whether a function ran in the window. A sample can show that it did; only a counting source can show that it did not. */
export function ranIn(window: LiveWindow, id: FunctionId): Ran {
  const key = functionKey(id);
  if (window.functions.some((f) => functionKey(f.id) === key)) return 'ran';
  return window.measures.ran && id.release === window.release && window.measures.cpus.includes(id.cpu)
    ? 'not-run'
    : 'unknown';
}

export interface WindowOf {
  number: number;
  durationMs: number;
  processor: LiveProcessor;
  measures: Measures;
}

export async function summarizeWindow(reading: LiveReading, names: CodeNames, of: WindowOf): Promise<LiveWindow> {
  const weights = new Map<number, number>();
  for (const address of reading.ran) weights.set(address, 0);
  for (const { addr, weight } of reading.samples) weights.set(addr, (weights.get(addr) ?? 0) + weight);
  const addresses = [...weights.keys()];
  const units = await names.identify(of.processor, addresses);

  const functions = new Map<string, { unit: CodeUnit & { kind: 'function' }; weight: number }>();
  const modules = new Map<string, { unit: CodeUnit & { kind: 'module' }; weight: number }>();
  const unidentified = { addresses: 0, weight: 0 };
  let listed = 0;
  const add = <U extends CodeUnit>(
    map: Map<string, { unit: U; weight: number }>,
    key: string,
    unit: U,
    weight: number,
  ) => {
    const row = map.get(key);
    if (row) row.weight += weight;
    else map.set(key, { unit, weight });
  };
  units.forEach((unit, i) => {
    const weight = weights.get(addresses[i]!)!;
    listed += weight;
    if (unit.kind === 'function') add(functions, functionKey(unit.id), unit, weight);
    else if (unit.kind === 'module') add(modules, `${unit.module ?? ''} ${unit.name}`, unit, weight);
    else {
      unidentified.addresses++;
      unidentified.weight += weight;
    }
  });

  const total = of.measures.share ? reading.instructions : undefined;
  const share = (weight: number) => (total && weight ? { share: weight / total } : {});
  const ranked = <T extends { weight: number }>(rows: Iterable<T>) => [...rows].toSorted((a, b) => b.weight - a.weight);
  const window: LiveWindow = {
    ...of,
    release: names.release,
    instructions: total,
    functions: ranked(functions.values()).map(({ unit, weight }) => ({ id: unit.id, ref: unit.ref, ...share(weight) })),
    modules: ranked(modules.values()).map(({ unit: { module, name }, weight }) => ({ module, name, ...share(weight) })),
    unidentified: { addresses: unidentified.addresses, ...share(unidentified.weight) },
  };
  if (total) {
    const idle = reading.idle ?? 0;
    window.idleShare = idle / total;
    window.unlistedShare = Math.max(0, total - idle - listed) / total;
  }
  if (reading.calls) {
    const { entry, calls, returns } = reading.calls;
    const callers = new Map<string, { unit: CodeUnit; calls: number }>();
    for (const unit of await names.identify(of.processor, returns, true)) {
      const key =
        unit.kind === 'function'
          ? functionKey(unit.id)
          : unit.kind === 'module'
            ? `${unit.module ?? ''} ${unit.name}`
            : String(unit.address);
      const row = callers.get(key);
      if (row) row.calls++;
      else callers.set(key, { unit, calls: 1 });
    }
    window.calls = {
      entry,
      calls,
      seen: returns.length,
      callers: [...callers.values()].toSorted((a, b) => b.calls - a.calls),
    };
  }
  return window;
}
