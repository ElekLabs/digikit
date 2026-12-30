// What the Transfer page writes into a Log entry's `data`, for the readers that act on it (the page's banner): the service refusal a warning is about
// with what can be done about it, and the modules a failed install names.
import type { LogEntry } from '../log/log-entry.ts';
import type { ServiceRefusal } from '../modules/services.ts';
import type { ServiceRecovery } from './transfer-core.ts';

export type TransferEntryData =
  | { kind: 'service-refusal'; refusal: ServiceRefusal; recovery?: ServiceRecovery }
  | { kind: 'install-failed'; modules: string[] };

/** The data of a Transfer entry, or none for an entry of another writer. */
export function transferData(entry: LogEntry): TransferEntryData | undefined {
  const data = entry.data as { kind?: unknown } | undefined;
  return data?.kind === 'service-refusal' || data?.kind === 'install-failed'
    ? (entry.data as TransferEntryData)
    : undefined;
}

/** The recovery the entries offer: the first that has one. */
export function recoveryOf(entries: readonly LogEntry[]): ServiceRecovery | undefined {
  for (const e of entries) {
    const data = transferData(e);
    if (data?.kind === 'service-refusal' && data.recovery) return data.recovery;
  }
  return undefined;
}
