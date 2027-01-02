// The stage profile's input and rows (packages/dkprof `stage`, docs/design/stage-profile.md). dkprof.wasm reads the chain file and the port's
// `dsp/stage` file and adds the counts up; this file only fetches the two texts and lists the rows (or the reason there are none) for a table.
import type { ProfileReportRequest } from '@digi/dk-session/dkprof';

/** The `stages` request of `dp_profile_report`: the texts of the chain file and of the port's `dsp/stage` file, or the reason there are none. */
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
  rows: ({
    stage: string;
    part: string;
    /** The nodes of the topology that share this sum (`[[topology.node]]`); none for a part that `outside` explains. */
    nodes?: string[];
    outside?: string;
  } & Counts)[];
  unassigned: Counts;
  total: Counts;
}

/** What the stage section of a SHARC report shows: the rows, or why there are none. `undefined` when no stage table was asked for. */
export type StageView =
  { rows: (Counts & { label: string; detail: string })[]; calibrationNote?: string } | { unavailable: string };

/** The stage section of a report: its table with the calibration note, or the reason of `stages_unavailable`. */
export function stageView(report: {
  stages?: StageReport;
  stagesUnavailable?: string;
  calibrationNote?: string;
}): StageView | undefined {
  if (report.stagesUnavailable !== undefined) return { unavailable: report.stagesUnavailable };
  if (!report.stages)
    return report.calibrationNote ? { unavailable: `calibration not applied: ${report.calibrationNote}` } : undefined;
  return {
    rows: stageRows(report.stages),
    ...(report.calibrationNote ? { calibrationNote: report.calibrationNote } : {}),
  };
}

/** The rows of a stage report as table rows: the parts in table order, then what no part holds, then the total. */
export function stageRows(stages: StageReport): (Counts & { label: string; detail: string })[] {
  const row = (c: Counts, label: string) => ({ ...c, label, detail: stageDetail(c) });
  return [
    ...stages.rows.map((r) => {
      // what the sum covers: the nodes that share it, or why it is in none
      const covers = r.outside ?? r.nodes?.join(', ');
      const shown = row(r, `${r.stage} · ${r.part}`);
      return covers ? { ...shown, detail: `${shown.detail} · ${covers}` } : shown;
    }),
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
 * firmware with that hash. The files are passed on as text; what cannot be had is a reason in the input (`unavailable`, or a file that is
 * missing), which dkprof puts in the report.
 */
export async function stageInputOf(
  profile: { target?: string; sha256?: string },
  devices: readonly StageDevice[],
  files: StageFiles,
): Promise<StageInput> {
  const device = devices.find((d) => d.id === profile.target);
  if (!device) {
    const name = profile.target ?? 'this profile';
    return { device: name, unavailable: `no device ${name} in the registry` };
  }
  const firmware = device.firmware.find((f) => [f.sha256, f.boot?.mainSha256].includes(profile.sha256?.toLowerCase()));
  if (!firmware) return { device: device.id, unavailable: `no ${device.id} firmware with the hash of this profile` };
  const name = `${device.id}-${firmware.version}`;
  try {
    const [chain, port] = await Promise.all([files.chain(device.stem), files.stage(name)]);
    return { device: name, chain, port };
  } catch (e) {
    return {
      device: name,
      unavailable: `the stage files of ${name} did not read: ${e instanceof Error ? e.message : String(e)}`,
    };
  }
}
