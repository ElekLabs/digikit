// The owner of the DSP baseline in the app: the run that is going on, the result shown for each module and the failure that
// is open. Components only display what it holds.
import { batch, createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import { SCHEMA, type Outcome, type Report, type ReportSet } from '@digi/workbench-core/ui/dsp-report/result.ts';
import type { DspBaselineHost, DspBaselineProgress } from '@digi/workbench-core/host/dsp-quality.ts';
import type { Planner } from './planner';

export type BaselineRun =
  | { phase: 'idle' }
  | { phase: 'running'; module: string; progress?: DspBaselineProgress; cancelling?: boolean }
  | { phase: 'done'; module: string }
  | { phase: 'failed'; module: string; message: string }
  | { phase: 'cancelled'; module: string };

export interface ShownResult {
  report: Report;
  /** The file it came as, which an export writes out again. */
  json: string;
  outdated: boolean;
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
  async function changed(module: string, report: Report) {
    try {
      const plans = plan(await port.declare(module, report.quick), report.quick);
      return (await port.digest(module, plans)) !== report.digest;
    } catch (cause) {
      failed('The stored result could not be compared', cause);
      return true;
    }
  }

  /** Reads the stored result of a module, and whether it is outdated. */
  async function load(module: string) {
    setNotice('');
    const before = results().get(module);
    if (before?.file) return;
    try {
      const json = await port.load(module);
      if (!json) return;
      // the same result keeps its report, and with it the open failure
      const report = before?.json === json ? before.report : parseResult(json, module);
      const outdated = await changed(module, report);
      // a run or an opened file came while this one was read
      if (results().get(module) !== before) return;
      if (before?.json !== json) keep(module, { report, json, outdated });
      else if (before.outdated !== outdated) setResults((held) => new Map(held).set(module, { ...before, outdated }));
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

    async start(module: string, quick: boolean) {
      if (run().phase === 'running') return;
      setNotice('');
      setRun({ phase: 'running', module });
      try {
        const plans = plan(await port.declare(module, quick), quick);
        const json = await port.run(module, quick, plans, (progress) =>
          setRun((held) => (held.phase === 'running' ? { ...held, progress } : held)),
        );
        keep(module, { report: parseResult(json, module), json, outdated: false });
        setRun({ phase: 'done', module });
      } catch (cause) {
        const message = errorText(cause);
        setRun(message.includes('cancelled') ? { phase: 'cancelled', module } : { phase: 'failed', module, message });
      }
    },

    cancel() {
      const held = run();
      if (held.phase !== 'running') return;
      setRun({ ...held, cancelling: true });
      return attempt('Cancel failed', () => port.cancel());
    },

    /** Shows a result file; the module it is of. */
    async openFile() {
      let module: string | undefined;
      await attempt('The result did not open', async () => {
        const opened = await port.open();
        if (opened === null) return;
        const report = parseResult(opened.json);
        module = report.module;
        keep(module, { report, json: opened.json, outdated: false, file: opened.name });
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
