// What a module costs, from the counters of one voice (docs/INSTRUMENTATION.md "Module cost"): the decisions between a `dkprof` report or a calibration capture
// and the numbers a module author reads. Pure functions over JSON; the producers (the SHARC-only rig, the calibration run of the emulator) and the printing
// are tools/devtools/module_cost.ts. Credit of a pc to a module is dkprof's (the load table and the module's address map); this file reads its owner rows.
// Host tests: tests/module-cost.test.ts.
import { observedDispatch, type CalProfileDoc } from './calibration-view.ts';
import type { SharcAnswer } from './profile-artifact.ts';

/** The part of a `dkprof` report of a `dk.profile/1` that the cost reads (`series` `pc` of the CPU `sharc`). */
export interface PcReport {
  blocks?: number;
  series?: {
    series?: string;
    cpu?: string;
    owners?: { owner: string; self_count: number }[];
    functions?: { name: string; module?: string; self_count: number }[];
    loops?: {
      module?: string;
      function?: string;
      depth: number;
      start: number;
      end: number;
      count?: string;
      self_count: number;
    }[];
  }[];
}

export interface Named {
  name: string;
  /** Instructions per block. */
  per_block: number;
  /** Share of the module's own instructions, percent. */
  share: number;
}

/** What a module's own code took, per block, over the blocks of a profile. */
export interface ModuleCredit {
  blocks: number;
  /** Instructions credited to the module by its owner row; zero when the profile has none. */
  insn: number;
  per_block: number;
  /** Instructions per block of every other owner (the runtime adapter, the firmware): not the module's. */
  others_per_block: number;
  functions: Named[];
  loops: Named[];
}

const perBlockOf = (n: number, blocks: number) => (blocks > 0 ? n / blocks : 0);

/**
 * The module's instructions in a report of `blocks` blocks: its owner row, and the functions and DO loops of its own code, hottest first (`top` of each).
 * A loop's row is its own instructions, not those of an inner loop.
 */
export function moduleCredit(report: PcReport, moduleId: string, top = 8): ModuleCredit {
  const blocks = report.blocks ?? 0;
  const pc = report.series?.find((s) => s.cpu === 'sharc' && s.series === 'pc');
  const own = pc?.owners?.find((o) => o.owner === moduleId)?.self_count ?? 0;
  const others = (pc?.owners ?? []).filter((o) => o.owner !== moduleId).reduce((a, o) => a + o.self_count, 0);
  const named = (rows: { name: string; self_count: number }[]): Named[] =>
    rows
      .filter((r) => r.self_count > 0)
      .toSorted((a, b) => b.self_count - a.self_count)
      .slice(0, top)
      .map((r) => ({
        name: r.name,
        per_block: perBlockOf(r.self_count, blocks),
        share: own > 0 ? (100 * r.self_count) / own : 0,
      }));
  return {
    blocks,
    insn: own,
    per_block: perBlockOf(own, blocks),
    others_per_block: perBlockOf(others, blocks),
    functions: named((pc?.functions ?? []).filter((f) => f.module === moduleId)),
    loops: named(
      (pc?.loops ?? [])
        .filter((l) => l.module === moduleId)
        .map((l) => ({
          name: `${l.function ?? '?'} depth ${l.depth} +0x${l.start.toString(16)}..+0x${l.end.toString(16)} count ${l.count ?? '?'}`,
          self_count: l.self_count,
        })),
    ),
  };
}

/** Instructions per sample per voice: a block renders `framesPerBlock` samples for each of `voices` voices. */
export function perSamplePerVoice(perBlock: number, framesPerBlock: number, voices: number): number {
  return perBlock / (framesPerBlock * Math.max(1, voices));
}

/** A module's instructions per block against the budget of the device (`patchkit budget`): percent of what one voice may take, and of the whole headroom. */
export function budgetShare(perBlock: number, budget: { voice_block: number; headroom: number }) {
  return {
    voice_block: budget.voice_block,
    headroom: budget.headroom,
    pct_of_voice_block: budget.voice_block > 0 ? (100 * perBlock) / budget.voice_block : null,
    pct_of_headroom: budget.headroom > 0 ? (100 * perBlock) / budget.headroom : null,
  };
}

/** A DSP row of the runtime's own stats, averaged over the captures of a case. */
export interface EmuRow {
  row: number;
  kind: string;
  /** Instructions per block (the emulator counts instructions: `sum_cycles` of the row over the blocks of the window). */
  per_block: number;
  calls: number;
  max_call: number;
  max_block: number;
}

/**
 * The rows of the module in captures of its case: the rows the run's dispatch table names for the module and that had calls. Per-block and calls are means
 * over the captures, the maxima are the largest.
 */
export function moduleRows(captures: readonly CalProfileDoc[], moduleId: string): EmuRow[] {
  const byRow = new Map<string, EmuRow[]>();
  for (const c of captures) {
    const blocks = c.dsp?.blocks ?? 0;
    for (const o of observedDispatch(c)) {
      if (o.module !== moduleId) continue;
      const key = `${o.kind}:${o.row}`;
      const list = byRow.get(key) ?? [];
      list.push({
        row: o.row,
        kind: o.kind ?? 'machine',
        per_block: perBlockOf(o.sum_cycles ?? 0, blocks),
        calls: o.calls,
        max_call: o.max_call,
        max_block: o.max_block,
      });
      byRow.set(key, list);
    }
  }
  return [...byRow.values()].map((rows) => ({
    row: rows[0]!.row,
    kind: rows[0]!.kind,
    per_block: mean(rows.map((r) => r.per_block)),
    calls: mean(rows.map((r) => r.calls)),
    max_call: Math.max(...rows.map((r) => r.max_call)),
    max_block: Math.max(...rows.map((r) => r.max_block)),
  }));
}

export const mean = (xs: readonly number[]): number => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : 0);

/**
 * The tiers of the emulator over a window. `counted` and `engine_tiers` are those of the whole DSP (stock firmware included): `sharc.profile` keeps the
 * tier of a dispatch only in these totals, not per pc, so the module's own code has no tier split; its credited instructions are given against `counted`.
 */
export interface TierSplit {
  counted: SharcAnswer['counted'];
  engine_tiers?: SharcAnswer['engine_tiers'];
  /** Sum of `counted`. */
  counted_total: number;
  /** The module's credited instructions as a share of `counted_total`, percent. */
  module_share_of_counted: number;
  /** Always null here: the per-pc rows do not say which tier executed them. */
  module_tiers: null;
}

export function tierSplit(a: SharcAnswer, moduleInsn: number): TierSplit {
  const total = a.counted.fast + a.counted.block + a.counted.interpreted;
  return {
    counted: a.counted,
    ...(a.engine_tiers ? { engine_tiers: a.engine_tiers } : {}),
    counted_total: total,
    module_share_of_counted: total > 0 ? (100 * moduleInsn) / total : 0,
    module_tiers: null,
  };
}

/**
 * The host cost of the DSP over a window as rates per emulated audio second, from the metrics of a `sharcPart` (`host.dsp.*`, `audio.seconds`).
 * A rate whose counter the host lacks is null.
 */
export interface HostRates {
  audio_s: number;
  cpu_ns_per_audio_s: number | null;
  cycles_per_audio_s: number | null;
  insns_per_audio_s: number | null;
}

export function hostRates(metrics: readonly { name: string; value?: number }[]): HostRates {
  const get = (n: string) => metrics.find((m) => m.name === n)?.value;
  const audio = get('audio.seconds') ?? 0;
  const per = (n: string) => {
    const v = get(n);
    return v !== undefined && audio > 0 ? v / audio : null;
  };
  return {
    audio_s: audio,
    cpu_ns_per_audio_s: per('host.dsp.cpu'),
    cycles_per_audio_s: per('host.dsp.cycles'),
    insns_per_audio_s: per('host.dsp.insns'),
  };
}
