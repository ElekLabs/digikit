// The executor runs one command: the plan loop, then the steps of its plan. It holds no rule. The planner decides what the command does, the
// queue decides whether it may run now, and each step is a verb of an owner (`effects.ts`).
//
// The plan loop: `plan` answers an Inquiry (a question to ask or a read to make) until every answer is in, and only then a Plan. So a refusal
// comes before the first question or after the last answer, and never after an effect.
//
// The steps run in order, in jobs by scope: each stretch of steps of one scope (the workspace's, or the emulator's) is one job of that scope, opened
// here and given to the steps in their `StepContext`. A boot is therefore a job of the emulator beside which a Save is a job of the workspace.
// `signal` is the run's AbortController: an abort before the commit step the plan names ends the run; the commit is never interrupted; after it
// only a boot step stops, with the typed result `cancelled`. The cleanup steps (after the commit) run only once the commit step has completed: a
// failure is a Log line and never fails the command.
import { JobBusyError, jobReported, type JobHandle } from '@digi/workbench-core/jobs/jobs.ts';
import type { Command } from './command';
import {
  isBoot,
  isCleanup,
  scopeOf,
  wait,
  withdrawable,
  type Answers,
  type Inquiry,
  type Outcome,
  type Plan,
  type Result,
  type Scope,
  type Step,
} from './plan';
import type { SessionJobs } from './jobs';
import type { RunFacts } from './session-state';
import { createStaged, type Staged } from './staged';

/** A step that has logged its own failure (and shown its notice) throws this: the run fails without a second line. */
export class Reported extends Error {}

/** What a step is given: the run's job (none for a plan that has none), its abort signal and the results staged so far. */
export interface StepContext {
  job: JobHandle | undefined;
  signal: AbortSignal;
  staged: Staged;
}

/** A step that ends the run without failing it: a boot that was interrupted. */
export type StepResult = void | { kind: 'cancelled' };

/** What the queue gives a run: its signal, the gate before the first step, and where the run reports how far it is. */
export interface RunHooks {
  signal: AbortSignal;
  /** Stop the run: the Cancel of the emulator's boot job is the same abort as an interrupting command's. */
  abort(): void;
  /** The queue's last word before the first step: a command that interrupts a boot stops it here, once its questions are answered. */
  gate?(plan: Plan): Promise<void>;
  progress(patch: Partial<RunFacts>): void;
  /** The run is admitted beside another run (a Save beside a boot): it plans on the queue's facts, the other runs being in them (not itself). */
  beside?: { others(): RunFacts[] };
}

export interface ExecutorDeps {
  /** The planner on fresh facts, as the run sees them (the queue's own state left out for a run of its own; `beside`: the other side runs left in). */
  plan(command: Command, answers: Answers, beside: RunHooks['beside']): Outcome;
  /** Ask the question or make the read. Changes nothing. */
  ask(inquiry: Inquiry, signal: AbortSignal): Promise<Partial<Answers>>;
  perform(step: Step, context: StepContext): Promise<StepResult>;
  /** The session's jobs, one per scope. */
  jobs: Pick<SessionJobs, 'run'>;
  /** An error line in the Log. */
  logFailure(text: string, error: unknown): void;
}

/** A stretch of steps that share a job of one scope; none: the steps run in no job (a plan that has none). */
interface Segment {
  scope: Scope | undefined;
  steps: Step[];
}

/** The steps in stretches of one scope. A step of no scope of its own (a note, an edit) joins the stretch before it, or the one after it. */
function segments(steps: Step[], fallback: Scope | undefined): Segment[] {
  const list: Segment[] = [];
  let pending: Step[] = [];
  for (const step of steps) {
    const scope = scopeOf(step);
    const last = list.at(-1);
    if (scope === undefined) {
      if (last) last.steps.push(step);
      else pending.push(step);
    } else if (last && last.scope === scope) last.steps.push(step);
    else {
      list.push({ scope, steps: [...pending, step] });
      pending = [];
    }
  }
  return list.length ? list : [{ scope: fallback, steps: pending }];
}

/** The emulator job's name: the boot step's text without its ellipsis, as the firmware's own job was called. */
const emulatorLabel = (segment: Segment, plan: Plan) =>
  segment.steps.find((step) => step.text)?.text?.replace(/…$/, '') ?? plan.label;

export function createExecutor(deps: ExecutorDeps) {
  /** The command's questions and then its plan. A question that names a job (a read the status bar shows) is that job, and ends with the answer. */
  async function proceed(command: Command, hooks: RunHooks): Promise<Result> {
    const answers: Answers = {};
    for (;;) {
      const outcome = deps.plan(command, answers, hooks.beside);
      if (outcome.kind === 'refused') return outcome;
      if (outcome.kind === 'plan') return run(outcome, hooks);
      const { job: named } = outcome;
      // a native pick cannot be closed by the signal: while one is open the run is not withdrawable, so nothing pre-empts it
      hooks.progress({ asking: withdrawable(outcome) });
      try {
        const asking = () => deps.ask(outcome, hooks.signal);
        Object.assign(
          answers,
          named
            ? await deps.jobs.run(
                named.scope ?? 'workspace',
                named.label,
                (job) => {
                  if (named.text) job.progress(undefined, named.text);
                  return asking();
                },
                named.cancel ? { cancel: hooks.abort } : undefined,
              )
            : await asking(),
        );
        hooks.progress({ asking: true });
      } catch (error) {
        if (error instanceof JobBusyError) return wait('Wait for the running job to finish.');
        if (!jobReported(error)) deps.logFailure(`${command.kind} failed`, error);
        return { kind: 'failed', error };
      }
      if (hooks.signal.aborted) return { kind: 'cancelled' };
    }
  }

  async function run(plan: Plan, hooks: RunHooks): Promise<Result> {
    const { signal } = hooks;
    hooks.progress({
      label: plan.label,
      background: plan.background,
      leaves: plan.leaves,
      opensJobs: plan.job,
      asking: false,
    });
    if (hooks.gate) await hooks.gate(plan);
    if (signal.aborted) return { kind: 'cancelled' };
    const staged = createStaged();
    const commit = plan.commit === undefined ? undefined : plan.steps[plan.commit];
    // the cleanup is what the plan puts after its commit; without a commit, every step is a step of the run
    const cleanup: Step[] = commit ? plan.steps.slice(plan.commit! + 1).filter(isCleanup) : [];
    const main = plan.steps.filter((step) => !cleanup.includes(step));
    /** The commit step has completed (a plan with none has nothing to abort before): the cleanup runs, however the run ends. */
    let committed = !commit;
    /** A step has run: a job that cannot be opened after that is a failure, not a command that waits. */
    let began = false;

    /** One step. */
    const perform = (step: Step, job: JobHandle | undefined) => {
      if (step.text) job?.progress(undefined, step.text);
      return deps.perform(step, { job, signal, staged });
    };

    /** The cleanup steps: each idempotent, and a failure is a Log line. */
    async function cleanUp() {
      for (const step of cleanup) {
        try {
          await perform(step, undefined);
        } catch (error) {
          deps.logFailure(`${plan.label}: cleaning up failed`, error);
        }
      }
    }

    /** The steps of one stretch, in its job. `cancelled`: a boot was stopped, and the run ends. */
    async function steps(list: Step[], job: JobHandle | undefined): Promise<'done' | 'cancelled'> {
      for (const step of list) {
        // before the commit nothing has changed, so an abort ends the run
        if (!committed && signal.aborted) return 'cancelled';
        // only a boot can be stopped once the workspace has changed
        const booting = isBoot(step);
        if (booting) hooks.progress({ booting });
        let result: StepResult;
        began = true;
        try {
          result = await perform(step, job);
        } finally {
          if (booting) hooks.progress({ booting: false });
        }
        if (step === commit) committed = true;
        if (result && result.kind === 'cancelled') return 'cancelled';
      }
      return 'done';
    }

    /** One stretch: a job of its scope when the plan has jobs, and the emulator's has a Cancel when it boots. */
    function stretch(segment: Segment): Promise<'done' | 'cancelled'> {
      if (!plan.job || !segment.scope) return steps(segment.steps, undefined);
      const label = segment.scope === 'emulator' ? emulatorLabel(segment, plan) : plan.label;
      const cancel = segment.steps.some(isBoot) ? hooks.abort : undefined;
      return deps.jobs.run(segment.scope, label, (job) => steps(segment.steps, job), { cancel });
    }

    async function work(): Promise<Result> {
      try {
        for (const segment of segments(main, plan.scope)) {
          if ((await stretch(segment)) === 'cancelled') return { kind: 'cancelled' };
        }
        committed = true;
        return { kind: 'done' };
      } finally {
        if (committed) await cleanUp();
      }
    }

    try {
      return await work();
    } catch (error) {
      // a job started between the last plan and the first step: no effect has run
      if (error instanceof JobBusyError && !began) return wait('Wait for the running job to finish.');
      if (!(error instanceof Reported) && !jobReported(error)) deps.logFailure(`${plan.label} failed`, error);
      return { kind: 'failed', error };
    }
  }

  return { execute: (command: Command, hooks: RunHooks) => proceed(command, hooks) };
}

export type Executor = ReturnType<typeof createExecutor>;
