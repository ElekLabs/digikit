import type { FirmwareRow } from '@digi/workbench-core/host/firmware-index.ts';
import type { ExploreItem } from './exploration';

/** What a row opens. A function comes via the parameter that the text names, when it names one. */
export function rowItem(row: FirmwareRow, via: string | null): ExploreItem {
  return row.kind === 'parameter'
    ? { kind: 'parameter', id: row.id }
    : { kind: 'function', cpu: row.cpu, entry: row.entry, via: via ?? undefined };
}

export function itemKey(item: ExploreItem) {
  if (item.kind === 'function') return `f:${item.cpu}:${item.entry.toString(16)}`;
  return `${item.kind === 'stage' ? 's' : 'p'}:${item.id}`;
}
