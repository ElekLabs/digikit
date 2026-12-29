// Operations on one selection of a workbench target.
import { fmtVersion, type DkEntry, type DkInfoFull, type DkModule, type ModuleState } from '@digi/dk-session';
import type { TargetBinding } from '../transfer/target.ts';
import type { DkmHeader, StoreUsage } from './store.ts';

export interface StoreFacts {
  device: string;
  /** "major.minor.patch" of the digikit runtime. */
  runtime: string;
  protocol: number;
  caps: number | null;
  cardReadOnly: boolean;
  safeMode: boolean;
  imageId: string | null;
  svcAbi: number | null;
}

/** The facts of an INFO reply. */
export const factsOf = (info: DkInfoFull): StoreFacts => ({
  device: info.port,
  runtime: fmtVersion(info.runtime),
  protocol: info.protocol,
  caps: info.caps,
  cardReadOnly: info.card_read_only,
  safeMode: info.safe_mode,
  imageId: info.image_id,
  svcAbi: info.svc_abi,
});

export interface StoreSnapshot {
  facts: StoreFacts;
  entries: DkEntry[];
  usage: StoreUsage;
  modules: DkModule[];
  states: ModuleState[];
  /** The resident core is running without the system package. */
  coreOnly?: boolean;
}

/** Read-only access to the card store of a target. */
export interface StoreOps {
  snapshot(): Promise<StoreSnapshot>;
  header(path: string): Promise<DkmHeader | null>;
  /** The file size and up to READ_MAX bytes from `offset`. */
  read(path: string, offset: number, length: number): Promise<{ size: number; bytes: Uint8Array }>;
  readAll(path: string, onProgress?: (done: number, size: number) => void): Promise<Uint8Array>;
  /** The hash slot (hex) the device computes from a fresh read of the card. */
  verify(path: string): Promise<string>;
}

export type RunOp = 'pause' | 'resume' | 'reset' | 'restart';

/** What keeps a target from taking input now; a target that is always running has none. */
export type TargetHold =
  { kind: 'starting' } | { kind: 'stopped' } | { kind: 'paused' } | { kind: 'busy'; label: string };

/** Run control of a target. A method is absent when the target cannot do it; `why` says why (null: the operation is there). */
export interface RunOps {
  pause?(): Promise<void>;
  resume?(): Promise<void>;
  reset?(): Promise<void>;
  restart?(): Promise<void>;
  why(op: RunOp): string | null;
  hold?(): TargetHold | undefined;
}

export interface TargetOps extends TargetBinding {
  readonly store: StoreOps;
  readonly run: RunOps;
}
