// Instantiates the browser core (`digi_wasm_core.wasm` built with the
// `sharc` and `fast-wasm` features) and provides what it imports:
//
// * `host_wasm_compile/run/free`: the DSP fast tier emits one wasm module per
//   region (packages/emulator/sharc-fast-wasm); the kernels address the core's own
//   linear memory, so each is instantiated over it;
// * whatever the caller adds (`host_dspi_exchange` and `host_dspi_link` for
//   the ColdFire instance of a two-worker session, see cf-worker.ts).
//
// Only erasable TypeScript (it also runs under Node's type stripping).

import { errorText } from '@digi/error-text';

export interface KernelStats {
  compiled: number;
  compileMs: number;
  /** Time of every kernel's first call (V8 compiles the function there; includes one run). */
  firstRunMs: number;
  wasmBytes: number;
  runs: number;
}

/** A wasm export the core calls: numbers in, a number (or nothing) out. */
type WasmFn = (...args: number[]) => unknown;

/** The exports of the core module that this host and its sessions call (the ABI of `digi_*`); `call` reaches the rest by name. */
export interface CoreExports {
  memory: WebAssembly.Memory;
  digi_alloc(len: number): number;
  digi_dealloc(ptr: number, len: number): number;
  digi_result_ptr(): number;
  digi_result_len(): number;
  digi_helper_exec: WebAssembly.ImportValue;
  digi_pcm_take(): number;
  digi_pcm_ptr(): number;
  digi_dsp_reply(tx: number, len: number, rx: number): number;
  digi_dsp_link(ptr: number, len: number): number;
  digi_dsp_render(): number;
  /** Absent in a core without the AOT kernels. */
  digi_sharc_aot_blocks?(): number;
}

/** The core's exports as `CoreExports`, checked once where the instance is made: a missing or mistyped export fails here, by name. */
function coreExports(raw: WebAssembly.Exports): CoreExports {
  const fn = (name: string) => {
    const f = raw[name];
    if (typeof f !== 'function') throw new Error(`${name}: the core has no such export`);
    return (...args: number[]): number => Number(Reflect.apply(f, undefined, args));
  };
  const memory = raw.memory;
  if (!(memory instanceof WebAssembly.Memory)) throw new Error('memory: the core exports no memory');
  const helper = raw.digi_helper_exec;
  if (typeof helper !== 'function') throw new Error('digi_helper_exec: the core has no such export');
  const out: CoreExports = {
    memory,
    digi_alloc: fn('digi_alloc'),
    digi_dealloc: fn('digi_dealloc'),
    digi_result_ptr: fn('digi_result_ptr'),
    digi_result_len: fn('digi_result_len'),
    digi_helper_exec: helper,
    digi_pcm_take: fn('digi_pcm_take'),
    digi_pcm_ptr: fn('digi_pcm_ptr'),
    digi_dsp_reply: fn('digi_dsp_reply'),
    digi_dsp_link: fn('digi_dsp_link'),
    digi_dsp_render: fn('digi_dsp_render'),
  };
  if (typeof raw.digi_sharc_aot_blocks === 'function') out.digi_sharc_aot_blocks = fn('digi_sharc_aot_blocks');
  return out;
}

/** The fields of a JSON result: the core answers an object, or the call fails. */
export function recordOf(value: unknown, what: string): Record<string, unknown> {
  if (typeof value !== 'object' || value === null || Array.isArray(value))
    throw new Error(`${what}: the result is not an object`);
  return Object.fromEntries(Object.entries(value));
}

export interface Core {
  exports: CoreExports;
  memory(): ArrayBuffer;
  kernels: KernelStats;
  /** Run an ABI function that leaves a JSON result (`digi_result_ptr`). */
  call(name: string, ...args: number[]): Record<string, unknown>;
  /** Copy bytes into the core; returns the pointer (free with `core.free`). */
  put(bytes: Uint8Array): number;
  free(ptr: number, len: number): void;
}

export async function instantiateCore(
  wasm: BufferSource | Response | Promise<Response> | WebAssembly.Module,
  extra: Record<string, WasmFn> = {},
): Promise<Core> {
  const kernels: KernelStats = { compiled: 0, compileMs: 0, firstRunMs: 0, wasmBytes: 0, runs: 0 };
  const table: ((ctx: number, st: number) => number)[] = [];
  const ran: number[] = [];
  let ready: CoreExports | undefined;
  const exports = () => {
    if (!ready) throw new Error('the core is not instantiated yet');
    return ready;
  };
  const memory = () => exports().memory.buffer;
  const env = {
    host_wasm_compile(ptr: number, len: number): number {
      const bytes = new Uint8Array(memory(), ptr, len).slice();
      const t = performance.now();
      try {
        const instance = new WebAssembly.Instance(new WebAssembly.Module(bytes), {
          // `helper` is `helper_exec` for the kernels that call it (a wasm-to-wasm import).
          env: { memory: exports().memory, helper: exports().digi_helper_exec },
        });
        table.push(instance.exports.k0 as (ctx: number, st: number) => number);
      } catch {
        return -1;
      }
      kernels.compileMs += performance.now() - t;
      kernels.compiled++;
      kernels.wasmBytes += len;
      return table.length - 1;
    },
    host_wasm_run(id: number, ctx: number, st: number): number {
      kernels.runs++;
      const kernel = table[id];
      if (!kernel) throw new Error(`host_wasm_run: kernel ${id} is not compiled or was freed`);
      if (ran[id]) return kernel(ctx, st);
      // First call: V8 compiles the function lazily (Liftoff) here, so the time is compile plus one run.
      ran[id] = 1;
      const t = performance.now();
      const status = kernel(ctx, st);
      kernels.firstRunMs += performance.now() - t;
      return status;
    },
    host_wasm_free(id: number): void {
      table[id] = undefined as never;
    },
    // The core imports these whichever role it has; only the ColdFire
    // instance of a two-worker session ever calls them.
    host_dspi_exchange(): void {
      throw new Error('host_dspi_exchange: this instance has no remote DSP');
    },
    host_dspi_link(): void {
      throw new Error('host_dspi_link: this instance has no remote DSP');
    },
    ...extra,
  };
  let instance: WebAssembly.Instance;
  if (wasm instanceof WebAssembly.Module) {
    instance = await WebAssembly.instantiate(wasm, { env });
  } else if (wasm instanceof ArrayBuffer || ArrayBuffer.isView(wasm)) {
    instance = (await WebAssembly.instantiate(wasm as BufferSource, { env })).instance;
  } else {
    instance = (await WebAssembly.instantiateStreaming(wasm as Response | Promise<Response>, { env })).instance;
  }
  const checked = coreExports(instance.exports);
  ready = checked;
  const core: Core = {
    exports: checked,
    memory,
    kernels,
    call(name, ...args) {
      const fn = instance.exports[name];
      if (typeof fn !== 'function') throw new Error(`${name}: the core has no such export`);
      const code = Number(Reflect.apply(fn, undefined, args));
      const value = recordOf(
        JSON.parse(
          new TextDecoder().decode(new Uint8Array(memory(), checked.digi_result_ptr(), checked.digi_result_len())),
        ),
        name,
      );
      if (code !== 0 || value.error) throw new Error(`${name}: ${value.error ? errorText(value.error) : code}`);
      return value.snapshot === undefined || value.snapshot === null ? value : recordOf(value.snapshot, name);
    },
    put(bytes) {
      const ptr = checked.digi_alloc(bytes.length);
      if (!ptr && bytes.length) throw new Error('digi_alloc failed');
      new Uint8Array(memory(), ptr, bytes.length).set(bytes);
      return ptr;
    },
    free(ptr, len) {
      checked.digi_dealloc(ptr, len);
    },
  };
  return core;
}
