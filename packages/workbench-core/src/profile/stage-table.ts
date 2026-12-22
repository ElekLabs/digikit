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
  est_cycles?: number;
  pct_of_block?: number;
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
export function stageRows(stages: StageReport): (Counts & { label: string; detail: string })[] {
  const row = (c: Counts, label: string) => ({ ...c, label, detail: stageDetail(c) });
  return [
    ...stages.rows.map((r) => row(r, `${r.stage} · ${r.part}`)),
    row(stages.unassigned, 'unassigned'),
    row(stages.total, 'total'),
  ];
}

/** The share of the series; with a calibration also the estimated cycles per block and the share of a block (dkprof computed both). */
function stageDetail(c: Counts): string {
  const parts = [`${c.share.toFixed(1)} %`];
  if (c.est_cycles !== undefined) parts.push(`${Math.round(c.est_cycles)} cyc/blk`);
  if (c.pct_of_block !== undefined) parts.push(`${c.pct_of_block.toFixed(2)} % of block`);
  return parts.join(' · ');
}

/** Where the files of the stage profile come from: the chain file of a device stem and the `dsp/stage` concern of a port. A fake in tests, Vite chunks in the app. */
export interface StageFiles {
  chain(stem: string): Promise<string | undefined>;
  stage(portId: string): Promise<string | undefined>;
}

/** The devices of the registry that the stage input needs: the file stem and the firmware versions by hash. */
export interface StageDevice {
  id: string;
  stem: string;
  firmware: readonly { version: string; sha256: string; boot?: { mainSha256: string } }[];
}

/**
 * The stage input of a saved profile, by the device it was recorded on (`target`) and the firmware hash. The port is `<device>-<version>` of the
 * firmware with that hash. `undefined` when the device, the firmware or either file is not known: the report then has no stage rows.
 */
export async function stageInputOf(
  profile: { target?: string; sha256?: string },
  devices: readonly StageDevice[],
  files: StageFiles,
): Promise<StageInput | undefined> {
  const device = devices.find((d) => d.id === profile.target);
  const firmware = device?.firmware.find((f) => [f.sha256, f.boot?.mainSha256].includes(profile.sha256?.toLowerCase()));
  if (!device || !firmware) return undefined;
  const [chain, stage] = await Promise.all([files.chain(device.stem), files.stage(`${device.id}-${firmware.version}`)]);
  return chain && stage ? stageInput(chain, stage) : undefined;
}
