// The owner of the baseline results on view: one for each module, the failure that is open and the page's notice.
import { batch, createSignal } from 'solid-js';
import { errorText } from '@digi/error-text';
import { SCHEMA, type Outcome, type Report, type ReportSet } from '@digi/workbench-core/ui/dsp-report/result.ts';
import type { DspBaselineHost } from '@digi/workbench-core/host/dsp-quality.ts';
import type { Planner } from './planner';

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

export function createBaselineResults(
  port: Pick<DspBaselineHost, 'load' | 'digest' | 'declare' | 'open' | 'export'>,
  look: () => { theme: string; palette: string },
  plan: Planner,
) {
  const [results, setResults] = createSignal(new Map<string, ShownResult>());
  const [open, setOpen] = createSignal<{ module: string; outcome: Outcome }>();
  const [notice, setNotice] = createSignal('');

  const keep = (module: string, result: ShownResult) =>
    batch(() => {
      setResults((held) => new Map(held).set(module, result));
      // a new result has its own failures
      setOpen((held) => (held?.module === module ? undefined : held));
    });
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
    notice,
    say: setNotice,
    of: (module: string) => results().get(module),
    /** The open failure with the result it is of. */
    selected() {
      const held = open();
      const result = held && results().get(held.module);
      return held && result ? { report: result.report, outcome: held.outcome } : undefined;
    },
    select: (module: string, outcome: Outcome) => setOpen({ module, outcome }),

    load,

    /** Keeps the result of a run that ended. */
    keep: (module: string, json: string) =>
      keep(module, { report: parseResult(json, module), json, freshness: { state: 'current' } }),

    /** Puts an opened file away and shows the module's stored result. */
    closeFile(module: string) {
      if (!results().get(module)?.file) return;
      forget(module);
      return load(module);
    },

    /** Shows a result file; the module it is of. */
    async openFile() {
      setNotice('');
      try {
        const opened = await port.open();
        if (opened === null) return;
        const report = parseResult(opened.json);
        keep(report.module, { report, json: opened.json, freshness: { state: 'current' }, file: opened.name });
        return report.module;
      } catch (cause) {
        failed('The result did not open', cause);
      }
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

export type BaselineResults = ReturnType<typeof createBaselineResults>;
