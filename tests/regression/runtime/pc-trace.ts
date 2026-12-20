import type { PcProbeReport } from '@digi/control-client';
import type { Session } from '@digi/test-support/device';

/** One recorded hit of a probed PC, with the label of its probe. */
export interface TraceHit {
  label: string;
  icount: number;
  /** The current-task word at the hit: the TCB of the task that executes the instruction (the outgoing task at the start of the task switch). */
  task: number | null;
  ipl: number;
  words: (number | null)[];
  /** The longs at SP at the hit (the `stack` of the probe): at a function's first instruction the return address, then its arguments. */
  stack: (number | null)[];
}

/** The probe spec of `pcProbeSet`: `keep` hits per PC, and every PC with the guest longs to read at each hit. */
export interface TraceSpec {
  taskPtr: number;
  keep: number;
  probes: { pc: number; label: string; words?: number[]; stack?: number }[];
}

const num = (s: string | null): number | null => (s === null ? null : Number(s));

/** Arms the probe of the daemon behind `session` (the report starts empty). */
export async function armTrace(session: Session, spec: TraceSpec): Promise<void> {
  await session.client.pcProbeClear();
  await session.client.pcProbeSet({
    task_ptr: spec.taskPtr,
    keep: spec.keep,
    probes: spec.probes.map((p) => ({
      pc: p.pc,
      label: p.label,
      ...(p.words ? { words: p.words } : {}),
      ...(p.stack ? { stack: p.stack } : {}),
    })),
  });
}

/** Every kept hit of every probe in instruction order, the count of every hit and the count per (task, interrupt level) of every hit. Throws when a probe kept fewer hits than it counted (a trace with holes proves nothing for an ordering), unless `allowTruncated`: the first `keep` hits and the full counts. */
export async function readTrace(
  session: Session,
  { allowTruncated = false }: { allowTruncated?: boolean } = {},
): Promise<{
  hits: TraceHit[];
  counts: Record<string, number>;
  byTask: Record<string, { task: number | null; ipl: number; count: number }[]>;
}> {
  const report: PcProbeReport = await session.client.pcProbeReport();
  const hits: TraceHit[] = [];
  const counts: Record<string, number> = {};
  const byTask: Record<string, { task: number | null; ipl: number; count: number }[]> = {};
  for (const p of report.probes) {
    counts[p.label] = p.count;
    byTask[p.label] = p.by_task_ipl.map((e) => ({ task: num(e.task), ipl: e.ipl, count: e.count }));
    if (!allowTruncated && p.hits.length !== p.count)
      throw new Error(`probe ${p.label}: kept ${p.hits.length} of ${p.count} hits; raise keep or shorten the run`);
    for (const h of p.hits)
      hits.push({
        label: p.label,
        icount: h.icount,
        task: num(h.task),
        ipl: h.ipl,
        words: h.words.map(num),
        stack: h.stack.map(num),
      });
  }
  hits.sort((a, b) => a.icount - b.icount);
  return { hits, counts, byTask };
}
