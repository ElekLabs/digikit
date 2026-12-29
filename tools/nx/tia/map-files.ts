// The coverage map on disk (`out/coverage-map/<dev>/<id>.json`, written by tools/devtools/coverage_map.ts, the one writer): read as entries.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';

/**
 * Where the map of a worktree lives: `out/coverage-map/<worktree name>` (a gate with DIGI_GATE_COVERAGE, `mise run tia:record`, writes it; coverage_map.ts uses
 * the same path by default). `out/` is shared by the lanes, and a map holds the commit its gate ran on, so each lane keeps its own.
 * DIGI_COVERAGE_MAP names another directory.
 */
export const mapDir = (root: string, env: Record<string, string | undefined> = process.env): string =>
  env.DIGI_COVERAGE_MAP ?? join(root, 'out/coverage-map', basename(root));

/** One entry of the coverage map, as written by coverage_map.ts: the files a device test ran, by content hash and old-side line. */
export interface CoverageMapEntry {
  test: string;
  commit: string;
  device: string;
  incomplete?: string[];
  files: Record<string, { sha256: string; lines: number[] }>;
  [field: string]: unknown;
}

/** Every entry of the map; an unreadable file is skipped (a half-written map must not break a gate). */
export const readMap = (dir: string): CoverageMapEntry[] => {
  if (!existsSync(dir)) return [];
  const entries: CoverageMapEntry[] = [];
  for (const dev of readdirSync(dir, { withFileTypes: true }).filter((d) => d.isDirectory() && !d.name.startsWith('.')))
    for (const f of readdirSync(join(dir, dev.name)).filter((n) => n.endsWith('.json'))) {
      try {
        const e = JSON.parse(readFileSync(join(dir, dev.name, f), 'utf8')) as Partial<CoverageMapEntry>;
        if (typeof e.test === 'string' && typeof e.commit === 'string' && e.files && typeof e.files === 'object')
          entries.push({ ...e, device: e.device ?? dev.name } as CoverageMapEntry);
      } catch {
        /* skipped */
      }
    }
  return entries;
};
