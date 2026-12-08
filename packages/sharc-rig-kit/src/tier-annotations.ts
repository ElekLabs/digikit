/**
 * A report of what a native tier did per root, as `dk.profile/1` annotations (series `emu.sharc.tier`, `emu.sharc.tier.exit` and
 * `emu.sharc.tier.decline`; fields in docs/INSTRUMENTATION.md "Annotation series"). The input is plain data from whichever engine
 * produced it; the profile model knows nothing of the tier. A producer without one (a device) emits no annotations.
 */
import type { Annotation } from './profile.ts';

export interface TierExitData {
  pc: number;
  kind: string;
  count: number;
  insns: number;
  gapInsns: number;
}

export interface TierRootData {
  pc: number;
  tier: 'built' | 'refused' | 'untried';
  /** why the build was refused */
  reason?: string;
  calls: number;
  insns: number;
  /** calls handed back to the interpreter, by kind (`shape`, `req`, `window`, `budget`, `exit0`) */
  declined: readonly { kind: string; count: number }[];
  /** entry requirement failures by class */
  declineReasons: readonly (readonly [reason: string, count: number])[];
  exits: readonly TierExitData[];
}

export interface TierReportData {
  roots: readonly TierRootData[];
}

/** `sharc.tier_report` as the daemon answers it (docs/CONTROL.md). */
export interface TierWire {
  fast: boolean;
  cov: boolean;
  roots: {
    pc: number;
    state: 'built' | 'refused' | 'untried';
    reason: string | null;
    calls: number;
    insns: number;
    declined: Record<string, number>;
    decline_reasons: [string, number][];
    exits: { pc: number; kind: string; count: number; insns: number; gap_insns: number }[];
  }[];
}

/** The daemon's answer as plain data; `undefined` for a DSP without a fast tier or for no answer. */
export function tierReportFromDaemon(wire: TierWire | undefined): TierReportData | undefined {
  if (!wire?.fast) return undefined;
  return {
    roots: wire.roots.map((r) => ({
      pc: r.pc,
      tier: r.state,
      ...(r.reason === null ? {} : { reason: r.reason }),
      calls: r.calls,
      insns: r.insns,
      declined: Object.entries(r.declined).map(([kind, count]) => ({ kind, count })),
      declineReasons: r.decline_reasons,
      exits: r.exits.map((e) => ({ pc: e.pc, kind: e.kind, count: e.count, insns: e.insns, gapInsns: e.gap_insns })),
    })),
  };
}

export const TIER_SERIES = 'emu.sharc.tier';
export const TIER_EXIT_SERIES = 'emu.sharc.tier.exit';
export const TIER_DECLINE_SERIES = 'emu.sharc.tier.decline';

export function tierAnnotations(report: TierReportData): Annotation[] {
  const out: Annotation[] = [];
  for (const r of report.roots) {
    out.push({
      cpu: 'sharc',
      series: TIER_SERIES,
      addr: r.pc,
      fields: {
        tier: r.tier,
        ...(r.reason === undefined ? {} : { reason: r.reason }),
        calls: r.calls,
        insns: r.insns,
        ...Object.fromEntries(r.declined.map((d) => [`declined_${d.kind}`, d.count])),
      },
    });
    for (const [reason, count] of r.declineReasons)
      out.push({ cpu: 'sharc', series: TIER_DECLINE_SERIES, addr: r.pc, fields: { reason, count } });
    for (const e of r.exits)
      out.push({
        cpu: 'sharc',
        series: TIER_EXIT_SERIES,
        addr: e.pc,
        fields: { root: r.pc, kind: e.kind, count: e.count, insns: e.insns, gap_insns: e.gapInsns },
      });
  }
  return out;
}

/**
 * What a producer adds to its profile for the tier report: the annotation series when it has a report, otherwise one metric that says
 * why there is none (a device, or a DSP without a fast tier). Consumers read the series as extras and never need them.
 */
export function tierSeries(report: TierReportData | undefined): {
  annotations: Annotation[];
  metrics: { name: string; unit: string; na_reason: string }[];
} {
  if (report) return { annotations: tierAnnotations(report), metrics: [] };
  return {
    annotations: [],
    metrics: [
      {
        name: TIER_SERIES,
        unit: 'rows',
        na_reason:
          'emulator only: no SHARC fast-tier report from this producer (a device, or an emulator without the fast tier)',
      },
    ],
  };
}
