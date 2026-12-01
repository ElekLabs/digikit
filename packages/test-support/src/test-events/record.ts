import type { Declared, DspUsage } from './dsp-usage.ts';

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
  device?: string;
  /** The DSP mode the file's session declared. */
  dspMode?: string;
  dsp: DspUsage;
}

/** What the reporter knows about one finished test. */
export interface TestFacts {
  file: string;
  name: string;
  start: number;
  durationMs: number;
  state: string;
  meta: Record<string, unknown>;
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
    ...(declared ? { device: declared.device, dspMode: declared.dsp } : {}),
    dsp: { used: usage?.used ?? false, calls: usage?.calls ?? [] },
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
