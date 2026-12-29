/** The words of one function as they are written: the registers in use, the jumps still to land and the constants. */
import { ScriptError, type Span } from '../diagnostic.ts';
import { OP_CODE, OPS, type OpName } from '../gen/isa.ts';
import type { CompiledFn } from './compiled.ts';

const MAX_REGISTERS = 250;

export const fits8 = (n: number) => n >= -128 && n <= 127;
export const fits16 = (n: number) => n >= -32768 && n <= 32767;

const word = (op: OpName, a: number, b: number, c: number) =>
  ((OP_CODE[op] << 24) | ((a & 255) << 16) | ((b & 255) << 8) | (c & 255)) >>> 0;
const wordSbx = (op: OpName, a: number, sbx: number) =>
  ((OP_CODE[op] << 24) | ((a & 255) << 16) | (sbx & 0xffff)) >>> 0;

/** Where the constants of every function go; a value is stored once. */
export class Constants {
  readonly values: number[] = [];

  index(n: number): number {
    const found = this.values.indexOf(n);
    return found >= 0 ? found : this.values.push(n | 0) - 1;
  }
}

export class FunctionCode {
  readonly #words: number[] = [];
  readonly #loops: CompiledFn['loops'] = [];
  readonly #calls: CompiledFn['calls'] = [];
  readonly #lists: CompiledFn['lists'] = [];
  readonly #constants: Constants;
  readonly #at: Span;
  #top: number;
  #high: number;

  constructor(constants: Constants, args: number, at: Span) {
    this.#constants = constants;
    this.#at = at;
    this.#top = args;
    this.#high = args;
  }

  /** The place of the next word. */
  here(): number {
    return this.#words.length;
  }

  op(op: OpName, a = 0, b = 0, c = 0): void {
    this.#words.push(word(op, a, b, c));
  }

  immediate(op: OpName, a: number, value: number): number {
    return this.#words.push(wordSbx(op, a, value)) - 1;
  }

  /** `dst = n`, from the constants when it does not fit the instruction. */
  load(dst: number, n: number): void {
    if (fits16(n)) this.immediate('LDI', dst, n);
    else {
      const i = this.#constants.index(n);
      this.op('LDK', dst, i >> 8, i & 255);
    }
  }

  /** A jump with no target yet; `land` gives it one. */
  jump(op: 'JMP' | 'JF' | 'JT' | 'FORCHK' | 'FORNEXT', register = 0): number {
    return this.#words.push(wordSbx(op, register, 0)) - 1;
  }

  land(site: number, target = this.#words.length): void {
    const offset = target - (site + 1);
    const old = this.#words[site]!;
    const op = OPS[old >>> 24]!;
    if (op === 'JMP') this.#words[site] = ((OP_CODE.JMP << 24) | (offset & 0xffffff)) >>> 0;
    else {
      if (!fits16(offset)) throw new ScriptError('limit', 'this function is too long for a jump', this.#at);
      this.#words[site] = wordSbx(op, (old >>> 16) & 255, offset);
    }
  }

  alloc(registers = 1): number {
    const first = this.#top;
    this.#top += registers;
    this.#high = Math.max(this.#high, this.#top);
    if (this.#high > MAX_REGISTERS) throw new ScriptError('limit', 'this function needs too many registers', this.#at);
    return first;
  }

  top(): number {
    return this.#top;
  }

  /** Registers allocated inside `body` are free again after it. */
  temps<T>(body: () => T): T {
    const top = this.#top;
    const result = body();
    this.#top = top;
    return result;
  }

  loop(start: number, end: number, turns: number): void {
    this.#loops.push({ start, end, turns });
  }

  call(base: number, callee: number): void {
    this.#calls.push({ at: this.#words.length, callee });
    this.op('CALL', base, callee);
  }

  /** The next word makes a list of at most `items` items. */
  list(items: number): void {
    this.#lists.push({ at: this.#words.length, items });
  }

  finish(nparams: number): CompiledFn {
    const [loops, calls, lists] = [this.#loops, this.#calls, this.#lists];
    return { nparams, nregs: this.#high + 1, code: this.#words, loops, calls, lists };
  }
}
