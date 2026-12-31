/** The write set of a call: the stores that a module's own code made outside the memory it may write. */
import type { CallResult } from './rig.ts';
import { SW_ALIAS_BASE } from './toolchain.ts';

export interface Span {
  address: number;
  bytes: number;
}

/** At most 4 stores of the code in `code` (short-word pc ranges) that lie outside `allowed`, with their byte addresses. */
export function strayStores(
  code: readonly [number, number][],
  allowed: readonly Span[],
  stores: CallResult['stores'],
): { pc: number; at: number; width: number }[] {
  const found: { pc: number; at: number; width: number }[] = [];
  for (const [pc, address, width] of stores) {
    if (!code.some(([lo, hi]) => lo <= pc && pc < hi)) continue;
    // the core keeps a store to a not yet mapped address at the loader alias (SW_ALIAS_BASE + address)
    const at = address >= SW_ALIAS_BASE ? address - SW_ALIAS_BASE : address;
    if (allowed.some((a) => a.address <= at && at + width <= a.address + a.bytes)) continue;
    found.push({ pc, at, width });
    if (found.length === 4) break;
  }
  return found;
}
