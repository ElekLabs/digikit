/** One ColdFire address named by `patchkit addr` (`resolveAddresses` in addrmap.ts). */
export interface Resolved {
  cpu: string;
  addr: number;
  name: string | null;
  text: string | null;
  layer: 'our' | 'anchor' | 'fw' | null;
  sym_addr: number | null;
  offset: number | null;
  module: string | null;
}
