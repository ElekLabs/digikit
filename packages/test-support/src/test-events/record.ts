import type { Declared, DspUsage } from './dsp-usage.ts';
import type { EmuCost } from './emu-cost.ts';

/** One line of tests.jsonl for a finished test (`type` 'test'); plan and start records are below. */
export interface TestEventRecord {
  type: 'test';
  run: string;
  lane: string;
  /** The checked-out commit: flaky tests are judged per file and commit. */
  commit?: string;
  /** `clean`, or `dirty:<hash>` of the changed file names and sizes (`git status`, `git diff HEAD --numstat`). */
  tree?: string;
  /** `project:target` of the Nx task, absent outside Nx. */
  task?: string;
  file: string;
  name: string;
  /** Epoch ms. */
  start: number;
  end: number;
  durationMs: number;
  state: string;
  /** The first error of a failed test: its message, truncated (see `errorText`). */
  error?: string;
  device?: string;
  /** The DSP mode the file's session declared. */
  dspMode?: string;
  dsp: DspUsage;
  /** Emulated audio and DSP instruction totals of the test; absent without a SHARC session (rates are derived by readers). */
  emu?: EmuCost;
}

/** What the reporter knows about one finished test. */
export interface TestFacts {
  file: string;
  name: string;
  start: number;
  durationMs: number;
  state: string;
  /** The errors of a failed test (`result().errors`). */
  errors?: readonly { message?: string }[];
  meta: Record<string, unknown>;
}

/** The longest failure text a record keeps: enough for an assertion diff, small enough for a 50 MB log of many failures. */
export const ERROR_TEXT_LIMIT = 600;

/** The message of the first error, cut to ERROR_TEXT_LIMIT characters; undefined without one. */
export function errorText(errors: readonly { message?: string }[] | undefined): string | undefined {
  const message = errors?.find((e) => e.message)?.message;
  if (!message) return undefined;
  const chars = Array.from(message);
  return chars.length > ERROR_TEXT_LIMIT ? `${chars.slice(0, ERROR_TEXT_LIMIT).join('')}...` : message;
}

export interface RunContext {
  run: string;
  lane: string;
  commit?: string;
  tree?: string;
  task?: string;
}

/** The Nx task named by the environment of the process the tests run in (`project:target`). */
export function taskOfEnv(env: Record<string, string | undefined>): string | undefined {
  const project = env.NX_TASK_TARGET_PROJECT;
  const target = env.NX_TASK_TARGET_TARGET;
  return project && target ? `${project}:${target}` : undefined;
}

export function buildRecord(ctx: RunContext, facts: TestFacts): TestEventRecord {
  const declared = facts.meta.declared as Declared | undefined;
  const usage = facts.meta.dspUsage as DspUsage | undefined;
  const emu = facts.meta.emuCost as EmuCost | undefined;
  const error = errorText(facts.errors);
  return {
    type: 'test',
    run: ctx.run,
    lane: ctx.lane,
    ...(ctx.commit ? { commit: ctx.commit } : {}),
    ...(ctx.tree ? { tree: ctx.tree } : {}),
    ...(ctx.task ? { task: ctx.task } : {}),
    file: facts.file,
    name: facts.name,
    start: Math.round(facts.start),
    end: Math.round(facts.start + facts.durationMs),
    durationMs: Math.round(facts.durationMs),
    state: facts.state,
    ...(error ? { error } : {}),
    ...(declared ? { device: declared.device, dspMode: declared.dsp } : {}),
    dsp: { used: usage?.used ?? false, calls: usage?.calls ?? [] },
    ...(emu ? { emu } : {}),
  };
}

/**
 * DSP use of a file that no single test owns (hooks, a session started or reloaded in a hook, a runtime reused across
 * files, concurrent tests). One per file and run, written when the run ends.
 */
export interface UnattributedRecord {
  type: 'unattributed';
  run: string;
  lane: string;
  task?: string;
  file: string;
  at: number;
  dsp: DspUsage;
}

export const unattributedRecord = (ctx: RunContext, file: string, dsp: DspUsage, at: number): UnattributedRecord => ({
  type: 'unattributed',
  run: ctx.run,
  lane: ctx.lane,
  ...(ctx.task ? { task: ctx.task } : {}),
  file,
  at,
  dsp: { used: dsp.used, calls: dsp.calls },
});

/** A file's test count, written when its tests are collected: the `n` of "test k of n". */
export interface PlanRecord {
  type: 'plan';
  run: string;
  lane: string;
  task?: string;
  file: string;
  total: number;
  at: number;
}

/** A test that began: the live view reads the last start without a result as the running test. */
export interface StartRecord {
  type: 'start';
  run: string;
  lane: string;
  task?: string;
  file: string;
  name: string;
  at: number;
}

export const planRecord = (ctx: RunContext, file: string, total: number, at: number): PlanRecord => ({
  type: 'plan',
  run: ctx.run,
  lane: ctx.lane,
  ...(ctx.task ? { task: ctx.task } : {}),
  file,
  total,
  at,
});

export const startRecord = (ctx: RunContext, file: string, name: string, at: number): StartRecord => ({
  type: 'start',
  run: ctx.run,
  lane: ctx.lane,
  ...(ctx.task ? { task: ctx.task } : {}),
  file,
  name,
  at,
});

/**
 * A failure outside any test: a hook (beforeAll, afterAll) or the collection of a file or suite failed, and Vitest marks its tests
 * skipped without an error of their own. Written when the run ends, so a boot failure leaves its text in the history.
 */
export interface SuiteErrorRecord {
  type: 'suite-error';
  run: string;
  lane: string;
  task?: string;
  file: string;
  /** The suite's full name; empty for the file itself. */
  name: string;
  at: number;
  error: string;
}

export const suiteErrorRecord = (
  ctx: RunContext,
  file: string,
  name: string,
  error: string,
  at: number,
): SuiteErrorRecord => ({
  type: 'suite-error',
  run: ctx.run,
  lane: ctx.lane,
  ...(ctx.task ? { task: ctx.task } : {}),
  file,
  name,
  at,
  error,
});
