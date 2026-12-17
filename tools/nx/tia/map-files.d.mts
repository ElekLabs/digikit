// The types of map-files.mjs for its TypeScript importers (tools/devtools/coverage_map.ts). Keep in step with the .mjs.

/** Where the map of a worktree lives: `out/coverage-map/<worktree name>`, or DIGI_COVERAGE_MAP. */
export declare function mapDir(root: string, env?: Record<string, string | undefined>): string;

/** One entry of the coverage map, as written by coverage_map.ts. */
export interface CoverageMapEntry {
  test: string;
  commit: string;
  device: string;
  files: object;
  [field: string]: unknown;
}

/** Every entry of the map; an unreadable file is skipped. */
export declare function readMap(dir: string): CoverageMapEntry[];
