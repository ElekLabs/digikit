import net from 'node:net';
import type {
  MemSampleResult,
  EmuEvent,
  FirmwareLoadParams,
  FirmwareLoadResult,
  FramebufferParams,
  FramebufferResult,
  GuardReport,
  GuardSetParams,
  InputScheduleEvent,
  LedsResult,
  PcProbeReport,
  PcProbeSetParams,
  RunUntilParams,
  StatusResult,
  WatchdogResult,
} from './types.ts';

export const SCHEMA_VERSION = 1;

/** A JSON-RPC error answer. */
export class RpcError extends Error {
  code: number;
  data: unknown;
  /** The request this answers, so a failure names its call. */
  method?: string;
  constructor(code: number, message: string, data?: unknown) {
    super(`${message} (code ${code})`);
    this.name = 'RpcError';
    this.code = code;
    this.data = data;
  }
}

const PARAMS_SHOWN = 200;

/** A call as one line for an error: uploads and memory writes carry up to 64 KB, so the params are cut. */
export function callText(method: string, params: object): string {
  const text = JSON.stringify(params);
  return `${method}(${text.length > PARAMS_SHOWN ? `${text.slice(0, PARAMS_SHOWN)}...` : text})`;
}

interface Pending {
  method: string;
  params: object;
  /** Made at call time, its stack is read only on failure: the reply arrives on the socket reader, which has no caller. */
  site: Error;
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
}

export interface ConnectOptions {
  /** Abort socket connection and the hello handshake. */
  signal?: AbortSignal;
  /** The control socket path; `connect` sets it. */
  path?: string;
  /** Most events kept for `events()`; the oldest are dropped past this. Default 10000. */
  maxBufferedEvents?: number;
}

/**
 * One connection to an emulator. Requests may overlap on the client side and replies are matched by id, but the daemon serves a connection's
 * requests one at a time: it reads the next line only after it has answered the previous one. A `status` sent behind a running `step` is
 * answered when the step ends (measured: 46 s behind a 15 emulated s step at host load 20, 15 ms on a second connection). `watch` is that
 * second connection, for what must be answered while a job runs: progress reads and `job.cancel`.
 */
export class Client {
  #socket: net.Socket;
  #nextId = 1;
  #pending = new Map<number, Pending>();
  #text = '';
  #queue: EmuEvent[] = [];
  #waiter: (() => void) | null = null;
  #closed: Error | null = null;
  #max: number;
  #path: string | undefined;
  #watch: Promise<Client> | undefined;
  /** Events dropped because the buffer was full. */
  dropped = 0;

  /** Why the connection ended (the peer closed it, the socket failed, or `close` was called); null while it is open. */
  get closedReason(): Error | null {
    return this.#closed;
  }

  constructor(socket: net.Socket, options: ConnectOptions = {}) {
    this.#socket = socket;
    this.#max = options.maxBufferedEvents ?? 10000;
    this.#path = options.path;
    socket.setEncoding('utf8');
    socket.on('data', (chunk: string) => this.#onData(chunk));
    socket.on('close', () => this.#onClose(new Error('emulator closed the connection')));
    socket.on('error', (err) => this.#onClose(err));
  }

  #onData(chunk: string): void {
    this.#text += chunk;
    for (;;) {
      const nl = this.#text.indexOf('\n');
      if (nl < 0) return;
      const line = this.#text.slice(0, nl);
      this.#text = this.#text.slice(nl + 1);
      if (line.trim() !== '') this.#onMessage(JSON.parse(line));
    }
  }

  #onMessage(msg: {
    id?: number;
    method?: string;
    params?: EmuEvent;
    result?: unknown;
    error?: { code: number; message: string; data?: unknown };
  }): void {
    if (msg.method === 'event' && msg.params) {
      if (this.#queue.length >= this.#max) {
        this.#queue.shift();
        this.dropped++;
      }
      this.#queue.push(msg.params);
      this.#wake();
      return;
    }
    const pending = msg.id === undefined ? undefined : this.#pending.get(msg.id);
    if (!pending || msg.id === undefined) return;
    this.#pending.delete(msg.id);
    if (msg.error) {
      const err = new RpcError(msg.error.code, msg.error.message, msg.error.data);
      err.method = pending.method;
      // the message stays as callers match it; the stack names the call and the caller
      const caller = (pending.site.stack ?? '').split('\n').slice(2).join('\n');
      err.stack = `${err.name}: ${err.message} in ${callText(pending.method, pending.params)}\n${caller}`;
      pending.reject(err);
    } else pending.resolve(msg.result);
  }

  #onClose(err: Error): void {
    if (this.#closed) return;
    this.#closed = err;
    this.#closeSide();
    for (const p of this.#pending.values()) p.reject(err);
    this.#pending.clear();
    this.#wake();
  }

  #wake(): void {
    const w = this.#waiter;
    this.#waiter = null;
    w?.();
  }

  call<T = unknown>(method: string, params: object = {}): Promise<T> {
    if (this.#closed) return Promise.reject(this.#closed);
    const id = this.#nextId++;
    const site = new Error();
    return new Promise<T>((resolve, reject) => {
      this.#pending.set(id, { method, params, site, resolve: resolve as (v: unknown) => void, reject });
      this.#socket.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    });
  }

  /** Events received so far (after `eventsSubscribe`), oldest first; empties the buffer. */
  drainEvents(): EmuEvent[] {
    const out = this.#queue;
    this.#queue = [];
    return out;
  }

  /** Async iterator over pushed events; ends when the connection closes or `signal` aborts.
   * A `lagged` event from the daemon is yielded like any other. */
  async *events(signal?: AbortSignal): AsyncGenerator<EmuEvent> {
    for (;;) {
      const next = this.#queue.shift();
      if (next) {
        yield next;
        continue;
      }
      if (this.#closed || signal?.aborted) return;
      await new Promise<void>((resolve) => {
        this.#waiter = resolve;
        signal?.addEventListener('abort', () => resolve(), { once: true });
      });
    }
  }

  // ----- typed wrappers ------------------------------------------------------

  async hello(): Promise<{ schema_version: number; [key: string]: unknown }> {
    const r = await this.call<{ schema_version: number }>('hello', { min_schema: SCHEMA_VERSION });
    if (r.schema_version < SCHEMA_VERSION) {
      throw new RpcError(-32602, `host schema ${r.schema_version} is too old`);
    }
    return r;
  }
  status(): Promise<StatusResult> {
    return this.call('status');
  }
  firmwareLoad(params: FirmwareLoadParams): Promise<FirmwareLoadResult> {
    return this.call('firmware.load', params);
  }
  restart(autoNo = false): Promise<Record<string, unknown>> {
    return this.call('restart', autoNo ? { auto_no: true } : {});
  }
  step(instructions: number, extra: { timeout_wall_s?: number } = {}): Promise<Record<string, unknown>> {
    return this.call('step', { instructions, ...extra });
  }
  runUntil(params: RunUntilParams): Promise<Record<string, unknown>> {
    return this.call('run_until', params);
  }
  inputButton(code: number, down = true, atInstr?: number): Promise<unknown> {
    return this.call('input.button', opt({ code, down, at_instr: atInstr }));
  }
  inputTurn(encoder: number, detents = 1, atInstr?: number): Promise<unknown> {
    return this.call('input.turn', opt({ encoder, detents, at_instr: atInstr }));
  }
  inputTap(code: number, hold = 40_000_000, atInstr?: number): Promise<unknown> {
    return this.call('input.tap', opt({ code, hold, at_instr: atInstr }));
  }
  /** `fromNow`: each `at_instr` counts from the daemon's elapsed count at placement; the reply's `base` is that count. */
  inputSchedule(events: InputScheduleEvent[], fromNow = false): Promise<{ placed: number; base: number }> {
    return this.call<{ placed: number; base: number }>(
      'input.schedule',
      opt({ events, from_now: fromNow || undefined }),
    );
  }
  framebufferGet(params: FramebufferParams = {}): Promise<FramebufferResult> {
    return this.call('framebuffer.get', params);
  }
  /** Hex SHA-256 of the 1024 decoded OLED bytes, without transferring them. */
  async frameHash(): Promise<string> {
    const r = await this.framebufferGet({ hash: true, data: false });
    if (!r.sha256) throw new Error('framebuffer.get returned no sha256');
    return r.sha256;
  }
  ledsGet(): Promise<LedsResult> {
    return this.call('leds.get');
  }
  eventsSubscribe(kinds: string[] = []): Promise<unknown> {
    return this.call('events.subscribe', kinds.length ? { kinds } : {});
  }
  cardLoad(dir: string): Promise<{ card: string; [key: string]: unknown }> {
    return this.call('card.load', { dir });
  }
  /** `stallMs` sets the stall threshold in emulated ms (0 disables); omit to read. */
  watchdogConfig(stallMs?: number): Promise<WatchdogResult> {
    return this.call('watchdog.config', opt({ stall_ms: stallMs }));
  }
  /** One guest longword, null when unmapped. */
  async memPeek(addr: number): Promise<number | null> {
    const r = await this.call<{ value: number | null }>('mem.cf.peek', { addr });
    return r.value === null ? null : Number(r.value);
  }
  /**
   * `count` reads of the longwords at `addrs`, the first now and then one every `every` base-rate instructions of emulated time (132000 a ms),
   * taken inside the emulator with no round trip between two reads. `at` of a sample is the emulated time of its read in the same unit.
   */
  memSample(addrs: number[], every: number, count: number): Promise<MemSampleResult> {
    return this.call('mem.cf.sample', { addrs, every, count });
  }
  guardSet(params: GuardSetParams): Promise<unknown> {
    return this.call('guard.set', params);
  }
  guardReport(): Promise<GuardReport> {
    return this.call('guard.report');
  }
  guardClear(): Promise<unknown> {
    return this.call('guard.clear');
  }
  /** Set the ColdFire PC probe; kept for every runtime installed later, so set before `firmware.load` or `restart` for a probe from reset. */
  pcProbeSet(params: PcProbeSetParams): Promise<{ probes: number }> {
    return this.call('pc.probe.set', params);
  }
  pcProbeReport(): Promise<PcProbeReport> {
    return this.call('pc.probe.report');
  }
  pcProbeClear(): Promise<unknown> {
    return this.call('pc.probe.clear');
  }
  /**
   * Record which ColdFire instructions run in the `[lo, hi)` ranges, from now on and in every runtime installed later (so a call before
   * `firmware.load` records the boot and survives reloads). Drops earlier hits.
   */
  coverageStart(ranges: [number, number][]): Promise<{ ranges: number }> {
    return this.call('coverage.start', { ranges });
  }
  /**
   * The start addresses of the instructions run since the start or the last reset, ascending; `reset` begins the next window and keeps recording.
   * `hits` are the running runtime's; `retired` holds those of each runtime a reload replaced, apart by generation: their addresses name code of
   * another load generation, so they never resolve against the running one's load table.
   */
  coverageDump(reset = false): Promise<{
    generation: number;
    ranges: [number, number][];
    hits: number[];
    retired: { generation: number; hits: number[] }[];
  }> {
    return this.call('coverage.dump', { reset });
  }
  coverageStop(): Promise<unknown> {
    return this.call('coverage.stop');
  }
  quit(): Promise<unknown> {
    return this.call('quit');
  }

  /** `status` over the watch connection: answered during a `step` or `run_until` on this one. */
  watchStatus(): Promise<StatusResult> {
    return this.#onSide((side) => side.status());
  }

  /** `job.cancel` over the watch connection: it ends a job whose reply this connection is still waiting for. */
  cancelJob(): Promise<unknown> {
    return this.#onSide((side) => side.call('job.cancel'));
  }

  /**
   * The one place of the watch connection's lifecycle. It is opened on first use, dropped when a call on it fails (the next call opens
   * it again), and closed with this client, whichever way this one closes. After that, no call opens a socket.
   */
  async #onSide<T>(use: (side: Client) => Promise<T>): Promise<T> {
    if (this.#closed) throw this.#closed;
    const path = this.#path;
    if (!path) throw new Error('this client has no socket path for a watch connection');
    const opening = (this.#watch ??= connect(path));
    try {
      const side = await opening;
      if (this.#closed) {
        side.close();
        throw this.#closed;
      }
      return await use(side);
    } catch (error) {
      if (this.#watch === opening) this.#watch = undefined;
      void opening.then((side) => side.close()).catch(() => {});
      throw error;
    }
  }

  #closeSide(): void {
    const opening = this.#watch;
    this.#watch = undefined;
    void opening?.then((side) => side.close()).catch(() => {});
  }

  /** Close the socket and the watch connection (does not stop the daemon). `reason` is what every pending call rejects with. */
  close(reason?: Error): void {
    this.#onClose(reason ?? new Error('client closed'));
    this.#socket.destroy();
  }
}

function opt(params: Record<string, unknown>): Record<string, unknown> {
  return Object.fromEntries(Object.entries(params).filter(([, v]) => v !== undefined));
}

/** Connect to a control socket and run the `hello` handshake. */
export function connect(socketPath: string, options: ConnectOptions = {}): Promise<Client> {
  return new Promise((resolve, reject) => {
    const socket = net.createConnection({ path: socketPath, signal: options.signal });
    socket.once('error', reject);
    socket.once('connect', () => {
      socket.off('error', reject);
      const client = new Client(socket, { ...options, path: socketPath });
      client.hello().then(
        () => resolve(client),
        (err) => {
          client.close();
          reject(err);
        },
      );
    });
  });
}
