// What Modules mode (ModulesMode.tsx) gives each of its two panes.
import type { TransferEvent, TransferRow } from '../../src/transfer/transfer-core.ts';
import type { PageCtx } from './TransferParts.tsx';

export interface ModulePaneProps {
  ctx: PageCtx;
  /** Run a transfer job with a progress bar. */
  job(work: () => Promise<void>, done: () => string): Promise<void>;
  onEvent(e: TransferEvent): void;
  /** The module id of a row that has a files area. */
  filesId(r: TransferRow): string | undefined;
  selectedId(): string | undefined;
  setSelectedId(id: string | undefined): void;
  label(r: TransferRow): string;
  coreOnly(): boolean;
  localOnly(): boolean;
}
