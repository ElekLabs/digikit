// `ModuleCompiler` on the WebAssembly toolchain, for the desktop app and the site: the build runs in a worker the app's `WorkerFactory` makes
// (kind `compile`), from files its `WasmSource` gives (`gcc-wasm/*.wasm`, `gcc-wasm/inputs.bin`, `patchkit.wasm`). Up to `maxWorkers` workers compile at
// the same time, one compile each (a build takes about one gigabyte in a browser), and one is kept when they are done; a worker that fails is dropped and
// a later compile starts a new one.
import { sha256Hex } from '../../runtime/local-inputs.ts';
import { wasmModule, type WasmSource } from '../../wasm-source.ts';
import type { WorkerFactory, WorkerPort } from '../../workers.ts';
import { CompileError, type CompileResult, type ModuleCompiler } from '../module-compiler.ts';
import type { CompileReply, CompileRequest } from './compile-protocol.ts';
import { SessionPool } from './session-pool.ts';
import type { ToolName } from './tools.ts';

/** Which toolchain the files are: `version` and `sha256` of the release asset (`dist/gcc-wasm/toolchain.json`, `tools/patchkit/gcc-wasm.lock.json`). */
export interface ToolchainPin {
  version: string;
  sha256: string;
}

export const TOOLCHAIN_FILE = 'gcc-wasm/toolchain.json';
export const INPUTS_FILE = 'gcc-wasm/inputs.bin';
const TOOLS: ToolName[] = ['cc1', 'as', 'ld', 'nm', 'objcopy'];
export const toolFile = (tool: ToolName): string => `gcc-wasm/${tool}.wasm`;

export interface WasmCompilerDeps {
  pin: ToolchainPin;
  workers: WorkerFactory<'compile'>;
  wasm: WasmSource;
  /** How long the worker may take to start (it loads the tools) and to answer one compile before the compile fails with an error and the worker is dropped. */
  limits?: Partial<CompileLimits>;
  /** How many workers compile at the same time (default 1; an app with the memory for more passes `defaultMaxWorkers`). */
  maxWorkers?: number;
}

/** Half of the processors, at least 1 and at most 4; 1 when their number is not known. */
export function defaultMaxWorkers(concurrency: number | undefined): number {
  return concurrency ? Math.max(1, Math.min(4, Math.floor(concurrency / 2))) : 1;
}

export interface CompileLimits {
  startMs: number;
  compileMs: number;
}
const DEFAULT_LIMITS: CompileLimits = { startMs: 120_000, compileMs: 600_000 };

const seconds = (ms: number) => (ms >= 1000 ? `${Math.round(ms / 1000)} s` : `${ms} ms`);

/** `work` or, when it takes longer than `ms`, `onTimeout()` and a rejection with `what`. */
function within<T>(work: Promise<T>, ms: number, what: string, onTimeout: () => void): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => {
      onTimeout();
      reject(new Error(`${what} did not answer within ${seconds(ms)}`));
    }, ms);
    work.then(
      (v) => (clearTimeout(timer), resolve(v)),
      (e) => (clearTimeout(timer), reject(e)),
    );
  });
}

interface Pending {
  resolve: (r: CompileResult) => void;
  reject: (e: unknown) => void;
}

/** What every worker gets at its start. */
async function initRequest(wasm: WasmSource): Promise<CompileRequest> {
  return {
    type: 'init',
    tools: Object.fromEntries(
      await Promise.all(TOOLS.map(async (t) => [t, await wasmModule(wasm, toolFile(t))] as const)),
    ) as Record<ToolName, WebAssembly.Module>,
    patchkit: await wasmModule(wasm, 'patchkit.wasm'),
    inputs: new Uint8Array(await wasm.bytes(INPUTS_FILE)),
  };
}

/** A started worker: the tools are loaded in it. */
class Session {
  readonly #pending = new Map<number, Pending>();
  #next = 1;
  #onEnded: (session: Session) => void = () => {};

  readonly worker: WorkerPort;
  private constructor(worker: WorkerPort) {
    this.worker = worker;
  }

  /** Starts a worker and waits until it has the tools. */
  static async start(
    deps: WasmCompilerDeps,
    request: CompileRequest,
    onEnded: (session: Session) => void,
  ): Promise<Session> {
    const worker = deps.workers.create('compile');
    const session = new Session(worker);
    session.#onEnded = onEnded;
    const startMs = { ...DEFAULT_LIMITS, ...deps.limits }.startMs;
    await new Promise<void>((resolve, reject) => {
      const timer = setTimeout(() => {
        worker.terminate();
        reject(new Error(`The module compiler did not start within ${seconds(startMs)}`));
      }, startMs);
      const done =
        <T extends unknown[]>(f: (...a: T) => void) =>
        (...a: T) => (clearTimeout(timer), f(...a));
      resolve = done(resolve);
      reject = done(reject);
      worker.onmessage = ({ data }: MessageEvent) => {
        const reply = data as CompileReply;
        if (reply.type === 'ready') {
          worker.onmessage = (e) => session.#message(e.data as CompileReply);
          resolve();
        } else if (reply.type === 'init-failed') {
          worker.terminate();
          reject(new Error(`The module compiler did not start: ${reply.error}`));
        }
      };
      worker.onerror = ({ message }) => {
        worker.terminate();
        reject(new Error(`The module compiler did not start: ${message}`));
      };
      worker.postMessage(request);
    });
    worker.onerror = ({ message }) => session.end(new Error(`The module compiler stopped: ${message}`));
    return session;
  }

  #message(reply: CompileReply): void {
    if (reply.type !== 'built' && reply.type !== 'failed') return;
    const p = this.#pending.get(reply.id);
    if (!p) return;
    this.#pending.delete(reply.id);
    if (reply.type === 'built')
      p.resolve({ dkm: reply.dkm, ...(reply.addrmap !== undefined ? { addrmap: reply.addrmap } : {}), log: reply.log });
    else p.reject(reply.compile ? new CompileError(reply.error) : new Error(reply.error));
  }

  end(why: unknown): void {
    this.worker.terminate();
    for (const p of this.#pending.values()) p.reject(why);
    this.#pending.clear();
    this.#onEnded(this);
  }

  compile(dkmod: Uint8Array, device: string): Promise<CompileResult> {
    return new Promise((resolve, reject) => {
      const id = this.#next++;
      this.#pending.set(id, { resolve, reject });
      this.worker.postMessage({ type: 'compile', id, dkmod, device } satisfies CompileRequest);
    });
  }
}

export class WasmModuleCompiler implements ModuleCompiler {
  readonly toolchainId: string;
  readonly #deps: WasmCompilerDeps;
  readonly #pool: SessionPool<Session>;
  #init: Promise<CompileRequest> | undefined;

  constructor(deps: WasmCompilerDeps) {
    this.#deps = deps;
    this.toolchainId = `gcc-wasm-${deps.pin.version}-${deps.pin.sha256}`;
    this.#pool = new SessionPool(deps.maxWorkers ?? 1, async (onEnded) =>
      Session.start(deps, await this.#initRequest(), onEnded),
    );
  }

  /** Loaded once for all workers; a failed load is tried again. */
  #initRequest(): Promise<CompileRequest> {
    this.#init ??= initRequest(this.#deps.wasm).catch((e) => {
      this.#init = undefined;
      throw e;
    });
    return this.#init;
  }

  compile(dkmod: Uint8Array, device: string, signal?: AbortSignal): Promise<CompileResult> {
    const { compileMs } = { ...DEFAULT_LIMITS, ...this.#deps.limits };
    const what = `The module compiler (${device})`;
    return this.#pool.run(
      (session) =>
        within(session.compile(dkmod, device), compileMs, what, () =>
          session.end(new Error(`${what} did not answer in time`)),
        ),
      signal,
    );
  }

  /** Ends the workers (the next compile starts a new one). */
  close(): Promise<void> {
    return this.#pool.close();
  }
}

/** The compiler when the app has the toolchain files (`toolchain.json` says which), else undefined: the site ships them only once its deploy does. */
export async function wasmModuleCompilerIfAvailable(
  deps: Omit<WasmCompilerDeps, 'pin'>,
): Promise<WasmModuleCompiler | undefined> {
  try {
    const pin = JSON.parse(new TextDecoder().decode(await deps.wasm.bytes(TOOLCHAIN_FILE))) as Partial<ToolchainPin>;
    if (typeof pin.version !== 'string' || typeof pin.sha256 !== 'string') return undefined;
    return new WasmModuleCompiler({ ...deps, pin: { version: pin.version, sha256: pin.sha256 } });
  } catch {
    return undefined;
  }
}

/**
 * Names the SDK and runtime headers a build is made against: the hash of the inputs bundle (it keys the build cache). It is kept once read; a failed read
 * throws and is tried again at the next call.
 */
export function toolchainInputs(wasm: WasmSource): () => Promise<string> {
  let id: Promise<string> | undefined;
  return () =>
    (id ??= (async () => sha256Hex(new Uint8Array(await wasm.bytes(INPUTS_FILE))))().catch((e) => {
      id = undefined;
      throw e;
    }));
}
