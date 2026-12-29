// An address of running code as a producer hands it to the views, which make a link of it. No formatting of
// names here: a name comes from the address maps (dkaddrmap), a function's identity from the firmware index.
import type { AddrCpu } from './dkprof.ts';

export interface CodeAddress {
  cpu: AddrCpu;
  /** ColdFire: bytes. SHARC: short words. */
  addr: number;
  /** A return address: the call before it is meant. */
  ret?: boolean;
  /** The stock hash of the firmware it ran in; without it no function of a database can be meant. */
  release?: string;
  /** What the address maps call it, with the offset (`name+0xc`). */
  name?: string;
  /** Code of a loaded module, which no firmware database holds. */
  module?: string;
  /** What the address is in its record, as `pc` or `a2`. */
  label?: string;
}

export const hexAddress = ({ addr }: Pick<CodeAddress, 'addr'>): string => `0x${addr.toString(16)}`;
