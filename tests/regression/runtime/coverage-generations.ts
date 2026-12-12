import type { ModuleLoad } from './addrmap.ts';

/** The hits of one load generation with the load table that was current while it ran. */
export interface GenerationHits {
  loads: ModuleLoad[];
  hits: number[];
}

/** What `coverage.dump` returned (`EmuClient.coverageDump`). */
export interface Dump {
  generation: number;
  hits: number[];
  retired: { generation: number; hits: number[] }[];
}

/**
 * The groups of a window to resolve, each against the load table of its own generation. The running runtime's table is `current`; a replaced
 * runtime's is the last one read while it ran (`tables`, by generation). A replaced runtime with no table (it lived and died inside one window)
 * is `lost`: its hits are counted, never resolved against another generation's table.
 */
export function generationGroups(
  dump: Dump,
  tables: ReadonlyMap<number, ModuleLoad[]>,
  current: ModuleLoad[],
): { groups: GenerationHits[]; lost: { generations: number; insns: number } } {
  const groups: GenerationHits[] = [{ loads: current, hits: dump.hits }];
  const lost = { generations: 0, insns: 0 };
  for (const g of dump.retired) {
    const loads = tables.get(g.generation);
    if (loads) groups.push({ loads, hits: g.hits });
    else {
      lost.generations++;
      lost.insns += g.hits.length;
    }
  }
  return { groups, lost };
}
