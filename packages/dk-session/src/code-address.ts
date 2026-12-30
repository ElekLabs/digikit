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
  /** Read from a record of an earlier start, which does not say what ran then. */
  saved?: boolean;
}

export const hexAddress = ({ addr }: Pick<CodeAddress, 'addr'>): string => `0x${addr.toString(16)}`;

/**
 * The addresses of a crash record as they can be shown: a record is read at a later start and names no image, so what runs
 * now may be another. Without the release and the name the present maps gave, each is its raw address and links nowhere.
 */
export const savedAddresses = (addresses: readonly CodeAddress[]): CodeAddress[] =>
  addresses.map(({ release: _release, name: _name, ...address }) => ({ ...address, saved: true }));
