// A function has one identity: release, processor, entry. What shows a function, from a database or from a
// running target, names it by this.
import type { FirmwareCpu } from './host/firmware-index.ts';

export interface FunctionId {
  release: string;
  cpu: FirmwareCpu;
  entry: number;
}

export const functionKey = ({ release, cpu, entry }: FunctionId): string => `${release} ${cpu} ${entry}`;
