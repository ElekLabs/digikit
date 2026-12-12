/** One module of the load table of a running emulator (`readLoadTable` in addrmap.ts reads it; the coverage recorder keys its hits by it). */
export interface ModuleLoad {
  id: string;
  base: number;
  size: number;
  /** The address of the module's `fini` function (0: none). */
  fini: number;
  /** The software PC where the module's DSP image starts; undefined without a DSP part. */
  dspBase?: number;
}
