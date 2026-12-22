// The stage profile's input and rows (packages/dkprof `stage`, docs/design/stage-profile.md). dkprof.wasm adds the counts up; this file only reads the
// two tables that name the parts: the chain file (`[[chain.stage.part]]`) and the port folder of the image (the resolved anchors of `ports/fw/dsp/stage.toml`),
// and lists the rows of the answer for a table.
import type { ProfileReportRequest } from '@digi/dk-session/dkprof';
import { parse as parseToml } from 'smol-toml';

/** The `stages` request of `dp_profile_report`: the parts of the device and the anchors its image resolves. */
export type StageInput = NonNullable<ProfileReportRequest['stages']>;

interface Counts {
  self_count: number;
  share: number;
  per_block?: number;
}

/** `stages` of a SHARC series of the report (`dkprof::stage::StageReport`). */
export interface StageReport {
  rows: ({ stage: string; part: string } & Counts)[];
  unassigned: Counts;
  total: Counts;
}

const list = (v: unknown): Record<string, unknown>[] => (Array.isArray(v) ? (v as Record<string, unknown>[]) : []);

/**
 * The stage input of one image. `chainToml` is `devices/<stem>-chain.toml`, `portText` the whole port of the image (`portText(id)` of packages/devices).
 * Only the anchors that the parts name are passed on. A part that names an anchor the port does not hold is dkprof's error, not ours.
 */
export function stageInput(chainToml: string, portText: string): StageInput {
  const chain = (parseToml(chainToml) as { chain?: { stage?: unknown } }).chain;
  const parts = list(chain?.stage).flatMap((stage) =>
    list(stage.part).map((part) => ({
      stage: String(stage.id),
      id: String(part.id),
      fns: (part.fns as string[]) ?? [],
    })),
  );
  const named = new Set(parts.flatMap((p) => p.fns));
  const anchors = list((parseToml(portText) as { anchor?: unknown }).anchor)
    .filter((a) => named.has(String(a.name)))
    .map((a) => ({ name: String(a.name), pm: Number(a.pm), len: Number(a.len) }));
  return { parts, anchors };
}

/** The rows of a stage report as table rows: the parts in table order, then what no part holds, then the total. */
export function stageRows(stages: StageReport): (Counts & { label: string; detail?: string })[] {
  return [
    ...stages.rows.map((r) => ({ ...r, label: `${r.stage} · ${r.part}` })),
    { ...stages.unassigned, label: 'unassigned' },
    { ...stages.total, label: 'total' },
  ];
}
