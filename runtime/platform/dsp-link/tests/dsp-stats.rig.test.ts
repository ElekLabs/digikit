/**
 * The DSP stats window in the block tail of core/dsp-link (docs/plans/profiling.md 13.1, P8d) on the SHARC-only rig, DT2 and DN2: window 3 (the control
 * words), the window pointer the services test, the fold of a block (blocks, the largest stock block delta, overruns, the largest block of each row) and the
 * pages of the window streamed through our bytes of the rows.
 *
 * The rig calls `_dl_hook` the way the stock block handler reaches it: I4 the reply record, R2 the record's first word (the stock block delta rotated by 16
 * bits), I6 the handler's frame whose word -3 points to the receive ring. The ring holds the chunk the ColdFire would have written into the frame tail.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  DATA_BASE,
  CODE_BASE,
  ROOT,
  SW_ALIAS_BASE,
  STOCK_BP,
  assembleSource,
  REPLY_ACK,
  REPLY_ACK_WORDS,
  REPLY_ASK,
  REPLY_BEAT_MASK,
  REPLY_DIAG,
  REPLY_DIAG_WORDS,
  REPLY_FAULT_SHIFT,
  REPLY_PLAYHEAD_BYTE,
  REPLY_STATS,
  REPLY_STATS_WORDS,
  REPLY_BEAT_BYTE,
  REPLY_WHO_BYTE,
  REPLY_WHO_SLOT,
  diagWord,
  link,
  nw,
  openRig,
  placeData,
  replyWord,
  sharcIncludeDirs,
  strayBytes,
  type CallResult,
  type Op,
  type RigPort,
} from '@digi/sharc-rig-kit';

const MOD = path.join(ROOT, 'runtime/platform/dsp-link');
const [REC, RING, FRAME, DVDIAG, FXDIAG, DVREC, FXREC] = [
  0x20090000, 0x20092000, 0x20093800, 0x20094000, 0x20094100, 0x20094200, 0x20094210,
];
const DL_MAGIC = 0xd15c;
/** The record as the engine leaves it for the tail: 0x2af words (0xabc bytes). */
const REC_WORDS = 0x2af;
const STATS_MAGIC = 0x57a7;
const WINDOW_WORDS = 100;
const HEAD = 4;
const ROW = 6;
const u32 = (n: number): number => n >>> 0;
const rotl16 = (d: number): number => u32((d << 16) | (d >>> 16));

/** The tail as the rig runs it. `withoutStats` drops the whole stats part of the tail (the test of the window pointer and the fold): the baseline of the off cost. */
function build(device: 'dt2' | 'dn2', withoutStats: boolean) {
  const file = path.join(MOD, 'src/dsp', `${device}.s`);
  const object = assembleSource(file, sharcIncludeDirs(MOD), (t) => {
    // the area is 512 KB: the rig needs a few words of it only (window 0 is not used here)
    let x = t.replace(/\.PKBSS _dl_area, DL_AREA_BYTES;/, '.PKBSS _dl_area, 4096;');
    if (withoutStats) x = x.replace(/^_dl_out:\n[\s\S]*?^_dl_nost:\n/m, '_dl_out:\n');
    return x;
  });
  const tailOff = Number(/#define DL_TAIL_OFF (\d+)/.exec(readFileSync(path.join(MOD, `build/gen/device-${device}.inc`), 'utf8'))![1]);
  const layout = placeData([object], DATA_BASE);
  const externs: Record<string, number> = {
    _dl_back: STOCK_BP,
    _dl_win1_base: 0,
    _dl_win1_rows: 0,
    _dl_win2_base: 0,
    _dl_win2_rows: 0,
    _dv_diag: DVDIAG,
    _dv_rec: DVREC,
    _fx_diag: FXDIAG,
    _fx_rec: FXREC,
    _dk_rec: 0,
    ...layout.data,
  };
  const linked = link(object, CODE_BASE, externs);
  return { linked, data: layout.data, inits: layout.inits, hook: linked.symbols._dl_hook!, tailOff };
}

type Built = ReturnType<typeof build>;

class TailRig {
  private port!: RigPort;
  private readonly pending: Op[] = [];
  readonly b: Built;
  private constructor(b: Built) {
    this.b = b;
  }

  static async open(b: Built): Promise<TailRig> {
    const rig = new TailRig(b);
    const poke: [number, number][] = [];
    for (const init of b.inits) {
      const view = new DataView(init.bytes.buffer, init.bytes.byteOffset, init.bytes.byteLength);
      for (let k = 0; k < init.bytes.length / 4; k++)
        poke.push([nw(init.address) + k, init.bss ? 0xffffffff : view.getUint32(4 * k, true)]);
    }
    for (const [base, words] of [
      [REC, 0x800],
      [RING, 0x400],
      [FRAME, 8],
      [DVDIAG, 32],
      [FXDIAG, 8],
      [DVREC, 4],
      [FXREC, 4],
    ] as const)
      for (let k = 0; k < words; k++) poke.push([nw(base) + k, 0]);
    const { port } = await openRig({
      return_sw: 0xb9f100,
      breaks: [STOCK_BP],
      code: [{ address: SW_ALIAS_BASE + 2 * b.linked.baseSw, hex: b.linked.codeBoot }],
      ops: [{ poke }],
    });
    rig.port = port;
    return rig;
  }

  close = (): Promise<void> => this.port.close();
  poke(address: number, word: number): void {
    const last = this.pending.at(-1);
    if (last && 'poke' in last) last.poke.push([address, u32(word)]);
    else this.pending.push({ poke: [[address, u32(word)]] });
  }
  sym = (name: string): number => this.b.data[name]!;

  /** A chunk of the ColdFire in the ring: `n` payload words into window `win` at word `off`, transfer `xid`; `end` = an END chunk. */
  chunk(o: { win: number; off: number; payload: number[]; xid: number; idx?: number; end?: boolean }): void {
    const idx = o.idx ?? 0;
    const n = o.end ? 0 : o.payload.length;
    const w0 = u32(DL_MAGIC | (idx << 16) | (o.win << 30));
    const w1 = u32((o.end ? 1 << 26 : o.off | (n << 17)) | (o.xid << 27));
    let s1 = u32(w0 + w1);
    let s2 = u32(w0 + s1);
    const words = [w0, w1, ...(o.end ? [] : o.payload)];
    for (const w of o.end ? [] : o.payload) {
      s1 = u32(s1 + w);
      s2 = u32(s2 + s1);
    }
    words.push(u32(s1 ^ s2));
    words.forEach((w, k) => this.poke(nw(RING + this.b.tailOff) + k, w));
  }

  /** One call of the tail. The record is filled first, as the engine does: with `fill`, its word `k` (0 without). */
  async block(
    stockDelta: number,
    reads: [number, number][] = [],
    fill: (k: number) => number = () => 0,
  ): Promise<{ res: CallResult; words: (number | null)[][] }> {
    for (let k = 0; k < REC_WORDS; k++) this.poke(nw(REC) + k, fill(k));
    this.poke(nw(FRAME) - 3, RING);
    const regs = { I4: REC, I6: FRAME, I7: FRAME, R2: rotl16(stockDelta), R1: 0, M5: 0, M6: 1, L2: 0, L3: 0 };
    const [res] = (await this.port.run([
      ...this.pending.splice(0),
      { call: { pc: this.b.hook, regs, max_steps: 5000, reads, read_regs: [] } },
    ])) as [CallResult];
    const near = Object.entries(this.b.linked.symbols)
      .filter(([, at]) => at <= res.final_pc)
      .toSorted((x, y) => y[1] - x[1])[0];
    expect(res.halt, `the tail returns to the block handler (stopped at ${near?.[0]} + ${res.final_pc - (near?.[1] ?? 0)})`).toBe('breakpoint');
    expect(res.final_pc).toBe(STOCK_BP);
    return { res, words: res.reads };
  }

  async peek(address: number, count = 1): Promise<number[]> {
    const { words } = await this.block(0, [[nw(address), count]]).catch(() => ({ words: [[]] }));
    return (words[0] ?? []).map((x) => x ?? 0);
  }
}

const row = (w: readonly number[], r: number) => w.slice(HEAD + ROW * r, HEAD + ROW * (r + 1));

for (const device of ['dt2', 'dn2'] as const) {
  describe(`stats in the block tail on ${device.toUpperCase()}`, () => {
    const on = build(device, false);
    const base = build(device, true);

    /** Window 3 written (stats on, generation, period) and the transfer ended, as the runtime's `dk_dsp_stats_ctl` would. */
    async function started(b: Built, o: { on?: number; gen?: number; period?: number } = {}): Promise<TailRig> {
      const rig = await TailRig.open(b);
      rig.chunk({ win: 3, off: 0, payload: [o.on ?? 1, o.gen ?? 7, o.period ?? 1000], xid: 1 });
      await rig.block(0);
      rig.chunk({ win: 3, off: 0, payload: [], xid: 1, end: true });
      await rig.block(0);
      // the two blocks above were folded too: start the counts from 0 (what a clear generation does)
      for (let k = 0; k < 104; k++) rig.poke(nw(rig.sym('_dk_stats')) + k, 0);
      rig.poke(nw(rig.sym('_dl_stpage')), 0);
      return rig;
    }

    // Only the Digitone II has the tail slot `block_tail` (DSP_LINK module.toml): a service's block work is jumped to when the slot is filled.
    it.runIf(device === 'dn2')('a filled tail slot is jumped to, and its return leaves the tail as an empty one does', async () => {
      const rig = await TailRig.open(on);
      try {
        const saved = nw(rig.sym('_dl_svm13'));
        rig.poke(saved, 0xdead);
        await rig.block(0);
        expect(await rig.peek(rig.sym('_dl_svm13')), 'an empty slot saves nothing').toEqual([0xdead]);
        rig.poke(nw(rig.sym('_dl_slots')) + 4, on.linked.symbols._dl_chain_ret!);
        await rig.block(0);
        expect(await rig.peek(rig.sym('_dl_svm13')), 'the slot was taken').not.toEqual([0xdead]);
      } finally {
        await rig.close();
      }
    });

    // Finding 257: the firmware reads or sends to USB every byte of the record but the two of `status`. The tail writes one of them in every block
    // (the services the other); anything else is written only while asked, or while a track is selected (the playhead).
    describe('what a block changes in the record', () => {
      // audio-like words, different in every byte
      const stock = (k: number): number => u32(Math.imul(k + 1, 0x9e3779b1));
      const before = Array.from({ length: REC_WORDS }, (_, k) => stock(k));
      const PLAY_WORD = REPLY_PLAYHEAD_BYTE / 4;
      const STATUS_WORD = REPLY_BEAT_BYTE >> 2;
      /** The status byte: the top byte of its DSP word. */
      const status = (after: readonly (number | null)[]) => u32(after[STATUS_WORD] ?? 0) >>> 24;
      /** The record bytes (as the ColdFire counts them) that differ from stock's and are neither the status byte nor one of the words 0 to `words` of the rows. */
      const stray = (after: readonly (number | null)[], words: number) => strayBytes(before, after, words).filter((at) => at !== REPLY_BEAT_BYTE);
      const ask = (rig: TailRig, word: number) => rig.poke(nw(RING + rig.b.tailOff), word);
      const record = async (rig: TailRig) => (await rig.block(0, [[nw(REC), REC_WORDS]], stock)).words[0]!;

      it('no transfer, no reader, no track selected: the record is the engine\'s but for the status byte', async () => {
        const rig = await TailRig.open(on);
        try {
          const first = await record(rig);
          const second = await record(rig);
          expect([stray(first, 0), stray(second, 0)]).toEqual([[], []]);
          expect(status(second) & REPLY_BEAT_MASK, 'the block count').toBe((status(first) + 1) & REPLY_BEAT_MASK);
          expect(status(second) >> REPLY_FAULT_SHIFT, 'no fault').toBe(0);
        } finally {
          await rig.close();
        }
      });

      it('the fault count is the sum of both guards and wraps', async () => {
        const rig = await TailRig.open(on);
        try {
          rig.poke(nw(DVDIAG) + 15, 2);
          rig.poke(nw(FXDIAG) + 1, 3);
          expect(status(await record(rig)) >> REPLY_FAULT_SHIFT).toBe(5);
          // 403 faults: the four bits wrap, so the ColdFire still sees a change
          rig.poke(nw(DVDIAG) + 15, 400);
          expect(status(await record(rig)) >> REPLY_FAULT_SHIFT).toBe(403 % 16);
        } finally {
          await rig.close();
        }
      });

      it('a frame that asks gets the fault table in our bytes, and the block after it is clean again', async () => {
        const rig = await TailRig.open(on);
        try {
          ask(rig, REPLY_ASK);
          const asked = await record(rig);
          expect(stray(asked, REPLY_DIAG + REPLY_DIAG_WORDS)).toEqual([]);
          expect(diagWord(asked, 0), 'the table header').toBe(0x20d1a6);
          expect(diagWord(asked, 29), 'the address of this record').toBe(REC);
          ask(rig, 0);
          expect(stray(await record(rig), 0), 'the request ended').toEqual([]);
        } finally {
          await rig.close();
        }
      });

      it('a transfer is acknowledged in our bytes of the rows, and only while it is active', async () => {
        const rig = await TailRig.open(on);
        try {
          rig.chunk({ win: 3, off: 0, payload: [0, 7, 1000], xid: 5 });
          const after = await record(rig);
          expect(stray(after, REPLY_ACK + REPLY_ACK_WORDS)).toEqual([]);
          expect(replyWord(after, REPLY_ACK), 'the magic and one chunk taken').toBe(u32(0xa5d1 | (1 << 16)));
          expect(replyWord(after, REPLY_ACK + 1) & 0xff, 'the transfer id').toBe(5);
          rig.chunk({ win: 3, off: 0, payload: [], xid: 5, end: true });
          await record(rig);
          expect(stray(await record(rig), 0), 'the transfer ended').toEqual([]);
        } finally {
          await rig.close();
        }
      });

      it('with stats on a page is in our bytes, and no other byte changes', async () => {
        const rig = await started(on);
        try {
          const after = await record(rig);
          expect(stray(after, REPLY_STATS_WORDS)).toEqual([]);
          expect(replyWord(after, REPLY_STATS) & 0xffff).toBe(STATS_MAGIC);
        } finally {
          await rig.close();
        }
      });

      it('the playhead word is stock\'s until a track is selected, ours from that block, and clean in two blocks after', async () => {
        const rig = await TailRig.open(on);
        try {
          const wire = (track: number, gen: number) => u32(track | (gen << 29));
          expect((await record(rig))[PLAY_WORD]).toBe(before[PLAY_WORD]);
          // a voice of the old selection published in the block that takes the new one: its word is not the new track's
          rig.poke(nw(rig.sym('_dk_playhead')), 0x80001234);
          rig.chunk({ win: 3, off: 0, payload: [0, 7, 1000, wire(3, 1)], xid: 1 });
          expect((await record(rig))[PLAY_WORD], 'silent, of the new generation').toBe(wire(0, 1));
          rig.chunk({ win: 3, off: 0, payload: [], xid: 1, end: true });
          rig.poke(nw(rig.sym('_dk_playhead')), 0x80001234);
          expect((await record(rig))[PLAY_WORD]).toBe(0xa0001234);
          rig.chunk({ win: 3, off: 0, payload: [0, 7, 1000, wire(0, 1)], xid: 2 });
          expect((await record(rig))[PLAY_WORD], 'the first ring is cleaned').toBe(0);
          expect((await record(rig))[PLAY_WORD], 'the second ring is cleaned').toBe(0);
          expect((await record(rig))[PLAY_WORD], 'stock\'s again').toBe(before[PLAY_WORD]);
        } finally {
          await rig.close();
        }
      });

      it('the first block zeroes our words, which the boot stream does not load', async () => {
        const rig = await TailRig.open(on);
        try {
          // word 3 of the stats words has no writer
          const word = nw(rig.sym('_dk_reply') + 4 * 3);
          rig.poke(word, 0xdeadbeef);
          await rig.block(0);
          expect(await rig.peek(rig.sym('_dk_reply') + 4 * 3)).toEqual([0]);
        } finally {
          await rig.close();
        }
      });

      it('a service file from before [dsp.reply] gets no record, and a new one the two who bytes', async () => {
        const rig = await TailRig.open(on);
        try {
          const loaded = [await rig.peek(DVREC, 2), await rig.peek(FXREC, 2)];
          await rig.block(0);
          expect([await rig.peek(DVREC, 2), await rig.peek(FXREC, 2)], 'the record pointers stay as loaded').toEqual(loaded);
          const targets = rig.sym('_dk_who_at');
          expect(await rig.peek(rig.sym('_dl_slots') + 4 * REPLY_WHO_SLOT)).toEqual([targets]);
          // the DSP's byte of `who` is the ColdFire's second byte of the status halfword: the DSP address is the halfword's own
          const who = REC + (REPLY_WHO_BYTE ^ 1); // the DSP address of the byte
          expect(await rig.peek(targets, 2)).toEqual([who, who]);
        } finally {
          await rig.close();
        }
      });
    });

    it('window 3 sets the window pointer and the words the services test, clears the window and stops it again', async () => {
      const rig = await TailRig.open(on);
      try {
        const win = rig.sym('_dk_stats');
        rig.chunk({ win: 3, off: 0, payload: [1, 7, 1000], xid: 1 });
        const { words } = await rig.block(0, [
          [nw(win), 104],
          [nw(DVDIAG) + 31, 1],
          [nw(FXDIAG) + 7, 1],
          [nw(rig.sym('_dl_stptr')), 1],
          [nw(rig.sym('_dl_stgen')), 1],
        ]);
        expect(words[0]![0], 'this block is the first one folded').toBe(1);
        expect(words[0]!.slice(1).every((x) => x === 0), 'the poisoned window and its private words are cleared').toBe(true);
        expect([words[1]![0], words[2]![0], words[3]![0]], 'the pointers').toEqual([win, win, win]);
        expect(words[4]![0]).toBe(7);
        rig.chunk({ win: 3, off: 0, payload: [0, 7, 1000], xid: 1, idx: 1 });
        const off = await rig.block(0, [
          [nw(DVDIAG) + 31, 1],
          [nw(FXDIAG) + 7, 1],
          [nw(rig.sym('_dl_stptr')), 1],
        ]);
        expect(off.words.map((w) => w[0]), 'stats off: the pointers are 0').toEqual([0, 0, 0]);
      } finally {
        await rig.close();
      }
    });

    it('a block is folded: blocks, the largest stock delta, overruns and the largest block of each row', async () => {
      const rig = await started(on);
      try {
        const win = rig.sym('_dk_stats');
        // the services' rows as spans leave them in a block: row 3 (calls 2, cycles 500, largest call 300, largest block so far 200, block sum 500)
        const r3 = win + 4 * (HEAD + ROW * 3);
        [2, 500, 0, 300, 200, 500].forEach((v, k) => rig.poke(nw(r3) + k, v));
        const a = await rig.block(1200, [[nw(win), 104]]);
        const w1 = a.words[0]!.map((x) => x ?? 0);
        expect(w1.slice(0, 3), 'blocks, largest stock delta, overruns (1200 >= period 1000)').toEqual([1, 1200, 1]);
        expect(row(w1, 3), 'the largest block takes the sum, the sum restarts').toEqual([2, 500, 0, 300, 500, 0]);
        const b = await rig.block(900, [[nw(win), 104]]);
        expect(b.words[0]!.slice(0, 3), 'a block under the period').toEqual([2, 1200, 1]);
      } finally {
        await rig.close();
      }
    });

    it('a period of 0 counts no overrun', async () => {
      const rig = await started(on, { period: 0 });
      try {
        const a = await rig.block(5000, [[nw(rig.sym('_dk_stats')), 4]]);
        expect(a.words[0]!.slice(0, 3)).toEqual([1, 5000, 0]);
      } finally {
        await rig.close();
      }
    });

    it('one page of the window goes into our bytes per block, pages 0 to 49 in turn, with the generation', async () => {
      const rig = await started(on);
      try {
        const win = rig.sym('_dk_stats');
        for (let r = 0; r < 16; r++) rig.poke(nw(win) + HEAD + ROW * r + 3, 0x2000 + r); // the largest call of each row
                for (let p = 0; p < 52; p++) {
          const { words } = await rig.block(0, [[nw(win), WINDOW_WORDS], [nw(REC), REC_WORDS]]);
          const [w, page] = [words[0]!.map((x) => x ?? 0), [0, 1, 2].map((k) => replyWord(words[1]!, k))];
          const q = p % 50;
          expect(page[0], `page ${p}: tag`).toBe(u32(STATS_MAGIC | (q << 16) | (7 << 24)));
          expect([page[1], page[2]], `page ${p}: the window words after the fold`).toEqual([w[2 * q], w[2 * q + 1]]);
        }
      } finally {
        await rig.close();
      }
    });

    it('a block that acknowledges a transfer has no page, the page counter moves on', async () => {
      const rig = await started(on);
      try {
        rig.chunk({ win: 3, off: 0, payload: [1, 7, 1000], xid: 2 });
        const a = await rig.block(0, [[nw(REC), REC_WORDS]]);
        expect(replyWord(a.words[0]!, REPLY_ACK) & 0xffff, 'the acknowledgement').toBe(0xa5d1);
        expect(replyWord(a.words[0]!, REPLY_STATS), 'no page').toBe(0);
      } finally {
        await rig.close();
      }
    });

    it('a new clear generation zeroes the window and restarts the pages', async () => {
      const rig = await started(on);
      try {
        const win = rig.sym('_dk_stats');
        await rig.block(1500);
        await rig.block(1500);
        rig.chunk({ win: 3, off: 0, payload: [1, 8, 1000], xid: 3 });
        const { words } = await rig.block(0, [[nw(win), 104]]);
        expect(words[0]!.slice(0, 3), 'the clear zeroes the window, this block is the first one folded').toEqual([1, 0, 0]);
        rig.chunk({ win: 3, off: 0, payload: [], xid: 3, end: true });
        const next = await rig.block(0, [[nw(win), 4], [nw(REC), REC_WORDS]]);
        expect(next.words[0]!.slice(0, 3), 'counts again from 1, not on from the old counts').toEqual([2, 0, 0]);
        expect(replyWord(next.words[1]!, 0), 'page 1 of generation 8 (page 0 was the block of the clear, which acknowledges its transfer)').toBe(
          u32(STATS_MAGIC | (1 << 16) | (8 << 24)),
        );
      } finally {
        await rig.close();
      }
    });

    it('stats off: the tail pays 3 instructions per block and writes neither the window nor the slot', async () => {
      const rig = await started(on, { on: 0 });
      const ref = await started(base, { on: 0 });
      try {
        const a = await rig.block(1200, [[nw(rig.sym('_dk_stats')), 4], [nw(REC), REC_WORDS]]);
        const b = await ref.block(1200);
        expect(a.res.instructions - b.res.instructions).toBe(3);
        expect([0, 1, 2].map((k) => replyWord(a.words[1]!, k)), 'no page').toEqual([0, 0, 0]);
      } finally {
        await rig.close();
        await ref.close();
      }
    });

    it('stats on: what the fold and the page add to a block of the tail', async () => {
      const rig = await started(on);
      const off = await started(on, { on: 0 });
      try {
        const a = await rig.block(1200);
        const b = await off.block(1200);
        const added = a.res.instructions - b.res.instructions;
        console.log(`${device}: stats on adds ${added} instructions per block to the tail`);
        expect(added).toBeLessThan(250);
      } finally {
        await rig.close();
        await off.close();
      }
    });
  });
}
