// The host side of the sampler of the debug module (modules/tool/digikit/debug, "Sampler"): its operations and their bytes, and a window as
// dk.profile rows. How a command reaches the target is the port `SamplerPort`, which a `DkSession` is.
import type { Cpu } from './dkprof.ts';

/** A counter of a dk.profile (packages/dkprof `Raw`). */
export interface ProfileRaw {
  cpu: Cpu;
  addr: number;
  count: number;
  series: string;
}

export interface SamplerPort {
  /** `state`: PROFILE_STATE with `body`; `read`: PROFILE_READ with `body`. */
  sampler(command: 'state' | 'read', body: Uint8Array): Promise<Uint8Array>;
}

/** The operations of PROFILE_STATE. */
export const SAMPLER_OP = { start: 5, stop: 6, state: 7 } as const;
export const SAMPLER_RATE = { min: 100, max: 4000, default: 1000 } as const;

const STATUS = ['off', 'running', 'lapsed', 'lost', 'unavailable'] as const;
export type SamplerStatus = (typeof STATUS)[number];

export interface SamplerState {
  status: SamplerStatus;
  rate: number;
  /** The last closed window. */
  window: number;
}

export interface SamplerWindow extends SamplerState {
  /** All samples of the window. */
  taken: number;
  /** Samples in an idle loop; in no row. */
  idle: number;
  /** Samples that interrupted an interrupt handler. */
  handler: number;
  /** Samples outside RAM; in no row. */
  outside: number;
  /** Samples that found no slot in the table; in no row. */
  dropped: number;
  rows: { addr: number; count: number }[];
}

/** The most reads that one close of a window takes (the module closes a window in steps). */
const CLOSE_READS = 8;
const STATE_BYTES = 8;
const PAGE_HEADER = 32;
const ROW = 8;
const VERSION = 1;

function parseState(bytes: Uint8Array): SamplerState {
  const status = STATUS[bytes[1] ?? STATUS.length];
  if (bytes.length < STATE_BYTES || bytes[0] !== VERSION || !status) throw new Error('sampler: malformed reply');
  const view = new DataView(bytes.buffer, bytes.byteOffset);
  return { status, rate: view.getUint16(2), window: view.getUint32(4) };
}

function parsePage(bytes: Uint8Array) {
  const state = parseState(bytes);
  if (bytes.length < PAGE_HEADER || (bytes.length - PAGE_HEADER) % ROW) throw new Error('sampler: malformed page');
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const word = (at: number) => view.getUint32(at);
  const rows = Array.from({ length: (bytes.length - PAGE_HEADER) / ROW }, (_, i) => ({
    addr: word(PAGE_HEADER + i * ROW),
    count: word(PAGE_HEADER + i * ROW + 4),
  }));
  return {
    ...state,
    taken: word(8),
    idle: word(12),
    handler: word(16),
    outside: word(20),
    dropped: word(24),
    total: view.getUint16(28),
    rows,
  };
}

const be = (...words: [value: number, bytes: 1 | 2 | 4][]) => {
  const out = new Uint8Array(words.reduce((n, [, bytes]) => n + bytes, 0));
  const view = new DataView(out.buffer);
  let at = 0;
  for (const [value, bytes] of words) {
    if (bytes === 1) view.setUint8(at, value);
    else if (bytes === 2) view.setUint16(at, value);
    else view.setUint32(at, value);
    at += bytes;
  }
  return out;
};

export function samplerClient(port: SamplerPort) {
  const change = async (...words: Parameters<typeof be>) => parseState(await port.sampler('state', be(...words)));
  return {
    start: (rate: number) => change([SAMPLER_OP.start, 1], [rate, 2]),
    stop: () => change([SAMPLER_OP.stop, 1]),
    state: () => change([SAMPLER_OP.state, 1]),
    /** The window after `after`: the first page ends the running one (in one or more reads), the others are of the same closed window. */
    async read(after: number): Promise<SamplerWindow> {
      const page = async (first: number) => parsePage(await port.sampler('read', be([after, 4], [first, 2])));
      let first = await page(0);
      // the same number: the module has not yet closed the next window
      for (let reads = 1; first.status === 'running' && first.window === after; reads++) {
        if (reads === CLOSE_READS) throw new Error('sampler: the window did not close');
        first = await page(0);
      }
      const { total, rows, ...window } = first;
      while (window.status === 'running' && rows.length < total) {
        const next = await page(rows.length);
        if (next.window !== window.window || !next.rows.length)
          throw new Error('sampler: the window changed while read');
        rows.push(...next.rows);
      }
      return { ...window, rows };
    },
  };
}

export type SamplerClient = ReturnType<typeof samplerClient>;

/** The rows of a window as dk.profile counters: sampled program counters of the main ColdFire. Idle samples have no address and no row. */
export function samplerProfileRows(window: SamplerWindow): ProfileRaw[] {
  return window.rows.map(({ addr, count }) => ({ cpu: 'cf', addr, count, series: 'pc' }));
}
