// The list while "Running now" is on: the functions of the last windows, narrowed as the list is. Their order
// is by name and address, so that a row does not jump from one window to the next.
import type { FirmwareCpu, FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';
import { functionTitle } from '../function-name';
import type { RecentFunction } from './live-highlight';

export interface RunningFilters {
  text: string;
  cpu?: FirmwareCpu;
  namedOnly: boolean;
}

export function runningRows(recent: readonly RecentFunction[], filters: RunningFilters): FirmwareRow[] {
  const words = filters.text.toLowerCase().split(/\s+/).filter(Boolean);
  return recent
    .map(({ of }) => of.ref)
    .filter((ref) => !filters.cpu || ref.cpu === filters.cpu)
    .filter((ref) => !filters.namedOnly || ref.name !== null)
    .filter((ref) => {
      const text = `${ref.name ?? ref.label ?? ''} 0x${ref.entry.toString(16)}`.toLowerCase();
      return words.every((word) => text.includes(word));
    })
    .toSorted(
      (a, b) =>
        Number(a.name === null) - Number(b.name === null) ||
        (a.name === null ? a.entry - b.entry : functionTitle(a).localeCompare(functionTitle(b)) || a.entry - b.entry),
    )
    .map((ref) => ({ ...ref, kind: 'function', string: null }));
}
