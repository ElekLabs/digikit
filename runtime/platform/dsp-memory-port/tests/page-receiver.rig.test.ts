/**
 * core/dsp-memory-port on the SHARC-only rig: the assembled page receiver (the samples service's, with the flashed boot window) against
 * stand-ins of the stock LP0 driver.
 *
 * The stand-ins (tests/fixtures/dsp-memory-port/driver.s) only record what we pass to the driver; they assert nothing about the driver
 * itself. What is tested is our code: the set-up order and refusals, the page rules of wire.rs, where a page lands in the range that the flashed port block gives, the rearm after every callback, and the acknowledgement words, which are decoded as the
 * ColdFire decodes them. The real driver, the DMA, the cache and the timing are for the emulator test.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { RawRig, REPLY_MEMORY_ACK, REPLY_MEMORY_ACK_WORDS, REPLY_ROW_BYTES, REPLY_ROWS, REPLY_HEADER_BYTES, replyWord, strayBytes } from '@digi/sharc-rig-kit';

const REPO = path.resolve(import.meta.dirname, '../../../..');
const MOD = path.join(REPO, 'runtime/platform/dsp-memory-port');
const FIX = path.join(REPO, 'tests/fixtures/dsp-memory-port');
const BACK = 0xbb0000;
const PORT = 0x20070000;
const STACK = 0x20078000;
const GEN = readFileSync(path.join(MOD, 'build/gen/dsp-memory-dsp-dn2.inc'), 'utf8');
const DDR_BASE_NW32 = Number(/#define DSP_MEMORY_BASE_NW32 (\d+)/.exec(GEN)![1]);
const DDR_PAGES = Number(/#define DSP_MEMORY_PAGES (\d+)/.exec(GEN)![1]);
const CONSTS = { M5: 0, M6: 1, M7: 0xffffffff, M13: 0, M14: 1, M15: 0xffffffff };
const REGS: Record<string, number> = { ...CONSTS, I6: STACK, I7: STACK, MODE1: 0x10000, IMASKP: 0 };
const REPLY = 0x20050000;
// The slot block of core/dsp-link, and in it the words of the slots `block_tail` and `memory_page` (dk_image_slots.inc).
const SLOTS = 0x20040000;
const TAIL_SLOT = (SLOTS + 16) / 4;
const RX_SLOT = (SLOTS + 20) / 4;
const REPLY_WORDS = (REPLY_HEADER_BYTES + REPLY_ROWS * REPLY_ROW_BYTES) / 4;
const STOCK = 0xcafe1234;
const u32 = (n: number): number => n >>> 0;

const BOOT_DRIVER = `
.SECTION/PM seg_pmco;
.GLOBAL _memory_cache_range;
_memory_cache_range:
    DK_ENTER(1); DK_SAVE(2, R3);
    DM(_test_cache_start) = R4; DM(_test_cache_end) = R8;
    DM(_test_cache_selector) = R12;
    R0 = DM(1, I6); DM(_test_cache_mode) = R0;
    R0 = DM(_test_cache_calls); R0 = R0 + 1; DM(_test_cache_calls) = R0;
    DM(0x3e018) = R4; R8 = R8 + 1; DM(0x3e019) = R8;
    R0 = 0x300; DM(0x3e002) = R0;
    R0 = DM(_test_cache_result);
    DK_RETADDR; NOP; NOP; NOP; DK_LEAVE(R3, 2);
.SECTION/DM seg_dmda;
.VAR _test_cache_start = 0; .VAR _test_cache_end = 0;
.VAR _test_cache_selector = 0; .VAR _test_cache_mode = 0;
.VAR _test_cache_calls = 0; .VAR _test_cache_result = 0;
`;

// The flashed boot window and port block, and the receiver that the samples service loads from the card.
const SOURCES = ['src/dsp/boot-window.s', '../../../services/samples/dks/dsp/page-receiver-dn2.s', null];
const INCLUDES = [path.join(REPO, 'sdk/dsp/contract'), path.join(REPO, 'sdk'), path.join(MOD, 'build/gen')];

/** A fresh core with the three objects placed (the receiver, its boot window and the driver stand-ins), data at 0x20080000. */
class Port {
  readonly rig: RawRig;
  private constructor(rig: RawRig) {
    this.rig = rig;
  }

  static async fresh(): Promise<Port> {
    const bases = [0xb90000, 0xba0000, 0xbc0000];
    const rig = await RawRig.open({
      objects: SOURCES.map((s, i) => ({
        text: s === null ? readFileSync(path.join(FIX, 'driver.s'), 'utf8') + BOOT_DRIVER : readFileSync(path.join(MOD, s), 'utf8'),
        includes: INCLUDES,
        base: bases[i]!,
      })),
      externs: { _memory_boot_back: BACK, _dl_chain_ret: BACK, _test_return: BACK, _lp0_record: PORT, _dl_slots: SLOTS },
      returnSw: BACK,
      dataBase: 0x20080000,
    });
    rig.poke(0x3e000, 0x414141);
    rig.poke((PORT + 20) / 4, 0);
    for (const address of [0x30ffe000, 0x30fff008]) rig.poke(address, 0);
    const pool = new Port(rig);
    pool.fill();
    rig.poke(TAIL_SLOT, rig.symbols._page_receiver_block!);
    return pool;
  }

  /** The two things core/dsp-link does with the service's slot `memory_page`: fill it once the code is there, zero it before the code goes. */
  fill(): void {
    this.rig.poke(RX_SLOT, this.rig.symbols._page_receiver_page!);
  }

  release(): void {
    this.rig.poke(RX_SLOT, 0);
  }

  /** One of core/dsp-link's writes: slot `memory_page` or `block_tail`, filled or zeroed. */
  write(slot: 'page' | 'tail', filled: boolean): void {
    const [word, symbol] = slot === 'page' ? [RX_SLOT, '_page_receiver_page'] : [TAIL_SLOT, '_page_receiver_block'];
    this.rig.poke(word, filled ? this.rig.symbols[symbol]! : 0);
  }

  /** A block of the DSP: the tail runs the receiver only while its slot is filled. */
  async block(): Promise<void> {
    if ((await this.rig.peek(TAIL_SLOT, 1))[0] !== 0) await this.tail({ I4: REPLY });
  }

  /** The sender's request, which can complete only while a receive is submitted: the port block says the same as the driver. */
  async askIfArmed(): Promise<void> {
    const v = await this.vals('_memory_armed', '_test_pending');
    expect(v._memory_armed).toBe(v._test_pending);
    if (v._test_pending === 1) await this.ask();
  }

  /** A DSP that has just booted with nothing of the card: the port closed, the receiver's words as the file has them. */
  powerOn(): void {
    for (const name of ['_memory_status', '_memory_armed', '_memory_opened', '_memory_error', '_pr_started', '_test_pending'])
      this.rig.poke(this.rig.data[name]! / 4, 0);
    this.rig.poke((PORT + 20) / 4, 0);
    this.write('page', false);
    this.write('tail', false);
  }

  /** A receiver loaded again: its own words are as the file has them; the port block stays. */
  async reload(): Promise<void> {
    this.rig.poke(this.rig.data._pr_started! / 4, 0);
    this.fill();
    await this.tail({ I4: REPLY });
  }

  /** The words of data symbols, in one round trip. */
  async vals<K extends string>(...names: K[]): Promise<Record<K, number>> {
    const rows = await this.rig.peekMany(names.map((n) => [this.rig.data[n]! / 4, 1]));
    return Object.fromEntries(names.map((n, i) => [n, rows[i]![0]!])) as Record<K, number>;
  }

  async val(name: string): Promise<number> {
    return (await this.vals(name))[name]!;
  }

  async boot(): Promise<void> {
    const r = await this.rig.call('_memory_boot_hook', { ...REGS }, { maxSteps: 30000, readRegs: Object.keys(REGS) });
    expect(r.halt).toBe('breakpoint');
    expect(await this.val('_memory_boot_status')).toBe(1);
  }

  /** One block tail (the first one sets up the port). */
  async tail(extra: Record<string, number> = {}, bootFirst = true): Promise<void> {
    if (bootFirst && (await this.val('_memory_boot_status')) === 0) await this.boot();
    const regs = { ...REGS, ...extra };
    const r = await this.rig.call('_page_receiver_block', regs, { maxSteps: 30000, readRegs: Object.keys(regs) });
    expect(r.halt).toBe('breakpoint');
    // every register comes back as it went in
    const changed = Object.entries(regs).filter(([k, v]) => r.regs[k] == null || u32(r.regs[k]) !== u32(v));
    expect(changed).toEqual([]);
    expect(await this.val('_test_doubles'), 'one receive is pending at most').toBe(0);
  }

  async init(): Promise<void> {
    await this.tail({ I4: REPLY });
  }

  /** The record as it was filled, and as it is now. */
  fillReply(): void {
    for (let i = 0; i < REPLY_WORDS; i++) this.rig.poke(REPLY / 4 + i, STOCK);
  }

  async reply(): Promise<(number | null)[]> {
    return this.rig.peek(REPLY / 4, REPLY_WORDS);
  }

  /** The four words of the acknowledgement, as the ColdFire reads them from its copy. */
  async replyWords(): Promise<number[]> {
    const record = await this.reply();
    return Array.from({ length: REPLY_MEMORY_ACK_WORDS }, (_, j) => replyWord(record, REPLY_MEMORY_ACK + j));
  }

  /** The sender's request for the acknowledgement. */
  async ask(): Promise<void> {
    await this.sendPage(0xc0000000);
  }

  async decodedStatus(): Promise<number> {
    return (await this.replyWords())[1]! & 0xffff;
  }

  /**
   * Hand the callback one received frame: the tag, then 1,024 payload words. It completes the receive that the driver holds;
   * `spurious` is a callback that the driver would not make, with none pending.
   */
  async sendPage(
    tagWord: number,
    o: { fill?: number[]; event?: number; address?: number; context?: number; spurious?: boolean } = {},
  ): Promise<number[]> {
    const before = await this.val('_test_unpended');
    const rx = await this.val('_memory_buffer');
    const payload =
      o.fill ?? Array.from({ length: 1024 }, (_, i) => u32(0x12340000 + i * 3 + (tagWord & 0xffff)));
    this.rig.poke(rx / 4, tagWord);
    payload.forEach((w, i) => this.rig.poke(rx / 4 + 1 + i, w));
    const regs = {
      ...REGS,
      R4: o.context ?? this.rig.data._memory_status!,
      R8: o.event ?? 4,
      R12: o.address ?? rx,
    };
    const r = await this.rig.call('_test_callback', regs, { maxSteps: 30000, readRegs: ['I6', 'I7', 'M13', 'MODE1'] });
    expect(r.halt).toBe('breakpoint');
    expect([r.regs.I6, r.regs.I7, r.regs.M13, r.regs.MODE1]).toEqual([STACK, STACK, REGS.M13, REGS.MODE1]);
    const v = await this.vals('_test_unpended', '_test_doubles');
    expect(v._test_unpended - before, 'the frame had a pending receive').toBe(o.spurious ? 1 : 0);
    expect(v._test_doubles, 'one receive is pending at most').toBe(0);
    return payload;
  }

  async dest(page: number): Promise<(number | null)[]> {
    return this.rig.peek(DDR_BASE_NW32 + page * 1024, 1024);
  }
}

const tag = (seq: number, page: number): number => u32(0xd0000000 | (seq << 20) | page);

// ---- the protocol as the sender has it (services/sound-memory/src/link/wire.rs) ----

/** The receiver's decision on a page tag: 0 accept, 1 repeat of the last one, 4 bad tag, 5 bad sequence number. */
function rule(last: number, t: number): number {
  if (t >>> 28 !== 0xd || (t & 0xfffff) >= DDR_PAGES) return 4;
  if (t === last) return 1;
  return ((t >>> 20) & 0xff) === ((((last >>> 20) & 0xff) + 1) & 0xff) ? 0 : 5;
}

/** Status, error, error count, page count and last tag of the four words; `invalid` for a wrong magic, version or checksum. */
function decoded(words: number[]): 'invalid' | number[] {
  const h = words.flatMap((w) => [w & 0xffff, w >>> 16]);
  const sum = h.slice(0, 7).reduce((a, x) => (a + x) & 0xffff, 0);
  if (h[0] !== 0x5350 || h[1] !== 3 || h[7] !== (sum ^ 0x5a5a)) return 'invalid';
  return [h[2]!, h[3]! & 0xff, h[3]! >> 8, u32(h[4]! + h[5]! * 0x10000), h[6]!];
}

const withPool = (fn: (p: Port) => Promise<void>) => async () => {
  const p = await Port.fresh();
  try {
    await fn(p);
  } finally {
    await p.rig.close();
  }
};

describe('the DN2 page receiver on the rig', () => {
  it(
    'setup once in the stock order and every register returns',
    withPool(async (p) => {
      expect(DDR_BASE_NW32).toBe(0x1014c400); // DDR 0x80531000, the start of the range
      expect(await p.val('_memory_status')).toBe(0);
      // the boot stream will not fill the buffers: the driver state holds anything until the receiver zeroes it
      await p.boot();
      const state = (await p.val('_memory_link_state')) / 4;
      for (let i = 0; i < 32; i++) p.rig.poke(state + i, 0xdeadbeef);
      await p.init();
      expect(await p.rig.peek(state, 32)).toEqual(Array.from({ length: 32 }, () => 0));
      expect(await p.val('_memory_status')).toBe(1);
      expect(await p.val('_pr_started')).toBe(1);
      const v = await p.vals('_test_open_arg0', '_test_open_arg1', '_test_open_size', '_test_setcb_fn', '_test_setcb_context');
      expect([v._test_open_arg0, v._test_open_arg1]).toEqual([0, 1]);
      expect(v._test_open_size).toBe(128);
      expect(v._test_setcb_fn, 'the driver holds the flashed entry').toBe(p.rig.symbols._memory_page_entry);
      expect(v._test_setcb_context).toBe(p.rig.data._memory_status);
      const s = await p.vals('_test_submit_config', '_test_submit_arg2');
      expect([s._test_submit_config, s._test_submit_arg2]).toEqual([0, 1]);
      const rx = await p.val('_memory_buffer');
      expect(rx % 64).toBe(0);
      // descriptor: 4,100 bytes (0x401 words of 4) into the receive buffer, rebuilt for every submit
      const names = Array.from({ length: 7 }, (_, i) => `_test_desc${i}`);
      const d = await p.vals(...names);
      expect(names.map((n) => d[n])).toEqual([0, rx, 0x100000, 0x401, 4, 0, 0]);
      await p.init(); // later blocks only report
      const c = await p.vals('_test_open_calls', '_test_submit_calls');
      expect([c._test_open_calls, c._test_submit_calls]).toEqual([1, 1]);
    }),
  );

  it(
    'the head of the port block states the block and the buffer that are there',
    withPool(async (p) => {
      await p.boot();
      const block = p.rig.data._memory_port_block!;
      const [bytes, , room, buffers] = await p.rig.peek(block / 4, 4);
      // the block ends after its last word, the count of dropped frames (after the four spare words)
      expect(bytes).toBe(p.rig.data._memory_dropped! + 4 - block);
      expect(p.rig.data._memory_dropped! - p.rig.data._memory_spare!).toBe(16);
      expect(room).toBe((await p.val('_memory_dma_limit')) - (await p.val('_memory_buffer')));
      expect(buffers).toBe(1);
    }),
  );

  it('a hostile register file is saved and restored', async () => {
    // tail() checks every register
    const hostile: Record<string, number> = {};
    for (let i = 0; i < 16; i++) hostile[`R${i}`] = 0x7100 + i;
    for (let i = 0; i < 16; i++) if (![4, 6, 7].includes(i)) hostile[`I${i}`] = 0x20060000 + 16 * i;
    for (let i = 0; i < 16; i++) hostile[`M${i}`] = 9 + i;
    for (let i = 0; i < 8; i++) hostile[`L${i}`] = 17 + i;
    for (let i = 0; i < 8; i++) hostile[`B${i}`] = 0x20050000 + 16 * i;
    await withPool(async (p) => {
      await p.boot();
      await p.tail({ ...hostile, I4: REPLY });
      expect(await p.val('_memory_status')).toBe(1);
    })();
  });

  for (const bad of ['context', 'owner', 'lpctl', 'dmacfg', 'boot'] as const)
    it(
      `setup refusal makes the link dead before any driver call: ${bad}`,
      withPool(async (p) => {
        const regs: Record<string, number> = { I4: REPLY };
        if (bad !== 'boot') await p.boot(); // 'boot': no boot hook ran, the window is not there
        if (bad === 'context') regs.IMASKP = 1;
        else if (bad !== 'boot') {
          const addr = { owner: PORT + 20, lpctl: 0x30ffe000, dmacfg: 0x30fff008 }[bad];
          p.rig.poke(bad === 'owner' ? addr / 4 : addr, 1);
        }
        await p.tail(regs, false);
        expect(await p.val('_memory_status')).toBe(3);
        expect(await p.val('_memory_error')).toBe({ context: 1, owner: 2, lpctl: 2, dmacfg: 2, boot: 8 }[bad]);
        let c = await p.vals('_test_open_calls', '_test_submit_calls');
        expect([c._test_open_calls, c._test_submit_calls]).toEqual([0, 0]);
        await p.tail(regs, false); // it stays dead and tries nothing
        c = await p.vals('_test_open_calls', '_test_submit_calls');
        expect(c._test_open_calls).toBe(0);
      }),
    );

  it(
    'page rules match the C reference and pages land where the tag says',
    withPool(async (p) => {
      await p.init();
      let last = tag(0, 0);
      let accepted = 0;
      let errors = 0;
      let submits = 1;
      // new pages (any order), a gap, a repeat, bad index, bad prefix, a stale sequence number, and 270 more pages: the sequence wraps
      const plan = [
        tag(1, 0), tag(2, 5), tag(3, 5), tag(3, 5), tag(5, 1), tag(4, DDR_PAGES), tag(4, DDR_PAGES - 1), 0xe0500001,
        tag(5, 0xfffff), tag(5, 9), tag(5, 9), tag(4, 9), tag(6, 7),
      ]; // prettier-ignore
      let seq = 6;
      for (let i = 0; i < 270; i++) {
        seq = (seq + 1) & 0xff;
        plan.push(tag(seq, (i * 977) % DDR_PAGES));
      }
      for (const t of plan) {
        const page = t & 0xfffff;
        const before = t >>> 28 === 0xd && page < DDR_PAGES ? await p.dest(page) : null;
        const verdict = rule(last, t);
        const payload = await p.sendPage(t);
        submits += 1; // every callback arms again
        // an accepted page holds the payload, a rejected one is as it was; a page outside the memory has nothing to read
        const want = verdict <= 1 ? payload : before;
        expect(want === null ? null : await p.dest(page), `0x${t.toString(16)}`).toEqual(want);
        if (verdict === 0) {
          accepted += 1;
          last = t;
        } else if (verdict >= 4) errors += 1;
        const v = await p.vals('_memory_received', '_memory_last_tag', '_memory_error_count', '_memory_error', '_memory_status', '_test_submit_calls');
        const at = `0x${t.toString(16)}`;
        expect(v._memory_received, at).toBe(accepted);
        expect(v._memory_last_tag, at).toBe(last);
        expect(v._memory_error_count, at).toBe(errors);
        expect(v._memory_error, at).toBe(verdict >= 4 ? verdict : 0);
        expect(v._memory_status, at).toBe(verdict >= 4 ? 2 : 1);
        expect(v._test_submit_calls).toBe(submits);
      }
      // 6 + 270 new pages (the sequence number wraps past 255); the gap, the stale number, two bad indexes and the bad prefix are the 5 errors
      expect([accepted, errors]).toEqual([276, 5]);
    }),
  );

  it(
    'the range is the one of the flashed port block, not of the receiver on the card',
    withPool(async (p) => {
      await p.init();
      // a core built with another range, under the same receiver
      p.rig.poke(p.rig.data._memory_base! / 4, DDR_BASE_NW32 + 2048);
      p.rig.poke(p.rig.data._memory_page_count! / 4, 4);
      const payload = await p.sendPage(tag(1, 3));
      expect(await p.rig.peek(DDR_BASE_NW32 + 2048 + 3 * 1024, 1024)).toEqual(payload);
      await p.sendPage(tag(2, 4)); // past the end of that range
      const v = await p.vals('_memory_received', '_memory_error');
      expect([v._memory_received, v._memory_error]).toEqual([1, 4]);
    }),
  );

  it(
    'with no request the record is left as it was',
    withPool(async (p) => {
      p.fillReply();
      await p.init();
      await p.tail({ I4: REPLY });
      expect((await p.reply()).every((w) => w === STOCK)).toBe(true);
    }),
  );

  it(
    'the acknowledgement stays up for 750 blocks (0.5 s) after the last frame, and not one more',
    withPool(async (p) => {
      const record = Array.from({ length: REPLY_WORDS }, () => STOCK);
      await p.init();
      await p.ask();
      for (let block = 1; block < 100; block++) await p.tail({ I4: REPLY });
      await p.sendPage(tag(1, 0)); // a page counts as a frame of the sender: the blocks count from it
      for (let block = 1; block < 750; block++) await p.tail({ I4: REPLY });
      p.fillReply();
      await p.tail({ I4: REPLY }); // block 750
      expect(strayBytes(record, await p.reply(), REPLY_MEMORY_ACK + REPLY_MEMORY_ACK_WORDS), 'only our bytes of the rows').toEqual([]);
      expect(decoded(await p.replyWords())).toEqual([1, 0, 0, 1, 1 << 8]);
      p.fillReply();
      await p.tail({ I4: REPLY }); // block 751
      expect((await p.reply()).every((w) => w === STOCK), 'the request ran out').toBe(true);
    }),
    60_000,
  );

  it(
    'acknowledgement words decode in the CF decoder',
    withPool(async (p) => {
      p.fillReply();
      await p.init();
      await p.ask();
      await p.sendPage(tag(1, 70000 % DDR_PAGES));
      await p.sendPage(tag(2, 3));
      // the tail runs with other DAG state: the reply still lands, and only after the callback finished
      await p.tail({ I4: REPLY, M6: 9, L4: 17, L0: 17, MODE1: 0x219000 });
      expect(decoded(await p.replyWords())).toEqual([1, 0, 0, 2, (2 << 8) | 3]);
      await p.sendPage(tag(7, 1)); // a gap
      await p.tail({ I4: REPLY });
      expect(decoded(await p.replyWords())).toEqual([2, 5, 1, 2, (2 << 8) | 3]);
      await p.sendPage(tag(3, 0x1ff));
      await p.tail({ I4: REPLY });
      // the error is gone, its count stays; the page index shows its low byte only
      expect(decoded(await p.replyWords())).toEqual([1, 0, 1, 3, (3 << 8) | 0xff]);
      // count above 16 bits and a high error count
      p.rig.poke(p.rig.data._memory_received! / 4, 0x12345);
      p.rig.poke(p.rig.data._memory_error_count! / 4, 0x1ff);
      await p.tail({ I4: REPLY });
      expect(decoded(await p.replyWords())).toEqual([1, 0, 0xff, 0x12345, (3 << 8) | 0xff]);
      // a dead link shows status 3 and its error code
      p.rig.poke(p.rig.data._memory_status! / 4, 3);
      p.rig.poke(p.rig.data._memory_error! / 4, 9);
      await p.tail({ I4: REPLY });
      expect((decoded(await p.replyWords()) as number[]).slice(0, 2)).toEqual([3, 9]);
    }),
  );

  for (const bad of ['event', 'address', 'context'] as const)
    it(
      `a callback with wrong arguments kills the link without copy or rearm: ${bad}`,
      withPool(async (p) => {
        await p.init();
        const o: { event?: number; address?: number; context?: number } = {};
        if (bad === 'event') o.event = 3;
        else if (bad === 'address') o.address = (await p.val('_memory_buffer')) + 4;
        else o.context = 0;
        const before = await p.dest(0);
        await p.sendPage(tag(1, 0), o);
        expect(await p.dest(0)).toEqual(before);
        let v = await p.vals('_memory_status', '_memory_error', '_test_submit_calls');
        expect([v._memory_status, v._memory_error]).toEqual([3, 4]);
        expect(v._test_submit_calls).toBe(1);
        await p.sendPage(tag(1, 0), { spurious: true }); // dead: further callbacks do nothing
        v = await p.vals('_memory_status', '_memory_error', '_test_submit_calls');
        expect(await p.dest(0)).toEqual(before);
        expect(v._test_submit_calls).toBe(1);
      }),
    );

  it(
    'a callback before the link is armed is refused',
    withPool(async (p) => {
      await p.boot();
      // status 0: the port was not set up (a callback should not exist yet)
      const rx = await p.val('_memory_buffer');
      const regs = { ...REGS, R4: p.rig.data._memory_status!, R8: 4, R12: rx };
      p.rig.poke(rx / 4, tag(1, 0));
      const r = await p.rig.call('_test_callback', regs, { maxSteps: 30000, readRegs: ['I6'] });
      expect(r.halt).toBe('breakpoint');
      const v = await p.vals('_memory_status', '_memory_error');
      expect([v._memory_status, v._memory_error]).toEqual([3, 4]);
    }),
  );

  // The orders in which the card's code can reach the port. A receiver is two slot writes of core/dsp-link, in either order, with blocks
  // and completed requests before, between and after them; it leaves the same way.
  const WRITES = [
    ['page', 'tail'],
    ['tail', 'page'],
  ] as const;
  const GAPS = ['', 'B', 'BA'] as const;

  async function between(p: Port, gap: string): Promise<void> {
    for (const step of gap) await (step === 'B' ? p.block() : p.askIfArmed());
  }

  /** The two writes of `order`, filling or zeroing, with `gaps` around them. */
  async function writes(p: Port, order: (typeof WRITES)[number], filled: boolean, gaps: readonly string[]): Promise<void> {
    await between(p, gaps[0]!);
    for (const [i, slot] of order.entries()) {
      p.write(slot, filled);
      await between(p, gaps[i + 1]!);
    }
  }

  /** The road is alive: one block after the receiver is there, a receive is submitted and the next page is taken. */
  async function alive(p: Port, what: string): Promise<void> {
    await p.block();
    const v = await p.vals('_memory_armed', '_memory_status', '_memory_received', '_memory_last_tag', '_test_pending');
    expect([v._memory_armed, v._test_pending, v._memory_status], what).toEqual([1, 1, 1]);
    const seq = ((v._memory_last_tag >>> 20) + 1) & 0xff;
    await p.sendPage(tag(seq, 3));
    expect(await p.val('_memory_received'), what).toBe(v._memory_received + 1);
  }

  const threeGaps = GAPS.flatMap((a) => GAPS.flatMap((b) => GAPS.map((c) => [a, b, c] as const)));

  it(
    'in every order of the two writes the road is alive once both stand',
    withPool(async (p) => {
      await p.boot();
      for (const order of WRITES)
        for (const gaps of threeGaps) {
          p.powerOn();
          await writes(p, order, true, gaps);
          await alive(p, `${order.join(' then ')}, [${gaps.join('][')}]`);
        }
    }),
    120_000,
  );

  it(
    'in every order of unload and load again the road stays alive',
    withPool(async (p) => {
      await p.boot();
      p.powerOn();
      await writes(p, WRITES[0], true, ['', '', '']);
      await alive(p, 'the first load');
      for (const out of WRITES)
        for (const back of WRITES)
          for (const gaps of threeGaps) {
            const what = `zero ${out.join(' then ')}, fill ${back.join(' then ')}, [${gaps.join('][')}]`;
            await writes(p, out, false, gaps);
            p.rig.poke(p.rig.data._pr_started! / 4, 0); // the new file's own words
            await writes(p, back, true, gaps);
            await alive(p, what);
          }
    }),
    120_000,
  );

  it(
    'with no receiver a frame is counted and the receive submitted again, only for a complete receive on a port that lives',
    withPool(async (p) => {
      await p.init();
      p.release();
      const state = () => p.vals('_memory_dropped', '_memory_armed', '_test_submit_calls', '_memory_status');
      const seen = async () => Object.values(await state());
      await p.ask();
      expect(await seen()).toEqual([1, 1, 2, 1]);
      await p.sendPage(tag(1, 0), { event: 8 }); // the driver's error event: a submit could answer with the same again, for ever
      expect(await seen()).toEqual([2, 0, 2, 1]);
      await p.reload(); // the next receiver finds none pending and submits
      expect(await seen()).toEqual([2, 1, 3, 1]);
      p.release();
      p.rig.poke(p.rig.data._memory_status! / 4, 3);
      await p.ask(); // a dead port stays dead
      expect(await seen()).toEqual([3, 0, 3, 3]);
      p.rig.poke(p.rig.data._memory_status! / 4, 1);
      p.rig.poke(p.rig.data._test_submit_result! / 4, 5); // the driver refuses
      await p.sendPage(0xc0000000, { spurious: true });
      expect(await seen()).toEqual([4, 0, 4, 3]);
      expect(await p.val('_memory_error')).toBe(9);
    }),
  );

  it(
    'a frame that completes after the release enters no code of the receiver',
    withPool(async (p) => {
      await p.init();
      await p.sendPage(tag(1, 0));
      const before = await p.dest(5);
      p.release(); // the interrupt for the armed receive is still to come
      await p.sendPage(tag(2, 5));
      expect(await p.dest(5), 'nothing copied').toEqual(before);
      const v = await p.vals('_memory_received', '_memory_status', '_memory_armed', '_test_submit_calls', '_memory_dropped');
      expect([v._memory_received, v._memory_status, v._memory_armed, v._test_submit_calls, v._memory_dropped]).toEqual([1, 1, 1, 3, 1]);
    }),
  );

  it(
    'a receiver loaded later takes the open port over, with one receive pending',
    withPool(async (p) => {
      await p.init();
      await p.sendPage(tag(1, 0));
      // no frame came since the release: the receive of the old one is still pending
      p.release();
      await p.reload();
      let c = await p.vals('_test_open_calls', '_test_setcb_calls', '_test_submit_calls');
      expect([c._test_open_calls, c._test_setcb_calls, c._test_submit_calls]).toEqual([1, 1, 2]);
      // a frame was dropped meanwhile: the flashed entry has submitted again, and the new one goes on from the counters
      p.release();
      await p.sendPage(tag(2, 1));
      await p.reload();
      c = await p.vals('_test_open_calls', '_test_setcb_calls', '_test_submit_calls');
      expect([c._test_open_calls, c._test_setcb_calls, c._test_submit_calls]).toEqual([1, 1, 3]);
      const payload = await p.sendPage(tag(2, 7));
      expect(await p.dest(7)).toEqual(payload);
      expect(await p.val('_memory_received')).toBe(2);
    }),
  );

  it(
    'a rearm failure is dead with error 9',
    withPool(async (p) => {
      p.fillReply();
      await p.init();
      p.rig.poke(p.rig.data._test_submit_result! / 4, 5); // the driver refuses the next submit
      await p.sendPage(tag(1, 2));
      expect(await p.val('_memory_received')).toBe(1); // the page itself was taken
      const v = await p.vals('_memory_status', '_memory_error');
      expect([v._memory_status, v._memory_error]).toEqual([3, 9]);
      await p.tail({ I4: REPLY });
      expect(await p.decodedStatus()).toBe(3);
    }),
  );
});
