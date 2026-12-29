// The list while "Running now" is on: the functions of the last windows, narrowed as the list is. With a measured
// cost the most of the time comes first, else they are by name. While the person is in the list its order stays.
import type { FirmwareCpu, FirmwareFunctionRef, FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';
import { functionKey } from '@digi/workbench-core/function-id.ts';
import { functionTitle } from '../function-name';
import type { RecentFunction } from './live-highlight';

export interface RunningFilters {
  text: string;
  cpu?: FirmwareCpu;
  namedOnly: boolean;
}

export type RunningRow = FirmwareRow & { kind: 'function' };

export function passes(ref: FirmwareFunctionRef, filters: RunningFilters): boolean {
  const words = filters.text.toLowerCase().split(/\s+/).filter(Boolean);
  const text = `${ref.name ?? ref.label ?? ''} 0x${ref.entry.toString(16)}`.toLowerCase();
  return (
    (!filters.cpu || ref.cpu === filters.cpu) &&
    (!filters.namedOnly || ref.name !== null) &&
    words.every((word) => text.includes(word))
  );
}

const byName = (a: FirmwareFunctionRef, b: FirmwareFunctionRef) =>
  Number(a.name === null) - Number(b.name === null) ||
  (a.name === null ? a.entry - b.entry : functionTitle(a).localeCompare(functionTitle(b)) || a.entry - b.entry);

/** `shares`: by `functionKey`; none where no cost is measured. */
export function runningRows(
  recent: readonly RecentFunction[],
  filters: RunningFilters,
  shares: ReadonlyMap<string, number> = new Map(),
): RunningRow[] {
  return recent
    .filter(({ of }) => passes(of.ref, filters))
    .map(({ of }) => ({ of, share: shares.get(functionKey(of.id)) ?? 0 }))
    .toSorted((a, b) => b.share - a.share || byName(a.of.ref, b.of.ref))
    .map(({ of }) => ({ ...of.ref, kind: 'function', string: null }));
}

const rowKey = (row: RunningRow) => `${row.cpu}:${row.entry}`;

/** `next` in the order of `shown`: its rows stay where they are, also one that no longer runs; new ones follow. */
export function keepOrder(shown: readonly RunningRow[], next: readonly RunningRow[]): RunningRow[] {
  const now = new Map(next.map((row) => [rowKey(row), row]));
  const held = shown.map((row) => now.get(rowKey(row)) ?? row);
  const there = new Set(held.map(rowKey));
  return [...held, ...next.filter((row) => !there.has(rowKey(row)))];
}
