import type { Cpu, DkProf } from '@digi/dk-session/dkprof';
import type { CodeAddress } from '@digi/dk-session/code-address';
import { stageView, type StageInput, type StageReport } from '@digi/workbench-core/profile/stage-table.ts';
import type { Host } from '@digi/workbench-core/host/host.ts';
import {
  readProfileHotspots,
  resolveProfileHotspots,
  verifiedProfileMaps,
  type Hotspot,
  type ProfileHotspots,
} from '@digi/workbench-core/profile/hotspots.ts';

export { sampledPcs, type Hotspot } from '@digi/workbench-core/profile/hotspots.ts';

export interface SavedProfile extends ProfileHotspots {
  document: unknown;
}

export function readSavedProfile(doc: unknown): SavedProfile {
  return { ...readProfileHotspots(doc), document: doc };
}

interface SharcCostRow {
  self_count: number;
  per_block?: number;
  share: number;
}

interface SharcCosts {
  functions: (SharcCostRow & { name: string; module?: string; layer?: string })[];
  loops?: (SharcCostRow & { function?: string; module: string; start: number; end: number; count: string })[];
  stages?: StageReport;
  /** Why the report has no stage table, and why the calibration gave no estimate (`stages_unavailable`, `calibration_note` of the report). */
  stagesUnavailable?: string;
  calibrationNote?: string;
}

export interface SavedEvidence {
  pcs: SavedProfile['pcs'];
  /** The stock hash of the firmware the capture was made in. */
  release?: string;
  /** Why the names or the report could not be had; the raw PCs are still shown. */
  error?: string;
  sharc?: SharcCosts & { unit: string };
}

type ProfileReader = Pick<DkProf, 'addrLookup'> & Partial<Pick<DkProf, 'profileReport'>>;

export async function resolveSavedHotspots(
  profile: SavedProfile,
  symbols?: Pick<NonNullable<Host['symbols']>, 'maps'>,
  prof?: () => Promise<ProfileReader>,
  library?: Pick<Host['library'], 'readMaps'>,
  extras: { stages?: StageInput; calibration?: unknown } = {},
): Promise<SavedEvidence> {
  const { sha256, pcs, target, moduleHashes, rig } = profile;
  const result: SavedEvidence = { pcs, release: sha256 };
  if ((!sha256 && !rig) || !prof || !(pcs.cf.length || pcs.sharc.length)) return result;
  try {
    const [maps, modules] = await Promise.all([
      sha256 ? (symbols?.maps(sha256) ?? []) : [],
      sha256 && target && moduleHashes.length
        ? (library?.readMaps(target).then(({ modules }) => modules.map(({ json }) => JSON.parse(json))) ?? [])
        : [],
    ]);
    const verified = verifiedProfileMaps(profile, [...maps, ...modules]);
    if (!verified.length) return result;
    const reader = await prof();
    result.pcs = resolveProfileHotspots(profile, verified, reader);
    if (pcs.sharc.length && reader.profileReport) {
      const report = reader.profileReport({
        profile: profile.document,
        maps: verified,
        analyses: rig?.analyses,
        stages: extras.stages,
        calibration: extras.calibration,
        top: 8,
      }) as {
        unit: string;
        stages_unavailable?: string;
        calibration_note?: string;
        series: (SharcCosts & { cpu: string; series: string })[];
      };
      const sharc = report.series.find((row) => row.cpu === 'sharc' && row.series === 'pc');
      if (sharc)
        result.sharc = {
          ...sharc,
          unit: report.unit,
          stagesUnavailable: report.stages_unavailable,
          calibrationNote: report.calibration_note,
        };
    }
  } catch (e) {
    // The raw PCs (or the named ones, if only the aggregate report failed) stay; the view says what failed.
    result.error = e instanceof Error ? e.message : String(e);
  }
  return result;
}

/** The stage section of a SHARC report: the rows (a part per row, then unassigned and the total) or the reason there are none. */
export const stageSection = (costs: SharcCosts) => stageView(costs);

/** The address of a sampled row, for a link to its function. */
export function hotspotAddress(row: Hotspot, cpu: Cpu, release?: string): CodeAddress {
  const module = row.owner && row.owner !== 'firmware' && row.owner !== 'runtime' ? row.owner : undefined;
  return { cpu, addr: row.addr, release, name: row.name, module };
}

export const fmtPct = (share: number) => `${(share * 100).toFixed(share > 0 && share < 0.001 ? 2 : 1)}%`;
