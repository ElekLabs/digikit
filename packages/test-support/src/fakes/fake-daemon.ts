import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { bytesOfHex, hexOf } from '@digi/dk-session';
import { FakeDevice } from '../fakedevice.ts';

/** Instructions per emulated millisecond (the daemon's `elapsed` unit). */
const INSNS_PER_MS = 132_000;

/** One request the fake daemon answered, in order. */
export interface FakeCall {
  method: string;
  params: Record<string, unknown>;
}

/**
 * A daemon that speaks the control protocol of `digi-emud` over a unix socket and names it in `current.json` of its run directory, as the real one
 * does: `connect`, `readSocket` and `Session.attach` run unchanged against it, with no emulator. It is paused, so time passes when the harness
 * steps it (`step`, `run_until` of `elapsed`), and it carries a `FakeDevice` behind the emulator's USB (`midi.usb.in`, `midi.usb.out`), so the
 * harness's `DkSession` and `RuntimeEvents` run through the whole chain. A test sets the fields below to shape what the daemon answers.
 */
export class FakeDaemon {
  readonly runDir: string;
  readonly device = new FakeDevice();

  readonly calls: FakeCall[] = [];
  /** `status.mode`: `paused` (time passes by step) or `free` (it passes by itself, which this fake never does). */
  mode = 'paused';
  /** Emulated instructions since the start. */
  elapsed = 0;
  /** Emulated ms that pass on every status read, for a clock that waits on a running daemon (`freeClock`); 0: only a step advances time. */
  msPerRead = 0;
  /** `status.cf.input_pending`: counts down by one on each status read (inputs the guest has not taken yet). */
  pending = 0;
  /** `status.cf.error`, and with it the phase `fault`. */
  cfError: string | null = null;
  /** Guest words by address (`mem.cf.peek`); an address not here is unmapped (null). */
  readonly words = new Map<number, number>();
  /** Methods that answer an error, by method name. */
  readonly errors = new Map<string, { code: number; message: string; data?: unknown }>();
  /** Methods that get no answer at all (a daemon that is busy or stopped). */
  readonly silent = new Set<string>();
  /** What the guest does on a request, by method name: runs after the request is recorded and before it is answered (a knob that moves on `input.turn`). */
  readonly on = new Map<string, (params: Record<string, unknown>) => void>();
  #server: net.Server;
  #sockets = new Set<net.Socket>();

  private constructor(runDir: string, server: net.Server) {
    this.runDir = runDir;
    this.#server = server;
  }

  static async start(): Promise<FakeDaemon> {
    const runDir = fs.mkdtempSync(path.join(os.tmpdir(), 'digi-fake-daemon-'));
    const socket = path.join(runDir, 'fake.sock');
    let daemon!: FakeDaemon;
    const server = net.createServer((conn) => daemon.#serve(conn));
    daemon = new FakeDaemon(runDir, server);
    daemon.device.logSink = true;
    await new Promise<void>((resolve) => server.listen(socket, resolve));
    fs.writeFileSync(path.join(runDir, 'current.json'), JSON.stringify({ socket }));
    return daemon;
  }

  /** Push an event to every connected client (the daemon's `event` notification). */
  emit(event: Record<string, unknown>): void {
    for (const conn of this.#sockets)
      conn.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'event', params: event })}\n`);
  }

  /** The requests of METHOD, in order. */
  of(method: string): FakeCall[] {
    return this.calls.filter((c) => c.method === method);
  }

  async close(): Promise<void> {
    for (const conn of this.#sockets) conn.destroy();
    await new Promise<void>((resolve) => this.#server.close(() => resolve()));
    fs.rmSync(this.runDir, { recursive: true, force: true });
  }

  status() {
    this.elapsed += this.msPerRead * INSNS_PER_MS;
    const pending = this.pending;
    this.pending = Math.max(0, this.pending - 1);
    return {
      mode: this.mode,
      elapsed: this.elapsed,
      epoch: 1,
      job: null,
      scheduled_inputs: 0,
      audio: null,
      heartbeat: { stalled: false, stall_count: 0, stall_ms: 1000 },
      cf: {
        input_pending: pending,
        ready: true,
        error: this.cfError,
        phase: this.cfError ? 'fault' : 'run',
        pc: 0x1000,
        icount: this.elapsed,
      },
    };
  }

  #serve(conn: net.Socket): void {
    this.#sockets.add(conn);
    conn.on('close', () => this.#sockets.delete(conn));
    conn.on('error', () => {});
    conn.setEncoding('utf8');
    let text = '';
    conn.on('data', (chunk: string) => {
      text += chunk;
      for (let nl = text.indexOf('\n'); nl >= 0; nl = text.indexOf('\n')) {
        const line = text.slice(0, nl);
        text = text.slice(nl + 1);
        if (line.trim() !== '') this.#answer(conn, JSON.parse(line));
      }
    });
  }

  #answer(conn: net.Socket, req: { id: number; method: string; params: Record<string, unknown> }): void {
    const { id, method, params } = req;
    const send = (body: object): void => void conn.write(`${JSON.stringify({ jsonrpc: '2.0', id, ...body })}\n`);
    this.calls.push({ method, params });
    if (this.silent.has(method)) return;
    const failure = this.errors.get(method);
    if (failure) return send({ error: failure });
    this.on.get(method)?.(params);
    switch (method) {
      case 'hello':
        return send({ result: { schema_version: 1 } });
      case 'status':
        return send({ result: this.status() });
      case 'step':
        this.elapsed += Number(params.instructions);
        return send({ result: { icount: this.elapsed } });
      case 'run_until':
        this.elapsed = Math.max(this.elapsed, Number(params.elapsed ?? this.elapsed));
        return send({ result: { icount: this.elapsed } });
      case 'input.tap':
        return send({ result: { release_at: (this.elapsed + Number(params.hold)) / INSNS_PER_MS } });
      case 'mem.cf.peek':
        return send({ result: { value: this.words.get(Number(params.addr)) ?? null } });
      case 'mem.cf.poke':
        this.words.set(Number(params.addr), Number(params.value) >>> 0);
        return send({ result: {} });
      case 'midi.usb.in':
        this.device.send(bytesOfHex(String(params.bytes)));
        return send({ result: {} });
      case 'midi.usb.out': {
        const next = this.device.queue.shift();
        return send({ result: next ? { hex: hexOf(next) } : {} });
      }
      case 'quit':
        send({ result: {} });
        return void setImmediate(() => conn.end());
      default:
        // events.subscribe, watchdog.config, restart, input.button, input.turn, run.mode, job.cancel: accepted, recorded in `calls`
        return send({ result: {} });
    }
  }
}
