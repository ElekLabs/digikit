// Profiles, address lookup and module DSP analysis (packages/dkprof, `dkprof.wasm`): the code `wb` and the workbench call. Every call is JSON in and
// JSON out through linear memory (docs in packages/dkprof/src/wasm.rs); a request with `format: 'text'` gets `{ text }`, the view of the answer.
// Written without TS-only runtime syntax so node can import it.

export class ProfError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'ProfError';
  }
}

interface Exports {
  memory: WebAssembly.Memory;
  dp_alloc(n: number): number;
  dp_free(p: number, n: number): void;
  dp_addr_lookup(req: number, len: number): number;
  dp_addr_prepare(req: number, len: number): number;
  dp_addr_lookup_prepared(req: number, len: number): number;
  dp_load_table(req: number, len: number): number;
  dp_profile_report(req: number, len: number): number;
  dp_calibrate_fit(req: number, len: number): number;
  dp_calibrate_report(req: number, len: number): number;
  dp_module_analyse(dkm: number, dkmLen: number, dko: number, dkoLen: number, text: number): number;
  dp_out_ptr(): number;
  dp_out_len(): number;
}

export type Cpu = 'cf' | 'sharc';
/** The cpus an address lookup names: `peer` is the second ColdFire CPU's program (docs/ADDRMAP.md "Peer CPU"), which a profile has no samples of. */
export type AddrCpu = Cpu | 'peer';

/** An address map (docs/ADDRMAP.md) and a load table are passed through as the JSON the tools write. */
export type AddrMapJson = Record<string, unknown>;
export interface LoadTableJson {
  modules: { id: string; base: number; size?: number; dsp_base?: number; fini?: number }[];
}

export interface LookupRequest {
  maps: AddrMapJson[];
  loads?: LoadTableJson;
  /** Raw bytes of the runtime symbols as hex (`DKRT_INDEX`, `DKRT_DSP_RANGES`, `dyndsp_info`). */
  snapshot?: Record<string, string>;
  /** Module id to the software PC where its DSP image starts. */
  dsp_base?: Record<string, number>;
  ret?: boolean;
  addrs: { cpu: AddrCpu; addr: number }[];
}
export interface LookupResult {
  cpu: AddrCpu;
  addr: number;
  name: string | null;
  text: string | null;
  layer: 'our' | 'anchor' | 'fw' | null;
  sym_addr: number | null;
  offset: number | null;
  size: number | null;
  module: string | null;
}
export interface LookupAnswer {
  unloaded: string[];
  results: LookupResult[];
}

export interface ProfileReportRequest {
  /** A `dk.profile/1` document. */
  profile: unknown;
  maps?: AddrMapJson[];
  loads?: LoadTableJson;
  /** Module id to the `dksharc::Analysis` of its DSP code (`moduleAnalyse`): SHARC counters are also added per loop. */
  analyses?: Record<string, unknown>;
  /**
   * The texts dkprof reads the stage table from (`stageInputOf`): SHARC series also get `stages`, the counts per part. Without a table the report
   * has `stages_unavailable`, the reason.
   */
  stages?: {
    /** The device and image, named in a reason. */
    device: string;
    /** A reason the texts cannot be had (no such device, no firmware with this hash, a file that did not read). */
    unavailable?: string;
    /** `devices/<stem>-chain.toml`, as text. */
    chain?: string;
    /** The `dsp/stage` file of the port of the image (or the whole port), as text. */
    port?: string;
  };
  /** A `dk.calibration/1`: the stage rows also get estimated device cycles per block (the factor of the DSP rows). */
  calibration?: unknown;
  top?: number;
}

export interface CalibrateRequest {
  /** Device and model `dk.profile/1` documents (`run.case_id`, `dsp_rows`, `spans`), several captures per case. */
  device: unknown[];
  model: unknown[];
  block_cycles?: number;
  model_id?: string;
  /** Names and hashes of the files the profiles came from, kept in the output. */
  sources?: unknown;
}

export class DkProf {
  private x: Exports;
  private module: WebAssembly.Module;
  private constructor(module: WebAssembly.Module, instance: WebAssembly.Instance) {
    this.module = module;
    this.x = instance.exports as unknown as Exports;
  }
  static async create(wasm: BufferSource): Promise<DkProf> {
    const { module, instance } = await WebAssembly.instantiate(wasm, {});
    return new DkProf(module, instance);
  }

  private withBytes<T>(b: Uint8Array, f: (p: number) => T): T {
    const p = this.x.dp_alloc(b.length);
    new Uint8Array(this.x.memory.buffer, p, b.length).set(b);
    try {
      return f(p);
    } finally {
      this.x.dp_free(p, b.length);
    }
  }

  private answer(rc: number): unknown {
    const n = this.x.dp_out_len();
    const text = new TextDecoder().decode(new Uint8Array(this.x.memory.buffer, this.x.dp_out_ptr(), n));
    const out = JSON.parse(text);
    if (rc !== 0) throw new ProfError(out.error ?? 'dkprof failed');
    return out;
  }

  private json(call: (p: number, n: number) => number, req: object): unknown {
    const bytes = new TextEncoder().encode(JSON.stringify(req));
    return this.answer(this.withBytes(bytes, (p) => call(p, bytes.length)));
  }

  /** Names for addresses. With `format: 'text'` the answer is `{ text }`. */
  addrLookup(req: LookupRequest & { format?: 'text' }): LookupAnswer & { text?: string } {
    return this.json((p, n) => this.x.dp_addr_lookup(p, n), req) as LookupAnswer;
  }

  /** Prepare an index once for repeated address lookups. The returned function owns its Wasm instance and its index. */
  prepareAddrLookup(
    req: Pick<LookupRequest, 'maps'> & { loads: LoadTableJson },
  ): (lookup: Pick<LookupRequest, 'addrs' | 'ret'>) => LookupAnswer {
    const resolver = new DkProf(this.module, new WebAssembly.Instance(this.module));
    resolver.json((p, n) => resolver.x.dp_addr_prepare(p, n), req);
    return (lookup) => resolver.json((p, n) => resolver.x.dp_addr_lookup_prepared(p, n), lookup) as LookupAnswer;
  }

  /** The load table of a snapshot of the runtime's tables; without `snapshot` the symbols and byte counts to read (`{ reads }`), with `next` the entries to read once the index is in it. */
  loadTable(req: {
    maps: AddrMapJson[];
    snapshot?: Record<string, string>;
    /** With the snapshot of the first reads: the second step, the modules' entries (`reads` with their `at` address). */
    next?: boolean;
  }): LoadTableJson | { reads: { symbol: string; len: number; host_id?: number; at?: number }[] } {
    return this.json((p, n) => this.x.dp_load_table(p, n), req) as LoadTableJson;
  }

  /** The named self aggregates of a `dk.profile/1` document (a `Report`, or `{ text }` with `format: 'text'`). */
  profileReport(req: ProfileReportRequest & { format?: 'text' }): Record<string, unknown> {
    return this.json((p, n) => this.x.dp_profile_report(p, n), req) as Record<string, unknown>;
  }

  /** The fit of device against model profiles: a `dk.calibration/1` document (`dkprof::calibrate`), or `{ text }` with `format: 'text'`. */
  calibrateFit(req: CalibrateRequest & { format?: 'text' }): Record<string, unknown> {
    return this.json((p, n) => this.x.dp_calibrate_fit(p, n), req) as Record<string, unknown>;
  }

  /** The text of a calibration and, with a model `profile`, the estimated device cycles of its DSP rows (`{ text }`); JSON: `{ calibration, estimate }`. */
  calibrateReport(req: {
    calibration: unknown;
    profile?: unknown;
    estimate_only?: boolean;
    format?: 'text';
  }): Record<string, unknown> {
    return this.json((p, n) => this.x.dp_calibrate_report(p, n), req) as Record<string, unknown>;
  }

  /** The static analysis of the DSP section of a `.dkm` with the symbols of its DSP `.dko.json` (`dksharc::Analysis`, or `{ text }`). */
  moduleAnalyse(dkm: Uint8Array, dko: Uint8Array, text = false): Record<string, unknown> {
    const rc = this.withBytes(dkm, (a) =>
      this.withBytes(dko, (b) => this.x.dp_module_analyse(a, dkm.length, b, dko.length, text ? 1 : 0)),
    );
    return this.answer(rc) as Record<string, unknown>;
  }
}
