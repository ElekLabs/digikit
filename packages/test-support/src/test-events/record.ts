import type { Declared, DspUsage } from './dsp-usage.ts';

/** One line of tests.jsonl. */
export interface TestEventRecord {
  run: string;
  lane: string;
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
    run: ctx.run,
    lane: ctx.lane,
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
