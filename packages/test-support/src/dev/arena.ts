import { DkError, hasCap, poolOf, type DkSession, type PoolEntry } from '@digi/dk-session';

/** The headroom of the module and service arena, in bytes: what is left for the modules and services a card adds. */
export interface ArenaFigures {
  total: number;
  free: number;
  /** The largest free block (a module needs one piece, so this bounds what still fits). */
  largest: number;
}

/** The arena of a CAPACITY reply (`core.arena`), or null when the reply has none. */
export function arenaOf(pools: readonly PoolEntry[]): ArenaFigures | null {
  const p = poolOf(pools, 'core.arena');
  return p ? { total: p.limit, free: Math.max(0, p.limit - p.used), largest: p.largest } : null;
}

/** The arena of the runtime behind DK, read through its CAPACITY call; null when the runtime does not report pools. */
export async function readArena(dk: Pick<DkSession, 'info' | 'capacity'>): Promise<ArenaFigures | null> {
  if (!hasCap(await dk.info(), 'POOLS')) return null;
  try {
    return arenaOf(await dk.capacity());
  } catch (e) {
    // The resident core advertises POOLS even when the card has no system package to handle it.
    if (e instanceof DkError && e.status === 'E_PROTO') return null;
    throw e;
  }
}
