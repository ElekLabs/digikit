// The owner of the DSP baseline in the app: the run that is going on, the result shown for each module and the failure that
// is open. Components only display what it holds.
import { batch, createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import { SCHEMA, type Outcome, type Report, type ReportSet } from '@digi/workbench-core/ui/dsp-report/result.ts';
import type { DspBaselineHost, DspBaselineProgress } from '@digi/workbench-core/host/dsp-quality.ts';
import type { Planner } from './planner';

/** A job that goes on: it declares the module, then runs its plans. */
export interface BaselineJob {
  phase: 'declaring' | 'running' | 'cancelling';
  module: string;
  job: string;
  progress?: DspBaselineProgress;
}

export type BaselineRun =
  | { phase: 'idle' }
  | BaselineJob
  | { phase: 'done'; module: string }
  /** `load`: the module could not be loaded; `run`: it loaded, and its build or a play failed. */
  | { phase: 'failed'; module: string; stage: 'load' | 'run'; message: string }
  | { phase: 'cancelled'; module: string };

/** The job of a run; undefined when none goes on. */
export const jobOf = (run: BaselineRun): BaselineJob | undefined =>
  run.phase === 'declaring' || run.phase === 'running' || run.phase === 'cancelling' ? run : undefined;

/** "Cancel · 7/24": what the button of a running job says. */
export const cancelText = (job: BaselineJob) => {
  if (job.phase === 'cancelling') return 'Cancelling';
  return job.progress ? `Cancel · ${job.progress.done}/${job.progress.total}` : 'Cancel';
};

/** "Digitone II · Knobs 7 / 24": where a job is. */
export const progressText = (job: BaselineJob, deviceName: (id: string) => string) => {
  const step = job.progress;
  if (!step) return job.phase === 'declaring' ? 'Preparing' : 'Running';
  return `${deviceName(step.device)} · ${step.stage} ${step.done} / ${step.total}`;
};

/** How a shown result compares with the module as it is now. */
export type Freshness = { state: 'current' | 'outdated' } | { state: 'unknown'; why: string };

export interface ShownResult {
  report: Report;
  /** The file it came as, which an export writes out again. */
  json: string;
  freshness: Freshness;
  /** The name of a file the user opened: the stored result does not replace it. */
  file?: string;
}

export type ExportFormat = 'html' | 'json';

/** The report of `module` in a result file, or its first one. */
export function parseResult(json: string, module?: string): Report {
  const set = JSON.parse(json) as Partial<ReportSet>;
  const report = set.reports?.find((found) => found.module === module) ?? set.reports?.[0];
  if (set.schema !== SCHEMA || !report) throw new Error('No baseline result.');
  return report;
}

export const exportName = (report: Report) =>
  [report.module.replaceAll('/', '-'), report.version, new Date(report.dateMs).toISOString().slice(0, 10)]
    .filter(Boolean)
    .join('-');

export function createBaselineRuns(
  port: DspBaselineHost,
  look: () => { theme: string; palette: string },
  plan: Planner,
) {
  const [run, setRun] = createSignal<BaselineRun>({ phase: 'idle' });
  const [results, setResults] = createSignal(new Map<string, ShownResult>());
  const [open, setOpen] = createSignal<{ module: string; outcome: Outcome }>();
  const [notice, setNotice] = createSignal('');

  const keep = (module: string, result: ShownResult) =>
    batch(() => {
      setResults((held) => new Map(held).set(module, result));
      // a new result has its own failures
      setOpen((held) => (held?.module === module ? undefined : held));
    });
  const attempt = async (what: string, work: () => Promise<void>) => {
    setNotice('');
    try {
      await work();
    } catch (cause) {
      setNotice(`${what}: ${errorText(cause)}`);
    }
  };

  const failed = (what: string, cause: unknown) => setNotice(`${what}: ${errorText(cause)}`);

  const forget = (module: string) =>
    batch(() => {
      setResults((held) => {
        const rest = new Map(held);
        rest.delete(module);
        return rest;
      });
      setOpen((held) => (held?.module === module ? undefined : held));
    });

  /** Whether a run now would play or measure something else than the run of this report did. */
  async function compare(module: string, report: Report): Promise<Freshness> {
    try {
      const declared = await port.declare(module, report.quick);
      const why = declared.find((one) => one.error)?.error;
      if (why) return { state: 'unknown', why };
      const digest = await port.digest(module, plan(declared, report.quick));
      return { state: digest === report.digest ? 'current' : 'outdated' };
    } catch (cause) {
      return { state: 'unknown', why: errorText(cause) };
    }
  }

  /** Reads the stored result of a module, and compares it with the module. */
  async function load(module: string) {
    setNotice('');
    const before = results().get(module);
    if (before?.file) return;
    try {
      const json = await port.load(module);
      if (!json) return;
      // the same result keeps its report, and with it the open failure
      const report = before?.json === json ? before.report : parseResult(json, module);
      const freshness = await compare(module, report);
      // a run or an opened file came while this one was read
      if (results().get(module) !== before) return;
      if (before?.json !== json) keep(module, { report, json, freshness });
      else if (JSON.stringify(before.freshness) !== JSON.stringify(freshness))
        setResults((held) => new Map(held).set(module, { ...before, freshness }));
    } catch (cause) {
      failed('The stored result did not open', cause);
    }
  }

  return {
    run,
    notice,
    result: (module: string) => results().get(module),
    /** The open failure with the result it is of. */
    selected() {
      const held = open();
      const result = held && results().get(held.module);
      return held && result ? { report: result.report, outcome: held.outcome } : undefined;
    },
    select: (module: string, outcome: Outcome) => setOpen({ module, outcome }),

    load,

    /** Puts an opened file away and shows the module's stored result. */
    closeFile(module: string) {
      if (!results().get(module)?.file) return;
      forget(module);
      return load(module);
    },

    /** Declares the module and runs its plans as one job. */
    async start(module: string, quick: boolean) {
      if (jobOf(run())) return;
      const job = crypto.randomUUID();
      // read after each await: a cancel changes it meanwhile
      const cancelling = () => jobOf(run())?.phase === 'cancelling';
      setNotice('');
      setRun({ phase: 'declaring', module, job });
      let stage: 'load' | 'run' = 'load';
      try {
        const declared = await port.declare(module, quick, job);
        if (cancelling()) return void setRun({ phase: 'cancelled', module });
        // one device that loads is enough for a run; its result says what did not run
        if (declared.length && declared.every((one) => one.error)) throw new Error(declared[0]!.error);
        stage = 'run';
        const plans = plan(declared, quick);
        setRun({ phase: 'running', module, job });
        const json = await port.run(job, module, quick, plans, (progress) =>
          setRun((held) => {
            const going = jobOf(held);
            return going ? { ...going, progress } : held;
          }),
        );
        keep(module, { report: parseResult(json, module), json, freshness: { state: 'current' } });
        setRun({ phase: 'done', module });
      } catch (cause) {
        const message = errorText(cause);
        setRun(
          cancelling() || message.includes('cancelled')
            ? { phase: 'cancelled', module }
            : { phase: 'failed', module, stage, message },
        );
      }
    },

    /** Stops the job that goes on, in any phase of it. */
    cancel() {
      const going = jobOf(run());
      if (!going || going.phase === 'cancelling') return;
      setRun({ ...going, phase: 'cancelling' });
      return attempt('Cancel failed', () => port.cancel(going.job));
    },

    /** Shows a result file; the module it is of. */
    async openFile() {
      let module: string | undefined;
      await attempt('The result did not open', async () => {
        const opened = await port.open();
        if (opened === null) return;
        const report = parseResult(opened.json);
        module = report.module;
        keep(module, {
          report,
          json: opened.json,
          freshness: { state: 'current' },
          file: opened.name,
        });
      });
      return module;
    },

    async export(module: string, format: ExportFormat) {
      const result = results().get(module);
      if (!result) return;
      setNotice('');
      try {
        const path = await port.export(result.json, format, look(), exportName(result.report));
        if (path) setNotice(`Saved ${path}`);
      } catch (cause) {
        failed('Export failed', cause);
      }
    },
  };
}

export type BaselineRuns = ReturnType<typeof createBaselineRuns>;
