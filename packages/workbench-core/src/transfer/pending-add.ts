import type { TransferApp } from './app.ts';
import { rowKey, type TransferView } from './transfer-core.ts';

/** Tick the modules named in the page URL (`?add=`) once the list has them; a row's id is the full module id (`<author>/<name>`). */
export function applyPendingAdd(app: TransferApp, view: TransferView): void {
  const { pendingAdd, setTicks, setPendingAdd } = app.state;
  const pending = pendingAdd();
  if (!pending.length || view.library_unknown) return;
  const keys = view.modules.filter((r) => r.id && pending.some((p) => p === r.id)).map(rowKey);
  setTicks((t) => new Set([...t, ...keys]));
  setPendingAdd([]);
}
