// The owner of the baseline run that goes on: idle, declaring, running, cancelling, then done, failed or cancelled.
import { createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { DspBaselineHost, DspBaselineProgress } from '@digi/workbench-core/host/dsp-quality.ts';
import type { Planner } from './planner';

/** A job that goes on: it declares the module, then runs its plans. */
export interface BaselineJob {
  phase: 'declaring' | 'running' | 'cancelling';
  module: string;
  job: string;
  progress?: DspBaselineProgress;
}

export type BaselineRunState =
  | { phase: 'idle' }
  | BaselineJob
  | { phase: 'done'; module: string }
  /** `load`: the module could not be read; `run`: its build or a play failed. */
  | { phase: 'failed'; module: string; stage: 'load' | 'run'; message: string }
  | { phase: 'cancelled'; module: string };

/** The job of a run; undefined when none goes on. */
export const jobOf = (run: BaselineRunState): BaselineJob | undefined =>
  run.phase === 'declaring' || run.phase === 'running' || run.phase === 'cancelling' ? run : undefined;

/** "Digitone II · Knobs 7 / 24": where a job is. */
export const progressText = (job: BaselineJob, deviceName: (id: string) => string) => {
  const step = job.progress;
  if (!step) return job.phase === 'declaring' ? 'Preparing' : 'Running';
  return `${deviceName(step.device)} · ${step.stage} ${step.done} / ${step.total}`;
};

export function createBaselineRun(
  port: Pick<DspBaselineHost, 'declare' | 'run' | 'cancel'>,
  plan: Planner,
  results: {
    keep(module: string, json: string): void;
    /** Shows a problem of the page; '' takes it away. */
    say(problem: string): void;
  },
) {
  const [state, setState] = createSignal<BaselineRunState>({ phase: 'idle' });

  /** Declares the module and runs its plans as one job. */
  async function start(module: string, quick: boolean) {
    if (jobOf(state())) return;
    const job = crypto.randomUUID();
    // read after each await: a cancel changes it meanwhile
    const cancelling = () => jobOf(state())?.phase === 'cancelling';
    results.say('');
    setState({ phase: 'declaring', module, job });
    let stage: 'load' | 'run' = 'load';
    try {
      const declared = await port.declare(module, quick, job);
      if (cancelling()) return void setState({ phase: 'cancelled', module });
      stage = 'run';
      const plans = plan(declared, quick);
      setState({ phase: 'running', module, job });
      const json = await port.run(job, module, quick, plans, (progress) =>
        setState((held) => {
          const going = jobOf(held);
          return going ? { ...going, progress } : held;
        }),
      );
      results.keep(module, json);
      setState({ phase: 'done', module });
    } catch (cause) {
      const message = errorText(cause);
      setState(
        cancelling() || message.includes('cancelled')
          ? { phase: 'cancelled', module }
          : { phase: 'failed', module, stage, message },
      );
    }
  }

  /** Stops the job that goes on, in any phase of it. */
  async function cancel() {
    const going = jobOf(state());
    if (!going || going.phase === 'cancelling') return;
    results.say('');
    setState({ ...going, phase: 'cancelling' });
    try {
      await port.cancel(going.job);
    } catch (cause) {
      results.say(`Cancel failed: ${errorText(cause)}`);
    }
  }

  return { state, start, cancel };
}

export type BaselineRun = ReturnType<typeof createBaselineRun>;
