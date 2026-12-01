import { TestRunner, type RunnerTestCase as Test } from 'vitest';

/** What a test did with the DSP: the DSP-only calls, captured audio or PCM, and DSP modules it loaded. */
export interface DspUsage {
  used: boolean;
  /** Distinct call names (RPC methods, `load:<module>`), in first-use order. */
  calls: string[];
}

/** What the file's session declared: the device and the DSP mode it asked for. */
export interface Declared {
  device: string;
  dsp: string;
}

/** The Vitest `task.meta` keys the reporter reads. */
export const META_DSP = 'dspUsage';
export const META_DECLARED = 'declared';

const MAX_CALLS = 24;

type Meta = Record<string, unknown>;

/** The running test's meta, or undefined outside Vitest or outside a test (a hook of the file). */
function currentMeta(): Meta | undefined {
  try {
    return TestRunner.getCurrentTest<Test | undefined>()?.meta as Meta | undefined;
  } catch {
    return undefined;
  }
}

/** The file task's meta (it reaches the reporter as `testModule.meta()`), or undefined outside a file. */
function fileMeta(): Meta | undefined {
  try {
    const collector = TestRunner.getCurrentSuite() as unknown as { file?: { meta?: Meta } };
    return collector.file?.meta;
  } catch {
    return undefined;
  }
}

/** Folds `name` into a usage record (pure; the stored record is replaced, not mutated). */
export function withCall(usage: DspUsage | undefined, name: string): DspUsage {
  const calls = usage?.calls ?? [];
  if (calls.includes(name) || calls.length >= MAX_CALLS) return { used: true, calls };
  return { used: true, calls: [...calls, name] };
}

/** Attributes a DSP use (a DSP-only RPC, captured audio or PCM, a DSP module load) to the running test. */
export function noteDspUse(name: string): void {
  const meta = currentMeta();
  if (meta) meta[META_DSP] = withCall(meta[META_DSP] as DspUsage | undefined, name);
}

/** Records the device and DSP mode a session declared, on the file: every test of the file reports it. */
export function noteDeclared(declared: Declared): void {
  const meta = fileMeta();
  if (meta) meta[META_DECLARED] = declared;
}
