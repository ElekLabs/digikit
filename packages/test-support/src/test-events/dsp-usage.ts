import { beforeEach, TestRunner, type RunnerTestCase as Test } from 'vitest';

/** What a test did with the DSP: the DSP-only calls, captured audio or PCM, or the reason its file gives (`usesRealDspFor`). */
export interface DspUsage {
  used: boolean;
  /** Distinct call names (RPC methods, `reason: <text>`), in first-use order. */
  calls: string[];
}

/** What the file's session declared: the device and the DSP mode it asked for. */
export interface Declared {
  device: string;
  dsp: string;
  /** The mode runs the device's real DSP: the SHARC, or the second CPU's program. */
  realDsp: boolean;
}

/** The Vitest `task.meta` keys the reporter reads. */
export const META_DSP = 'dspUsage';
export const META_DECLARED = 'declared';
/** File-task meta key: DSP use made while no single test was running (hooks, concurrent tests, a reused runtime). */
export const META_FILE_DSP = 'fileDspUsage';

const MAX_CALLS = 24;

type Meta = Record<string, unknown>;

/** The running test, or undefined outside Vitest or outside a test (a hook of the file). */
function currentTest(): Test | undefined {
  try {
    return TestRunner.getCurrentTest<Test | undefined>();
  } catch {
    return undefined;
  }
}

/** The running test's meta, or undefined. */
function currentMeta(): Meta | undefined {
  return currentTest()?.meta as Meta | undefined;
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

/**
 * Where a DSP use goes (pure): to the running test's meta when exactly one test is running, else to the file's meta.
 * Calls in beforeAll/afterAll, from a session started in a hook, or from a runtime reused across files have no current
 * test; under `test.concurrent` the "current" test is a guess, so the use is the file's, not a test's.
 */
export function routeDspUse(
  test: { meta: Meta; concurrent?: boolean } | undefined,
  file: Meta | undefined,
  name: string,
): void {
  const target = test && !test.concurrent ? test.meta : file;
  if (target) {
    const key = target === file ? META_FILE_DSP : META_DSP;
    target[key] = withCall(target[key] as DspUsage | undefined, name);
  }
}

/** Attributes a DSP use (a DSP-only RPC, captured audio or PCM) to the running test, or to the file. */
export function noteDspUse(name: string): void {
  routeDspUse(currentTest() as { meta: Meta; concurrent?: boolean } | undefined, fileMeta(), name);
}

/**
 * Says why a file runs the real DSP when no call shows it: a word that DSP code writes and the ColdFire reads, or a fault or the timing of DSP code. Call it
 * once at the top of the test file. A file on the real DSP with neither a call nor a reason is named at the end of a gate.
 */
export function usesRealDspFor(reason: string): void {
  noteDspUse(`reason: ${reason}`);
}

// What the file's sessions declared. The file task's meta may reach the reporter after the file's tests ran (Vitest batches
// task updates), so every test carries the declaration in its own meta too.
let fileDeclared: Declared | undefined;

/** Records the device and DSP mode a session declared: every test of the file reports it. */
export function noteDeclared(declared: Declared): void {
  fileDeclared = declared;
  const file = fileMeta();
  if (file) file[META_DECLARED] = declared;
  const test = currentMeta();
  if (test) test[META_DECLARED] = declared;
}

// Importing this module (a test file imports the session helpers) registers one root hook for the file. Outside Vitest
// there is no suite to register on, and nothing needs the hook.
try {
  beforeEach(({ task }) => {
    if (fileDeclared) (task.meta as Meta)[META_DECLARED] = fileDeclared;
  });
} catch {
  // not running under Vitest
}
