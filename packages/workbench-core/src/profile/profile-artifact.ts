import { BLOCKS_PER_SECOND, type DkSession, type DspStats } from '@digi/dk-session';
import type { TraceMarker } from './trace.ts';

// The `dk.profile/1` artifact (docs/INSTRUMENTATION.md "Profiles"), built from what the sources answer: the runtime spans of the debug module
// (dk-session `profileAll`), `cf.profile` and `sharc.profile` of the emulator. One builder for `wb profile ...` (tools/devtools/wb_prof.mjs) and
// the Profile pane (apps/desktop/ui/src/profile-backend.ts), so both write the same file. No DOM, no Tauri. Host tests: tests/profile-artifact.test.ts.

/** One span of the artifact: the owner id of the runtime, its kind and name, and its counters in ticks of the span clock. */
export interface SpanOut {
  owner: number;
  kind: 'module' | 'phase' | 'poll';
  name: string;
  calls: number;
  sum_ticks: number;
  max_ticks: number;
}

export interface SpansPart {
  spans: SpanOut[];
  span_clock_hz: number;
  /** Ticks of the span clock the counters were gathered over; `sum_ticks / span_elapsed_ticks` is the share of the CPU. */
  span_elapsed_ticks: number;
}

/** What `sharc.profile` answers (docs/CONTROL.md). */
export interface SharcAnswer {
  clock: unknown;
  blocks: number;
  icount: number;
  idle_skipped: number;
  counted: { fast: number; block: number; interpreted: number };
  /** The engine's tier totals since the DSP worker started: explains a zero in `counted`. */
  engine_tiers?: { fast: number; block: number; interpreted: number; idle_skipped: number; traps: number };
  /** Host cost of the DSP worker thread since the start (the counters of `coupled-run`); a counter the host lacks is null (a real 0 is 0). */
  host?: { cpu_ns: number | null; cycles: number | null; insns: number | null };
  raw: unknown[];
  /** New runtimes (firmware loads, restarts) the daemon started again since Start: the counts cover only the time since the last one. */
  restarts?: number;
}

/** What `cf.profile` answers: cumulative tables, so a recording is the difference of two answers. */
export interface CfAnswer {
  pc_samples?: [string, number][];
  idle_pc?: [string, number][];
  exit_pcs?: [string, number][];
  paths: { path: string; instructions?: number; calls?: number; host_ns?: number }[];
  /** As `SharcAnswer.restarts`. */
  restarts?: number;
  /** The core the counts belong to (`main` when absent, from a daemon that predates the selector). */
  core?: 'main' | 'peer';
  /** Peer only: instructions since the core started and in its frame handler. */
  icount?: number;
  frames_taken?: number;
  isr_instructions?: number;
  isr_max?: number;
}

export interface Metric {
  name: string;
  value?: number;
  unit: string;
  na_reason?: string;
}

/** A part of an artifact that comes from one source. */
export interface Part {
  clock: { source: string; unit: string; sampling: string };
  raw: unknown[];
  metrics: Metric[];
  loss: { series: string; reason: string }[];
  overhead: Metric[];
}

export const CF_PATHS = ['ram_clear', 'run_fast', 'step_once', 'idle_skip'];

/** The spans of `profileAll` (or of an owner table) as the artifact's `spans`. `nameOf` gives each span its name. */
export function spansPart(
  all: {
    hz: number;
    elapsedTicks: bigint;
    spans: { kind: 'module' | 'phase' | 'poll'; index: number; calls: number; sumTicks: bigint; maxTicks: number }[];
  },
  nameOf: (s: { kind: 'module' | 'phase' | 'poll'; index: number }) => string,
): SpansPart {
  return {
    span_clock_hz: all.hz,
    span_elapsed_ticks: Number(all.elapsedTicks),
    spans: all.spans.map((s) => ({
      owner: s.kind === 'module' ? s.index : s.kind === 'phase' ? 0x100 | s.index : 0x200 | s.index,
      kind: s.kind,
      name: nameOf(s),
      calls: Number(s.calls),
      sum_ticks: Number(s.sumTicks),
      max_ticks: Number(s.maxTicks),
    })),
  };
}

/**
 * What the emulator's host spent on the DSP over the window: the CPU time, cycles and instructions of the DSP worker thread (`host.dsp.cpu`,
 * `host.dsp.cycles`, `host.dsp.insns`) and the emulated audio seconds they paid for (`audio.seconds`), so a reader forms rates per audio second.
 * A counter the host does not give (null or absent) is N/A with the reason, never zero; a real 0 stays 0. A device has no such host: `buildProfile` marks these N/A.
 */
export function hostMetrics(a: SharcAnswer): Metric[] {
  const h = a.host;
  const na = (name: string, unit: string, why: string): Metric => ({ name, unit, na_reason: why });
  const some = (name: string, unit: string, v: number | null | undefined, why: string): Metric =>
    v === null || v === undefined ? na(name, unit, why) : { name, value: v, unit };
  const why = h ? undefined : 'the daemon did not report the DSP worker thread (older daemon)';
  return [
    some('host.dsp.cpu', 'ns', h?.cpu_ns, why ?? 'the host has no per-thread CPU clock'),
    some('host.dsp.cycles', 'cycles', h?.cycles, why ?? 'the host gives no per-thread cycle counter (macOS only)'),
    some('host.dsp.insns', 'insn', h?.insns, why ?? 'the host gives no per-thread instruction counter (macOS only)'),
    { name: 'audio.seconds', value: a.blocks / BLOCKS_PER_SECOND, unit: 's' },
  ];
}

/** The same metrics on a target with no host to measure (a device): every one N/A with its reason. */
export function deviceHostMetrics(): Metric[] {
  const none = 'the device has no host CPU';
  return [
    { name: 'host.dsp.cpu', unit: 'ns', na_reason: none },
    { name: 'host.dsp.cycles', unit: 'cycles', na_reason: none },
    { name: 'host.dsp.insns', unit: 'insn', na_reason: none },
    { name: 'audio.seconds', unit: 's', na_reason: 'the device reports no emulated audio blocks' },
  ];
}

/** The DSP counts of `sharc.profile`. */
export function sharcPart(a: SharcAnswer): Part {
  return {
    clock: a.clock as Part['clock'],
    raw: a.raw,
    metrics: [
      { name: 'sharc.blocks', value: a.blocks, unit: 'blocks' },
      { name: 'sharc.insn.executed', value: a.icount, unit: 'insn' },
      { name: 'sharc.insn.idle_skipped', value: a.idle_skipped, unit: 'insn' },
      { name: 'sharc.insn.counted.fast', value: a.counted.fast, unit: 'insn' },
      { name: 'sharc.insn.counted.block', value: a.counted.block, unit: 'insn' },
      { name: 'sharc.insn.counted.interpreted', value: a.counted.interpreted, unit: 'insn' },
      ...hostMetrics(a),
      {
        name: 'sharc.coverage',
        unit: 'ratio',
        na_reason:
          'sharc.insn.executed and the per-PC counts do not reconcile in the DN2 proof run (open, profiling plan P4)',
      },
    ],
    loss: [],
    overhead: [
      {
        name: 'sharc-profile.feature',
        unit: 'ratio',
        na_reason: 'not measured: needs a paired run without the feature',
      },
    ],
  };
}

/** Rows `[hex pc, weight]` of two reports as counters of the difference. Rows that fell out of the top-N of the later report are lost. */
export function deltaRows(
  before: [string, number][] | undefined,
  after: [string, number][] | undefined,
  series: string,
): { cpu: 'cf'; addr: number; count: number; series: string }[] {
  const base = new Map((before ?? []).map(([pc, w]) => [pc, w]));
  return (after ?? [])
    .map(([pc, w]) => ({ cpu: 'cf' as const, addr: Number(pc), count: w - (base.get(pc) ?? 0), series }))
    .filter((r) => r.count > 0);
}

/** The ColdFire counts of `cf.profile`: the difference of `after` and `before` (an empty `before` is the state since boot). */
export function cfPart(before: CfAnswer | undefined, after: CfAnswer): Part {
  const b = before ?? { paths: [] };
  const metrics: Metric[] = [];
  for (const p of CF_PATHS) {
    const a = after.paths.find((x) => x.path === p) ?? { path: p };
    const o = b.paths.find((x) => x.path === p) ?? { path: p };
    metrics.push(
      { name: `path.${p}.instructions`, value: (a.instructions ?? 0) - (o.instructions ?? 0), unit: 'insn' },
      { name: `path.${p}.calls`, value: (a.calls ?? 0) - (o.calls ?? 0), unit: 'calls' },
      { name: `path.${p}.host_ns`, value: (a.host_ns ?? 0) - (o.host_ns ?? 0), unit: 'ns' },
    );
  }
  return {
    clock: {
      source: 'emu.cf.insn',
      unit: 'insn',
      sampling:
        'pc: every 64 insns in run_fast, every insn in step_once; idle_pc: weighted by insns skipped; exit_pc: run_fast exits (a count of exits, not insns)',
    },
    raw: [
      ...deltaRows(b.pc_samples, after.pc_samples, 'pc'),
      ...deltaRows(b.idle_pc, after.idle_pc, 'idle_pc'),
      ...deltaRows(b.exit_pcs, after.exit_pcs, 'exit_pc'),
    ],
    metrics,
    loss: [
      {
        series: 'all',
        reason:
          'cf.profile keeps the 400 heaviest rows of its cumulative tables; rows that fell out of the later report are lost from the difference',
      },
    ],
    overhead: [
      {
        name: 'cf-profile.feature',
        unit: 'ratio',
        na_reason: 'not measured: needs a paired run without the feature',
      },
    ],
  };
}

/** The header of the DSP stats window of a capture (`dk.profile/1` `dsp`): `unit` is `cycles` on a device and `insn` on the emulator. */
export interface DspHeader {
  unit: string;
  blocks: number;
  max_stock_block_delta: number;
  overruns: number;
}

/** One DSP dispatch row (`dsp_rows`): 0 to 7 machines, 8 to 15 effects. */
export interface DspRowOut {
  row: number;
  kind: 'machine' | 'effect';
  calls: number;
  sum_cycles: number;
  max_call: number;
  max_block: number;
}

/** The newest complete DSP stats sweep, in the target's native counter unit. */
export function dspStatsPart(sweep: DspStats['sweep'], unit: string): BuildInput['dsp'] {
  if (!sweep) return undefined;
  return {
    header: { unit, blocks: sweep.blocks, max_stock_block_delta: sweep.maxStockBlockDelta, overruns: sweep.overruns },
    rows: sweep.rows
      .filter((x) => x.calls > 0 || x.maxBlock > 0)
      .map((x) => ({
        row: x.row,
        kind: x.kind,
        calls: x.calls,
        sum_cycles: Number(x.sumCycles),
        max_call: x.maxCall,
        max_block: x.maxBlock,
      })),
  };
}

export interface BuildInput {
  run: Record<string, unknown>;
  cf?: Part;
  sharc?: Part;
  spans?: SpansPart;
  traceError?: string;
  trace?: Awaited<ReturnType<DkSession['profileTrace']>> & { markers?: TraceMarker[] };
  /** The DSP stats window of the capture (calibration runs). */
  dsp?: { header: DspHeader; rows: DspRowOut[] };
  /** Names the markers (`record.start` at 0 is always there when a part is given). */
  markers?: { name: string; at: number }[];
  /** A producer's optional extras (series of its own, and the metrics that say why it has none): they ride along, nothing reads them. */
  extras?: { annotations: readonly unknown[]; metrics: readonly Metric[] };
}

/**
 * One artifact from the sources that ran. One source gives its clock as it is; with two, the clock names both (the units are the same, instructions).
 * Spans alone have the clock `runtime.span`.
 */
export function buildProfile(i: BuildInput): Record<string, unknown> {
  const parts = [i.cf, i.sharc].filter((p): p is Part => p !== undefined);
  const clock =
    parts.length === 0
      ? {
          source: 'runtime.span',
          unit: 'tick',
          sampling: 'runtime span counters (calls, sum and max of ticks)',
        }
      : parts.length === 1
        ? parts[0]!.clock
        : {
            source: parts.map((p) => p.clock.source).join('+'),
            unit: parts[0]!.clock.unit,
            sampling: parts.map((p) => `${p.clock.source}: ${p.clock.sampling}`).join(' | '),
          };
  const spans = i.spans && i.spans.spans.length > 0 ? i.spans : undefined;
  const onDevice = typeof i.run.id === 'string' && i.run.id.startsWith('dev-');
  const host = !i.sharc && onDevice ? deviceHostMetrics() : [];
  return {
    schema: 'dk.profile/1',
    run: i.run,
    clock,
    raw: parts.flatMap((p) => p.raw),
    metrics: [...parts.flatMap((p) => p.metrics), ...host, ...(i.extras?.metrics ?? [])],
    markers: i.markers ?? (parts.length > 0 ? [{ name: 'record.start', at: 0 }] : []),
    loss: [...parts.flatMap((p) => p.loss), ...(i.traceError ? [{ series: 'trace', reason: i.traceError }] : [])],
    overhead: parts.flatMap((p) => p.overhead),
    ...(i.extras?.annotations.length ? { annotations: i.extras.annotations } : {}),
    ...(spans ? spans : {}),
    ...(i.trace ? { trace: i.trace } : {}),
    ...(i.dsp ? { dsp: i.dsp.header, dsp_rows: i.dsp.rows } : {}),
  };
}

/** A run id like `emu-20261115T120000`. */
export function runId(prefix: 'emu' | 'dev', now: Date): string {
  return `${prefix}-${now.toISOString().replace(/[-:]/g, '').slice(0, 15)}`;
}
