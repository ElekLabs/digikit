/**
 * A rig for a filter's DSP side (<dk/filters/gen/filter.h>): its `coef` and `process` entries on the generated native core,
 * called the way the contract says the caller does it.
 *
 *     const rig = await FilterRig.open({ prefix: 'rbnk', sources }, { voices: 2 });
 *     await rig.coef(0, cutoff, k1, k2);
 *     const c = await rig.process(0, 0, block);   // c.samples (32 floats), c.instructions
 *
 * The coefficient block of a voice and the state of each voice and channel start zeroed (`clear` zeroes them again). The
 * registers the contract keeps carry marks into each call and must come back, and the module may store only to the block, its
 * coefficients, its state and its own data. Both devices run the same core, so the counts are the same on both.
 */
import { CONTEXT_REGS, FRIENDLY, OUT, RETURN_SW, STACK, contextBad, f2w, nw, w2f } from './context.ts';
import { OpQueue, realRig, type RigOpener } from './ops.ts';
import {
  CODE_BASE,
  DATA_BASE,
  DATA_END,
  dataWords,
  linkAll,
  placeCode,
  placeData,
  sourceObject,
  type Init,
  type Range,
} from './place.ts';
import type { CallResult, RigPort } from './rig.ts';
import { ConformError } from './spec.ts';
import { strayStores } from './stores.ts';
import { SW_ALIAS_BASE, type Linked } from './toolchain.ts';

export const FILTER_MAGIC = 0x444b464c; // DK_FILTER_MAGIC
export const FILTER_CLEAR_AT_NOTE = 1;
const BLOCK = 32;

/** The registers a module keeps (sdk/dsp/REGISTERS.md) that no context draw covers, with the marks they carry in. */
const KEPT: Record<string, number> = Object.fromEntries([
  ...Array.from({ length: 16 }, (_, n) => [`S${n}`, 0x5100 + n]),
  ...[8, 9, 10, 11, 14, 15].map((n) => [`I${n}`, 0x20000100 + 16 * n]),
  ...[0, 8, 9, 10, 11, 12].map((n) => [`M${n}`, 3 + n]),
]);

export interface FilterSpec {
  /** the `<x>` of the symbols `_<x>_coef`, `_<x>_process` and `_<x>_desc` */
  prefix: string;
  sources: readonly string[];
}

export interface FilterDesc {
  flags: number;
  coefBytes: number;
  stateBytes: number;
  stackBytes: number;
}

export interface FilterBuilt {
  linked: Linked[];
  symbols: Record<string, number>;
  inits: Init[];
  data: Record<string, number>;
  moduleCode: [number, number][];
  moduleData: Range[];
  desc: FilterDesc;
  /** where the free L2 behind the module's data starts */
  end: number;
}

export function buildFilter(spec: FilterSpec): FilterBuilt {
  const objs = spec.sources.map((s) => sourceObject(s));
  const { data, inits, own, end } = placeData(objs, DATA_BASE);
  const words = dataWords(inits, data[`_${spec.prefix}_desc`], 7);
  if (words?.[0] !== FILTER_MAGIC) throw new ConformError(`_${spec.prefix}_desc is no dk_filter_desc`);
  const [, , flags, coefBytes, stateBytes, , stackBytes] = words as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const code = placeCode(objs);
  if (code.bases[0] !== CODE_BASE) throw new ConformError('filter code is not at the code base');
  const { linked, symbols } = linkAll(objs, code.bases, data);
  return {
    linked,
    symbols,
    inits,
    data,
    end,
    desc: { flags, coefBytes, stateBytes, stackBytes },
    moduleCode: objs.map((o, i) => [code.bases[i]!, code.bases[i]! + o.parcels]),
    moduleData: own.flat(),
  };
}

export interface FilterCall {
  /** the 32 samples of the block after the call (`coef`: empty) */
  samples: number[];
  instructions: number;
  returned: boolean;
  halt: string;
  finalPc: number;
  /** R0 of `process` when negative, else 0 */
  fault: number;
  /** kept and context registers that did not come back */
  regsBad: string[];
  /** stores of the module's code outside what it may write */
  foreign: string[];
  profile: [pc: number, count: number][];
}

export interface FilterRigOptions {
  voices?: number;
  channels?: number;
  stepLimit?: number;
  profile?: boolean;
  open?: RigOpener;
  built?: FilterBuilt;
}

export class FilterRig {
  readonly built: FilterBuilt;
  readonly voices: number;
  readonly channels: number;
  readonly stepLimit: number;
  private readonly prefix: string;
  private readonly profile: boolean;
  private readonly q = new OpQueue();
  private readonly coefAt: number[] = [];
  private readonly stateAt: number[][] = [];
  private port!: RigPort;

  private constructor(spec: FilterSpec, o: FilterRigOptions) {
    this.built = o.built ?? buildFilter(spec);
    this.prefix = spec.prefix;
    this.voices = o.voices ?? 1;
    this.channels = o.channels ?? 1;
    this.stepLimit = o.stepLimit ?? 100_000;
    this.profile = o.profile ?? false;
    const { desc } = this.built;
    let at = this.built.end;
    const take = (bytes: number): number => {
      const start = Math.ceil(at / 8) * 8;
      at = start + bytes;
      return start;
    };
    for (let v = 0; v < this.voices; v++) {
      this.coefAt.push(take(desc.coefBytes));
      this.stateAt.push(Array.from({ length: this.channels }, () => take(desc.stateBytes)));
    }
    if (at > DATA_END) throw new ConformError('the filter does not fit the rig memory');
  }

  static async open(spec: FilterSpec, o: FilterRigOptions = {}): Promise<FilterRig> {
    const rig = new FilterRig(spec, o);
    const q = new OpQueue();
    for (const init of rig.built.inits) {
      const view = new DataView(init.bytes.buffer, init.bytes.byteOffset, init.bytes.byteLength);
      for (let k = 0; k < Math.floor(init.bytes.length / 4); k++)
        q.poke(nw(init.address) + k, view.getUint32(4 * k, true));
    }
    const { port } = await (o.open ?? realRig)({
      return_sw: RETURN_SW,
      breaks: [RETURN_SW],
      watch: rig.built.moduleCode,
      code: rig.built.linked.map((l) => ({ address: SW_ALIAS_BASE + 2 * l.baseSw, hex: l.codeBoot })),
      ops: q.take(),
    });
    rig.port = port;
    for (let v = 0; v < rig.voices; v++) rig.clear(v);
    return rig;
  }

  async close(): Promise<void> {
    await this.port.close();
  }

  private zero(address: number, bytes: number): void {
    for (let k = 0; k < bytes / 4; k++) this.q.poke(nw(address) + k, 0);
  }

  /** The voice takes a new filter: its coefficients and the states of its channels become zero. */
  clear(voice: number): void {
    this.zero(this.coefAt[voice]!, this.built.desc.coefBytes);
    for (const state of this.stateAt[voice]!) this.zero(state, this.built.desc.stateBytes);
  }

  /** A note starts on the voice: the states become zero if the filter asks for it. */
  noteOn(voice: number): void {
    if (this.built.desc.flags & FILTER_CLEAR_AT_NOTE)
      for (const state of this.stateAt[voice]!) this.zero(state, this.built.desc.stateBytes);
  }

  private async call(entry: string, args: number[], allowed: Range[], block: boolean): Promise<FilterCall> {
    const q = this.q;
    const [r4, r8, r12, r14] = args as [number, number, number, number];
    const marks = { ...KEPT };
    q.poke(nw(STACK) - 1, RETURN_SW - 1);
    q.push({
      call: {
        pc: this.built.symbols[`_${this.prefix}_${entry}`]!,
        regs: {
          ...marks,
          ...FRIENDLY,
          R4: r4,
          R8: r8,
          R12: r12,
          R14: r14,
          I6: STACK,
          I7: STACK,
          I13: RETURN_SW,
          M13: 0,
        },
        max_steps: this.stepLimit,
        reads: block ? [[nw(OUT), BLOCK]] : [],
        read_regs: ['R0', 'I6', 'I7', ...Object.keys(marks), ...CONTEXT_REGS],
        ...(this.profile ? { profile: true } : {}),
      },
    });
    const res = (await this.port.run(q.take())).at(-1) as CallResult;
    const returned = res.halt === 'breakpoint' && res.final_pc === RETURN_SW;
    const regsBad: string[] = [];
    if (returned) {
      regsBad.push(...Object.keys(marks).filter((n) => (res.regs[n] ?? -1) >>> 0 !== marks[n]! >>> 0));
      regsBad.push(...['I6', 'I7'].filter((n) => res.regs[n] !== STACK));
      regsBad.push(...contextBad(res.regs, FRIENDLY, res.final_pc));
    }
    const stack = this.built.desc.stackBytes;
    return {
      samples: block ? (res.reads[0] ?? []).map((w) => w2f(w ?? 0)) : [],
      instructions: res.instructions,
      returned,
      halt: res.halt,
      finalPc: res.final_pc,
      fault: block && (res.regs.R0 ?? 0) >>> 31 ? res.regs.R0! | 0 : 0,
      regsBad,
      foreign: strayStores(
        this.built.moduleCode,
        [...this.built.moduleData, ...allowed, { address: STACK - stack, bytes: stack }],
        res.stores,
      ).map(({ pc, at, width }) => `store of ${width} bytes to 0x${at.toString(16)} at pc 0x${pc.toString(16)}`),
      profile: res.profile ?? [],
    };
  }

  /** The coefficients of the voice's next block: the stock cutoff and the two knobs, each 0.0 to 1.0. */
  coef(voice: number, cutoff: number, k1: number, k2: number): Promise<FilterCall> {
    const at = this.coefAt[voice]!;
    return this.call(
      'coef',
      [at, f2w(cutoff), f2w(k1), f2w(k2)],
      [{ address: at, bytes: this.built.desc.coefBytes }],
      false,
    );
  }

  /** One block of one channel, in place. */
  process(voice: number, channel: number, samples: ArrayLike<number>): Promise<FilterCall> {
    for (let k = 0; k < BLOCK; k++) this.q.poke(nw(OUT) + k, f2w(samples[k]!));
    const state = this.stateAt[voice]![channel]!;
    const coef = this.coefAt[voice]!;
    return this.call(
      'process',
      [coef, state, OUT, BLOCK],
      [
        { address: OUT, bytes: 4 * BLOCK },
        { address: state, bytes: this.built.desc.stateBytes },
      ],
      true,
    );
  }

  /** The float words of a voice's coefficient block, and of one channel's state. */
  async peek(voice: number, channel = 0): Promise<{ coef: number[]; state: number[] }> {
    const read = (address: number, bytes: number): [number, number] => [nw(address), bytes / 4];
    this.q.push({
      call: {
        pc: RETURN_SW,
        regs: {},
        max_steps: 0,
        reads: [
          read(this.coefAt[voice]!, this.built.desc.coefBytes),
          read(this.stateAt[voice]![channel]!, this.built.desc.stateBytes),
        ],
        read_regs: [],
      },
    });
    const res = (await this.port.run(this.q.take())).at(-1) as CallResult;
    const floats = (i: number): number[] => (res.reads[i] ?? []).map((w) => w2f(w ?? 0));
    return { coef: floats(0), state: floats(1) };
  }
}
