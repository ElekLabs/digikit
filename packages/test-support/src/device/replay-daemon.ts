// Replay of a semantic trace (packages/dk-session/src/trace-recorder.ts) as a fake daemon under the real DkSession, RuntimeEvents, Ui and test body
// (dormant test tooling, docs/TESTING.md "Semantic traces").
// The fake sits at the daemon seam, two small pieces:
//   transport  answers every host command with the next recorded reply of that command (verifying the request body), and answers LOG pages
//              from the recorded event store: an event is visible once the actions (inputs, non-LOG requests) that preceded its first read happened
//   client     inputs (counted as actions), memory words (the recorded reads), step and status (a virtual emulated clock, always paused)
import { bytesOfHex, decode8in7, frame, hexOf, type DkTransport, type TraceRecord } from '@digi/dk-session';

interface Stamp {
  a: number;
  ms: number;
}
/** A trace line, by kind: the fields a replay reads. A line of another kind carries none of them. */
type Rec =
  | (Stamp & { kind: 'req'; cmd: number; body: string; reply: string; status: number })
  | (Stamp & { kind: 'read'; addr: number; word: number })
  | (Stamp & { kind: 'event'; seq: number; t: number; k: number; flags: number; args: number[] })
  | (Stamp & { kind: 'mark'; test: string })
  | (Stamp & { kind: 'other' });
type Req = Extract<Rec, { kind: 'req' }>;
type Event = Extract<Rec, { kind: 'event' }>;

const field = (r: TraceRecord, key: string): unknown => r[key];
const num = (r: TraceRecord, key: string): number => {
  const v = field(r, key);
  if (typeof v !== 'number') throw new Error(`the trace has a '${r.kind}' line without a number '${key}'`);
  return v;
};
const str = (r: TraceRecord, key: string): string => {
  const v = field(r, key);
  if (typeof v !== 'string') throw new Error(`the trace has a '${r.kind}' line without a text '${key}'`);
  return v;
};
const nums = (r: TraceRecord, key: string): number[] => {
  const v = field(r, key);
  if (!Array.isArray(v)) throw new Error(`the trace has a '${r.kind}' line without a list '${key}'`);
  return v.map((x: unknown) => {
    if (typeof x !== 'number') throw new Error(`the trace has a '${r.kind}' line with a non-number in '${key}'`);
    return x;
  });
};

/** A parsed trace line as the typed record its kind has: a missing or mistyped field fails where the trace is read. */
function recOf(r: TraceRecord): Rec {
  const at = { a: r.a, ms: r.ms };
  switch (r.kind) {
    case 'req':
      return {
        ...at,
        kind: 'req',
        cmd: num(r, 'cmd'),
        body: str(r, 'body'),
        reply: str(r, 'reply'),
        status: num(r, 'status'),
      };
    case 'read':
      return { ...at, kind: 'read', addr: num(r, 'addr'), word: num(r, 'word') };
    case 'event':
      return {
        ...at,
        kind: 'event',
        seq: num(r, 'seq'),
        t: num(r, 't'),
        k: num(r, 'k'),
        flags: num(r, 'flags'),
        args: nums(r, 'args'),
      };
    case 'mark':
      return { ...at, kind: 'mark', test: str(r, 'test') };
    default:
      return { ...at, kind: 'other' };
  }
}

const INSNS_PER_MS = 132_000;
const LOG = 0x20;
const PAGE = 6;

export class TraceDivergence extends Error {}

export class ReplayDaemon {
  elapsed = 0;
  done: number;
  private readonly events: Event[];
  private readonly reqs = new Map<number, Req[]>();
  private readonly reads = new Map<number, number[]>();
  private readonly lastRead = new Map<number, number>();
  private ready: Uint8Array[] = [];
  private readonly all = new Map<number, Req>();
  fallbacks = 0;
  /** The first request the trace could not answer; a test that swallowed the thrown error still fails on it. */
  divergence: TraceDivergence | undefined;

  constructor(trace: TraceRecord[], test: string) {
    const records = trace.map(recOf);
    const at = records.findIndex((r) => r.kind === 'mark' && r.test === test);
    if (at < 0) throw new Error(`the trace has no test named '${test}'`);
    const next = records.findIndex((r, i) => i > at && r.kind === 'mark');
    const seg = records.slice(at + 1, next < 0 ? undefined : next);
    for (const r of records.slice(0, at)) if (r.kind === 'req') this.all.set(r.cmd, r);
    this.done = records[at]!.a;
    this.elapsed = seg[0]?.ms ?? 0;
    this.events = records.filter((r): r is Event => r.kind === 'event');
    for (const r of seg) {
      if (r.kind === 'req') (this.reqs.get(r.cmd) ?? this.reqs.set(r.cmd, []).get(r.cmd)!).push(r);
      if (r.kind === 'read') (this.reads.get(r.addr) ?? this.reads.set(r.addr, []).get(r.addr)!).push(r.word);
    }
    this.test = test;
  }
  readonly test: string;

  private logReply(from: number): Uint8Array {
    const visible = this.events.filter((e) => e.a <= this.done);
    const oldest = visible[0]?.seq ?? 0;
    const newest = visible.reduce((m, e) => Math.max(m, e.seq), 0);
    const page = from === 0xffffffff ? [] : visible.filter((e) => e.seq >= from).slice(0, PAGE);
    const out = new Uint8Array(9 + 32 * page.length);
    const v = new DataView(out.buffer);
    v.setUint32(0, oldest);
    v.setUint32(4, newest);
    out[8] = page.length;
    page.forEach((e, i) => {
      const at = 9 + 32 * i;
      v.setUint32(at, e.seq);
      v.setUint32(at + 4, e.t);
      v.setUint16(at + 8, e.k);
      v.setUint16(at + 10, e.flags);
      e.args.forEach((x: number, k: number) => v.setUint32(at + 12 + 4 * k, x >>> 0));
    });
    return out;
  }

  transport: DkTransport = {
    send: (msg) => {
      const cmd = msg[5]! & 0x7f;
      try {
        this.answer(msg, cmd);
      } catch (error) {
        if (error instanceof TraceDivergence) this.divergence ??= error;
        throw error;
      }
    },
    recv: async () => this.ready.shift() ?? null,
  };

  private answer(msg: Uint8Array, cmd: number): void {
    const seq = msg[6]!;
    const body = decode8in7(msg.subarray(7, msg.length - 1));
    let status = 0;
    let reply: Uint8Array;
    if (cmd === LOG) {
      const from = new DataView(body.buffer, body.byteOffset, body.byteLength).getUint32(0);
      reply = this.logReply(from);
    } else {
      let rec = this.reqs.get(cmd)?.shift();
      // state a real DkSession caches (INFO, once per session) was asked in an earlier test of the recorded suite: the last reply of that command
      if (!rec && this.all.has(cmd)) {
        rec = this.all.get(cmd);
        this.fallbacks++;
      }
      if (!rec)
        throw new TraceDivergence(
          `replay of '${this.test}': first unmatched request 0x${cmd.toString(16)} ${hexOf(body)}: the trace has no more replies for this command`,
        );
      if (!rec.body.startsWith('len') && rec.body !== hexOf(body))
        throw new TraceDivergence(
          `replay of '${this.test}': first unmatched request 0x${cmd.toString(16)}: sent ${hexOf(body)}, the trace has ${rec.body}`,
        );
      status = rec.status;
      reply = rec.reply.startsWith('len') ? new Uint8Array() : bytesOfHex(rec.reply);
      this.done++;
    }
    const payload = new Uint8Array(1 + reply.length);
    payload[0] = status & 0xff;
    payload.set(reply, 1);
    this.ready.push(frame(cmd | 0x40, seq, payload));
  }

  client = {
    inputTap: async () => {
      this.done++;
      return null;
    },
    inputButton: async () => {
      this.done++;
      return null;
    },
    inputTurn: async () => {
      this.done++;
      return null;
    },
    memPeek: async (addr: number) => {
      const q = this.reads.get(addr);
      const w = q && q.length > 0 ? q.shift()! : this.lastRead.get(addr);
      if (w === undefined) return null;
      this.lastRead.set(addr, w);
      return w;
    },
    step: async (instructions: number) => {
      this.elapsed += instructions / INSNS_PER_MS;
      return {};
    },
    status: async () => this.status(),
    call: async (method: string) => {
      throw new TraceDivergence(`the fake daemon has no '${method}'`);
    },
  };

  status() {
    return {
      mode: 'paused',
      elapsed: this.elapsed * INSNS_PER_MS,
      epoch: 0,
      job: null,
      scheduled_inputs: 0,
      audio: null,
      heartbeat: { stalled: false, stall_count: 0, stall_ms: 1000 },
      cf: { input_pending: 0, ready: true, error: null, phase: 'run', pc: 0, icount: this.elapsed * INSNS_PER_MS },
    };
  }
}
