/**
 * A rig for core/dsp-voice: the wrapper and one routine, called the way the engine calls them (port of the `Rig` of
 * tests/support/dsp_voice_rig.py and of the `CrumbRig` of test_dsp_voice.py).
 *
 *     const rig = VoiceRig.sine();            // the wrapper and tests/support/raw_sine.s
 *     rig.setType(0, VOICE_TYPE); rig.setNote(0, 60); rig.recWord(0, 0x1b8, 1);
 *     const out = await rig.call(0);          // out.reads.out: the 32 words of voice 0's block; out.regs, out.in, out.halt
 *
 * Like the Python rig, every call runs on a fresh core: the DM the test built in `dm` (the stand-ins and everything the test wrote) is
 * poked, the call runs, and what the call left comes back in the reads the test asked for. A test that continues a state writes the
 * words it read back into `dm`. (The machine rig, in contrast, keeps one core for all blocks.)
 */
import { REPLY_MARKER_SLOT } from './gen_reply.ts';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import {
  BLOCK_BP,
  BLOCK_REGS,
  blockHookStateFailures,
  CONTEXT_REGS,
  DIAG,
  FRAME,
  FRAME_WORDS,
  FRIENDLY,
  OUT,
  PARAM_REC,
  REC,
  RECORDS,
  RELEASE,
  RETURN_SW,
  SLOTS,
  SLOT_WORDS,
  STACK,
  STOCK_BP,
  TABLE,
  TYPE_CACHE,
  UNPACK_BP,
  drawContext,
  nw,
  type Context,
} from './context.ts';
import { realRig, type RigOpener } from './ops.ts';
import { PyRandom } from './prng.ts';
import { ROOT, type CallResult, type Op } from './rig.ts';
import {
  SW_ALIAS_BASE,
  applyConditionals,
  assemble,
  expandIncludes,
  link,
  sharcIncludeDirs,
  type Linked,
} from './toolchain.ts';

/** the hook stubs, which stay in the image */
export const VOICE_CORE = path.join(ROOT, 'runtime/platform/dsp-voice/src/dsp/dsp-voice.s');
/** the dispatch code behind the stubs, which the machines service carries (R12-8) */
export const VOICE_DISPATCH = path.join(ROOT, 'services/machines/dks/dsp/dispatch-dt2.s');
/** a sine routine of the raw (no contract) form */
export const VOICE_SINE = path.join(ROOT, 'tests/support/raw_sine.s');
export const CORE_BASE = 0xb90000;
export const SINE_BASE = 0xb92000;
export const VOICE_STATE = 0x2009b000;
export const SV_L4 = DIAG + 0x100; // the wrapper's data symbols (the build places them in free L2)
export const SV3 = DIAG + 0x104;
export const SV5 = DIAG + 0x108;
export const BCW = DIAG + 0x10c;
export const REC_PTRS = DIAG + 0x110;
export const SV_M13 = DIAG + 0x130; // the registers the stubs pin (sdk/dsp/contract/dk_stub.inc)
export const SV_M13U = DIAG + 0x134;
export const SV_I12U = DIAG + 0x138;
export const STEP_WORD = DIAG + 0x120; // a stand-in for the module step word `_dk_step`; its address is `_dv_rec[2]`
export const MASK = DIAG + 0x11c; // `_dv_mask`: the registered types, built by the block hook (`_dv_block`) from the table
export const ACTIVE = DIAG + 0x13c; // `_dv_active`: the voices that take the full path, built by the block hook (`_dv_block`) from the mask and the type cache
export const BLOCK_SAVE = DIAG + 0x150; // `_dv_bs`: the block hook's saved I4, L4, R3, R5
export const GUARD = DIAG + 0x200; // the guard's scalars and arrays (_dv_g, 128 bytes)
/** the contract adapter's data: zero, and not used by a row of the old form */
export const ADAPTER: Record<string, number> = {
  _dv_in: DIAG + 0x300,
  _dv_params: DIAG + 0x320,
  _dv_blk: DIAG + 0x360,
  _dv_c: DIAG + 0x3a0,
  _dv_slots: DIAG + 0x3e0,
  _dv_st: DIAG + 0x400, // 16 words: the per-track stereo flag (machine contract 1.2)
  _dv_call_params: DIAG + 0x440, // 8 words: the merged callback words
  _dv_trig_params: DIAG + 0x500, // 128 words: per voice/slot latch snapshots
  _dv_gate: DIAG + 0x700, // 16 words: the per-track gate (machine contract 1.6)
};
export const VOICE_ROW = 24; // words of a registry row
export const RING_A = 0x200a0000; // stand-ins for the two reply records (the breadcrumbs are written into both)
export const RING_B = 0x200a2000;
export const VOICE_TYPE = 8;

export function coreExterns(): Record<string, number> {
  return {
    _fw_type_cache: TYPE_CACHE,
    _fw_render_next: STOCK_BP,
    _fw_frame: FRAME,
    _fw_param_rec: PARAM_REC,
    _fw_release_latch: RELEASE,
    _fw_unpack: UNPACK_BP,
    _dv_blk_back: BLOCK_BP,
    _dv_bs: BLOCK_SAVE,
    _dv_table: TABLE,
    _dv_diag: DIAG,
    _dv_sv_l4: SV_L4,
    _dv_sv3: SV3,
    _dv_sv5: SV5,
    _dv_sv_m13: SV_M13,
    _dv_sv_m13u: SV_M13U,
    _dv_sv_i12u: SV_I12U,
    _dl_slots: SLOTS,
    _dv_bcw: BCW,
    _dv_rec: REC_PTRS,
    _dv_keep: 0x200a4000, // the registers the breadcrumb writer saves
    _dv_mask: MASK,
    _dv_active: ACTIVE,
    _dv_g: GUARD,
    ...ADAPTER,
  };
}

/** The routine the wrapper calls: its assembler text, where it goes, the symbols it needs of the wrapper and its entry. */
export interface VoiceRoutine {
  text: string;
  base: number;
  /** stand-in symbols (the symbols of the wrapper are passed in) */
  externs: (core: Record<string, number>) => Record<string, number>;
  symbol: string;
}

export function sineRoutine(): VoiceRoutine {
  return {
    text: readFileSync(VOICE_SINE, 'utf8'),
    base: SINE_BASE,
    externs: (core) => ({ _dv_exp2: core._dv_exp2!, _dv_frame_hw: core._dv_frame_hw!, _sv_state: VOICE_STATE }),
    symbol: '_sv_render',
  };
}

interface VoiceBuild {
  /** the stub object (`core`, first) and the dispatch object */
  core: Linked;
  dispatch: Linked;
  routine: Linked;
  renderPc: number;
}

const builds = new Map<string, VoiceBuild>();

function build(defines: readonly string[], r: VoiceRoutine): VoiceBuild {
  const key = JSON.stringify([[...defines].toSorted(), r.text, r.base, r.symbol]);
  let b = builds.get(key);
  if (!b) {
    const moddir = path.resolve(path.dirname(VOICE_CORE), '../..');
    const dirs = [...sharcIncludeDirs(moddir), path.dirname(VOICE_CORE)];
    const object = (file: string) =>
      assemble(expandIncludes(applyConditionals(readFileSync(file, 'utf8'), [...defines]), dirs));
    const stubObj = object(VOICE_CORE);
    const dispObj = object(VOICE_DISPATCH);
    // the dispatch object follows the stub, rounded up to 0x100 short words (the placing of place.ts)
    const dispBase = CORE_BASE + ((stubObj.parcels + 0xff) & ~0xff);
    const own: Record<string, number> = {};
    for (const [name, off] of Object.entries(stubObj.symbols)) own[name] = CORE_BASE + off;
    for (const [name, off] of Object.entries(dispObj.symbols)) own[name] = dispBase + off;
    const externs = { ...coreExterns(), ...own };
    const stub = link(stubObj, CORE_BASE, externs);
    const dispatch = link(dispObj, dispBase, externs);
    const core: Linked = { ...stub, symbols: { ...stub.symbols, ...dispatch.symbols } };
    const routine = link(assemble(r.text), r.base, r.externs(core.symbols));
    b = { core, dispatch, routine, renderPc: routine.symbols[r.symbol]! };
    builds.set(key, b);
  }
  return b;
}

export interface VoiceCall {
  halt: string;
  finalPc: number;
  instructions: number;
  /** the registers the call left (a register that is not a constant reads 0) */
  regs: Record<string, number>;
  /** the registers the call was given */
  in: Record<string, number>;
  /** the depths of the PC, loop, status and call stacks before and after the call */
  stacks?: { in: number[]; out: number[] };
  /** the reads, by name (a word that nothing wrote is null); `out` and `table` are always there */
  reads: Record<string, (number | null)[]>;
}

export interface VoiceOptions {
  seed?: number;
  defines?: readonly string[];
  routine?: VoiceRoutine;
  open?: RigOpener;
}

const READ_REGS = [
  'R4',
  'R8',
  'I6',
  'I7',
  'I4',
  ...CONTEXT_REGS,
  'I8',
  'I9',
  'M8',
  'R3',
  'R5',
  'R15',
  'I0',
  'I5',
  'M1',
  'M3',
];

export interface CallOptions {
  regs?: Record<string, number>;
  /** name -> [normal-word address, count] */
  reads?: Record<string, [number, number]>;
  maxSteps?: number;
  ctx?: Context | 'friendly';
  breaks?: number[];
  /** `_dv_mask` as written over what the block hook built (default: the block hook's own) */
  mask?: number;
  /** `_dv_active` as written over what the block hook built (default: the block hook's own) */
  active?: number;
}

const u32 = (n: number): number => n >>> 0;

export class VoiceRig {
  readonly coreSymbols: Record<string, number>;
  readonly coreChecked: number;
  readonly routineChecked: number;
  /** the DM the next call starts from: normal-word address -> word */
  dm = new Map<number, number>();
  lastCtx: Context = {};
  private readonly ctxRng: PyRandom;
  private readonly b: VoiceBuild;
  private readonly open: RigOpener;

  constructor(o: VoiceOptions = {}) {
    this.ctxRng = new PyRandom(o.seed ?? 0xd1617);
    this.b = build(o.defines ?? [], o.routine ?? sineRoutine());
    this.coreSymbols = this.b.core.symbols;
    this.coreChecked = (this.b.core.checked ?? 0) + (this.b.dispatch.checked ?? 0);
    this.routineChecked = this.b.routine.checked ?? 0;
    this.open = o.open ?? realRig;
    this.reset();
  }

  /** The wrapper with the raw sine routine. */
  static sine(o: Omit<VoiceOptions, 'routine'> = {}): VoiceRig {
    return new VoiceRig(o);
  }

  reset(): void {
    this.dm = new Map();
    const zero = (byte: number, n: number) => {
      for (let k = 0; k < n; k++) this.dm.set(nw(byte) + k, 0);
    };
    zero(TABLE, 17 * VOICE_ROW);
    zero(VOICE_STATE, 32);
    zero(TYPE_CACHE, 8);
    zero(FRAME, FRAME_WORDS);
    zero(OUT, 32 * 32); // the voice buffers hold the last block (a routine that writes none leaves them)
    zero(RECORDS, Math.floor((32 * REC) / 4));
    zero(SLOTS, SLOT_WORDS);
    this.installSlots();
    this.dm.set(nw(TABLE), VOICE_TYPE);
    this.dm.set(nw(TABLE) + 1, this.b.renderPc);
    zero(REC_PTRS, 3); // no reply records yet (core/dsp-link has not run): the breadcrumbs stay in _dv_diag
    zero(DIAG, 32);
    zero(GUARD, 32);
    zero(ADAPTER._dv_st!, 16); // no track has written R (machine contract 1.2)
    [1, 2, 4, 5, 255, 255, 255, 255].forEach((w, k) => this.dm.set(nw(ADAPTER._dv_slots!) + k, w)); // the DT2 knob positions
  }

  /** What the machines service installs: slot 0 the render dispatch entry, slot 1 the unpack dispatch entry. */
  installSlots(): void {
    this.setSlot(0, this.coreSymbols._dv_run!);
    this.setSlot(1, this.coreSymbols._dv_unpack_run!);
  }

  /** Slot `index` of core/dsp-link's slot block (0: the stub takes the stock path). */
  setSlot(index: number, pc: number): void {
    this.dm.set(nw(SLOTS) + index, u32(pc));
  }

  word(address: number): number {
    return this.dm.get(address) ?? 0;
  }

  poke(address: number, value: number): void {
    this.dm.set(address, u32(value));
  }

  /** The mask voice 0 builds from the rows now in the table (type t sets bit t, 31 or more bit 31; free rows and the zero row's end are no types). */
  tableMask(): number {
    let mask = 0;
    for (let row = 0; row < 17; row++) {
      const t = this.word(nw(TABLE) + row * VOICE_ROW);
      if (t === 0) break;
      if (t !== 0xffffffff) mask |= 1 << Math.min(t, 31);
    }
    return u32(mask);
  }

  /** The two reply records core/dsp-link's block tail would have registered. */
  setRings(): void {
    this.dm.set(nw(REC_PTRS), RING_A);
    this.dm.set(nw(REC_PTRS) + 1, RING_B);
    this.dm.set(nw(REC_PTRS) + 2, STEP_WORD);
    // a core with [dsp.reply] sets this word of the slot block (core/dsp-link's block tail)
    this.dm.set(nw(SLOTS) + REPLY_MARKER_SLOT, 1);
    // the writer keeps the other bits of a record's words, so the records must hold something
    for (const ring of [RING_A, RING_B]) for (let k = 0; k < 0x100; k++) this.dm.set(nw(ring) + k, 0);
  }

  /** Halfword K of the frame copy. */
  hw(k: number, v: number): void {
    const word = nw(FRAME) + Math.floor(k / 2);
    const sh = 16 * (k % 2);
    this.dm.set(word, u32((this.word(word) & ~(0xffff << sh)) | ((v & 0xffff) << sh)));
  }

  setType(track: number, t: number): void {
    const word = nw(TYPE_CACHE) + Math.floor(track / 2);
    const sh = 16 * (track % 2);
    this.dm.set(word, u32((this.word(word) & ~(0xffff << sh)) | (t << sh)));
  }

  setNote(track: number, note: number, tune = 64, vel = 100): void {
    this.hw(1 + track, Math.trunc(note * 256));
    this.hw(0x6d + 0x30 * track, Math.trunc(tune * 256));
    this.hw(0x1a + track, vel << 8);
  }

  recWord(v: number, off: number, value: number): void {
    this.dm.set(nw(RECORDS + v * REC + off), u32(value));
  }

  /** The DM as ops: every word of `dm`, then the calls in order (the result of the last one comes back). */
  private async run(
    calls: {
      entry: number;
      regs: Record<string, number>;
      reads: Record<string, [number, number]>;
      maxSteps: number;
      readRegs: string[];
      before?: [number, number][];
    }[],
    breaks: number[],
  ): Promise<{ res: CallResult; names: string[]; all: CallResult[] }> {
    const last = calls.at(-1)!;
    const names = Object.keys(last.reads);
    const ops: Op[] = [{ poke: [...this.dm].map(([a, w]) => [a, u32(w)] as [number, number]) }];
    for (const c of calls) {
      // every run of the block hook is checked for the state it must keep (`blockHookStateFailures`)
      if (c.entry === this.coreSymbols._dv_block) c.readRegs = [...new Set([...c.readRegs, 'ASTATX', 'MODE1'])];
      if (c.before?.length) ops.push({ poke: c.before.map(([a, w]) => [a, u32(w)] as [number, number]) });
      ops.push({
        call: {
          pc: c.entry,
          regs: Object.fromEntries(Object.entries(c.regs).map(([n, v]) => [n, u32(v)])),
          max_steps: c.maxSteps,
          reads: Object.keys(c.reads).map((n) => c.reads[n]!),
          read_regs: c.readRegs,
        },
      });
    }
    const { port, first } = await this.open({
      return_sw: RETURN_SW,
      breaks,
      code: [this.b.core, this.b.dispatch, this.b.routine].map((l) => ({
        address: SW_ALIAS_BASE + 2 * l.baseSw,
        hex: l.codeBoot,
      })),
      ops,
    });
    await port.close();
    calls.forEach((c, i) => {
      if (c.entry !== this.coreSymbols._dv_block) return;
      const bad = blockHookStateFailures(c.regs, first[i]!);
      if (bad.length) throw new Error(bad.join('; '));
    });
    return { res: first.at(-1)!, names, all: first };
  }

  /**
   * The block hook (`_dv_block`) as the frame consumer runs it before the voice loop: R4, R8, R12 hold the stand-in values the firmware would have, every other
   * register is hostile. Returns the call: `regs` are the registers it left, `in` the ones it was given; `reads` the words asked for (`mask`, `active` are always there).
   */
  async blockStart(
    o: { regs?: Record<string, number>; reads?: Record<string, [number, number]>; readRegs?: string[] } = {},
  ): Promise<VoiceCall> {
    const regs: Record<string, number> = { ...BLOCK_REGS, ...o.regs };
    const reads: Record<string, [number, number]> = { mask: [nw(MASK), 1], active: [nw(ACTIVE), 1], ...o.reads };
    const readRegs = o.readRegs ?? Object.keys(BLOCK_REGS);
    const r = await this.run(
      [{ entry: this.coreSymbols._dv_block!, regs, reads, maxSteps: 20000, readRegs }],
      [BLOCK_BP],
    );
    return this.finish(r, regs, readRegs);
  }

  /**
   * One call the way the engine makes it. `ctx` is the context registers: undefined draws a new hostile context from the rig's seed,
   * "friendly" the constants the old rig assumed, an object is taken as given (missing names friendly).
   */
  async call(v: number, o: CallOptions = {}): Promise<VoiceCall> {
    const ctx: Context =
      o.ctx === undefined
        ? drawContext(this.ctxRng)
        : o.ctx === 'friendly'
          ? { ...FRIENDLY }
          : { ...FRIENDLY, ...o.ctx };
    this.lastCtx = { ...ctx };
    const saved: Record<string, number> = {};
    for (const n of [3, 5, 6, 7, 9, 10, 11, 13, 15]) saved[`R${n}`] = 0x7000 + n;
    Object.assign(saved, { I0: 0x20000010, I1: 0x20000020, I2: 0x20000030, I3: 0x20000040, I5: 0x20000050 });
    Object.assign(saved, { M1: 11, M2: 12, M3: 13, I8: 0x20000080, I9: 0x20000090, M8: 5 });
    const regs: Record<string, number> = {
      R4: RECORDS + v * REC,
      R8: OUT + v * 0x80,
      R12: 32,
      R14: 32 - v,
      ...ctx,
      I6: STACK,
      I7: STACK,
      ...saved,
      ...o.regs,
    };
    this.dm.set(nw(STACK) - 1, RETURN_SW - 1); // the return address the CJUMP pushed: [I6 - 1]
    this.dm.set(nw(STACK), 0x20000ff0); // the caller's frame pointer: [I6]
    const reads: Record<string, [number, number]> = {
      out: [nw(OUT + v * 0x80), 32],
      table: [nw(TABLE), 4],
      ...o.reads,
    };
    // the block hook runs first, as the frame consumer's hook does before the voice loop; then the measured call of the voice
    const over: [number, number][] = [];
    if (o.mask !== undefined) over.push([nw(MASK), o.mask]);
    if (o.active !== undefined) over.push([nw(ACTIVE), o.active]);
    return this.finish(
      await this.run(
        [
          { entry: this.coreSymbols._dv_block!, regs: { ...BLOCK_REGS }, reads: {}, maxSteps: 20000, readRegs: [] },
          {
            entry: this.coreSymbols._dv_entry!,
            regs,
            reads,
            maxSteps: o.maxSteps ?? 20000,
            readRegs: READ_REGS,
            before: over,
          },
        ],
        [STOCK_BP, BLOCK_BP, ...(o.breaks ?? [])],
      ),
      regs,
      READ_REGS,
    );
  }

  /** The frame consumer's call of the per-track unpack (R12 = track, R8 = its even voice), hooked by `_dv_unpack`; `reads.lev` is knob 7's frame word after it. */
  async unpack(track: number, mask?: number): Promise<VoiceCall> {
    this.dm.set(nw(MASK), mask === undefined ? this.tableMask() : mask);
    const regs = { ...FRIENDLY, R12: track, R8: 2 * track, I6: STACK, I7: STACK };
    const reads: Record<string, [number, number]> = { lev: [nw(FRAME + 0xec + 0x60 * track), 1] };
    return this.finish(
      await this.run(
        [{ entry: this.coreSymbols._dv_unpack!, regs, reads, maxSteps: 20000, readRegs: [] }],
        [UNPACK_BP],
      ),
      regs,
      [],
    );
  }

  private finish(
    { res, names }: { res: CallResult; names: string[]; all?: CallResult[] },
    given: Record<string, number>,
    readRegs: readonly string[],
  ): VoiceCall {
    for (const n of readRegs) {
      if (res.regs[n] == null) throw new Error(`the rig did not report register ${n} (call at pc ${res.final_pc})`);
    }
    return {
      halt: res.halt,
      finalPc: res.final_pc,
      instructions: res.instructions,
      regs: Object.fromEntries(Object.entries(res.regs).map(([n, v]) => [n, v as number])),
      in: given,
      stacks: res.stacks,
      reads: Object.fromEntries(names.map((n, i) => [n, res.reads[i] ?? []])),
    };
  }
}

/** The call stopped at the stand-in SW (a return or a break) and not by a step limit or a trap. */
export const stopsAt = (out: VoiceCall, sw: number): boolean => out.halt === 'breakpoint' && out.finalPc === sw;

/**
 * A routine that stores what it sees of the breadcrumbs and clears the block: the diagnostic word, the three DSP words of reply word 18 (diagnostic
 * word 14, the breadcrumb) of each record (`replyWordOfDsp` reads them) and the dispatch count.
 */
export const CRUMB_PROBE = `
.SECTION/PM seg_pmco;
.GLOBAL _crumb_probe;
_crumb_probe:
    I0 = 0x2009B000;
    R0 = DM(0x2009D030);
    DM(0, I0) = R0;
    R0 = DM(0x200A034C);
    DM(1, I0) = R0;
    R0 = DM(0x200A0350);
    DM(2, I0) = R0;
    R0 = DM(0x200A0354);
    DM(3, I0) = R0;
    R0 = DM(0x200A234C);
    DM(4, I0) = R0;
    R0 = DM(0x200A2350);
    DM(5, I0) = R0;
    R0 = DM(0x200A2354);
    DM(6, I0) = R0;
    R0 = DM(0x2009D034);
    DM(7, I0) = R0;
    I0 = R8;
    R0 = 0;
    LCNTR = 32, DO _cp_z UNTIL LCE;
_cp_z: DM(I0, M6) = R0;
    JUMP (M13, I13);
`;

/** The wrapper around `CRUMB_PROBE`. */
export function crumbRig(defines: readonly string[] = [], seed?: number): VoiceRig {
  return new VoiceRig({
    defines,
    ...(seed === undefined ? {} : { seed }),
    routine: { text: CRUMB_PROBE, base: 0xb93c00, externs: () => ({}), symbol: '_crumb_probe' },
  });
}
