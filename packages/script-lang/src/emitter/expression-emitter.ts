/** Code for an expression into a register, and for a test that jumps. */
import type { Checked, Local } from '../checker/checked.ts';
import { childExprs } from '../checker/walk.ts';
import type { Builtin } from '../gen/builtins.ts';
import type { OpName } from '../gen/isa.ts';
import type { BinaryOp, Expr } from '../syntax-tree.ts';
import { fits16, fits8, type FunctionCode } from './function-code.ts';

type Arithmetic = '+' | '-' | '*' | '/' | '%';
type Comparison = '==' | '!=' | '<' | '<=' | '>' | '>=';

/** The register form of each arithmetic operator and its form with an immediate right side. */
const ARITHMETIC: Record<Arithmetic, [OpName, OpName]> = {
  '+': ['ADD', 'ADDI'],
  '-': ['SUB', 'ADDI'],
  '*': ['MUL', 'MULI'],
  '/': ['DIV', 'DIVI'],
  '%': ['MOD', 'MODI'],
};

// the register form (operands swapped when `swap`), the immediate form of `reg OP n` and that of `n OP reg`
const COMPARISON: Record<Comparison, { reg: OpName; swap: boolean; imm: OpName; flipped: OpName }> = {
  '==': { reg: 'EQ', swap: false, imm: 'EQI', flipped: 'EQI' },
  '!=': { reg: 'NE', swap: false, imm: 'NEI', flipped: 'NEI' },
  '<': { reg: 'LT', swap: false, imm: 'LTI', flipped: 'GTI' },
  '<=': { reg: 'LE', swap: false, imm: 'LEI', flipped: 'GEI' },
  '>': { reg: 'LT', swap: true, imm: 'GTI', flipped: 'LTI' },
  '>=': { reg: 'LE', swap: true, imm: 'GEI', flipped: 'LEI' },
};

const isComparison = (op: BinaryOp): op is Comparison => op in COMPARISON;

/** The number of `e` when it is one that fits a signed byte. */
const byte = (e: Expr): number | null => (e.kind === 'num' && fits8(e.value) ? e.value : null);

export class ExpressionEmitter {
  readonly #checked: Checked;
  readonly #code: FunctionCode;

  constructor(checked: Checked, code: FunctionCode) {
    this.#checked = checked;
    this.#code = code;
  }

  /** The register that holds the value of `e`: a local's own, else a temporary that the caller frees. */
  register(e: Expr): number {
    if (e.kind === 'name') {
      const ref = this.#checked.info.get(e)?.ref;
      if (ref?.k === 'local') return ref.local.slot;
    }
    const temporary = this.#code.alloc();
    this.into(e, temporary, true);
    return temporary;
  }

  /**
   * Compiles `e` into `dst`. `fresh` says that `e` does not read what `dst` holds (a new local or a temporary), which lets a call build
   * its arguments in place.
   */
  into(e: Expr, dst: number, fresh: boolean): void {
    this.#code.temps(() => {
      switch (e.kind) {
        case 'num':
          this.#code.load(dst, e.value);
          return;
        case 'bool':
          this.#code.immediate('LDI', dst, e.value ? 1 : 0);
          return;
        case 'name':
          this.#name(e, dst);
          return;
        case 'un':
          this.#code.op(e.op === '!' ? 'NOT' : 'NEG', dst, this.register(e.arg));
          return;
        case 'bin':
          this.#binary(e, dst);
          return;
        case 'cond': {
          const otherwise = this.test(e.test, false);
          this.into(e.yes, dst, fresh);
          const end = this.#code.jump('JMP');
          otherwise.forEach((site) => this.#code.land(site));
          this.into(e.no, dst, fresh);
          this.#code.land(end);
          return;
        }
        case 'index': {
          const list = this.register(e.obj);
          this.#code.op('IDX', dst, list, this.register(e.index));
          return;
        }
        case 'list':
          this.#list(e, dst);
          return;
        case 'member':
        case 'call':
          this.#call(e, dst, fresh);
          return;
      }
    });
  }

  /** Code that jumps when `e` equals `when` and falls through otherwise; returns the jumps to land. */
  test(e: Expr, when: boolean): number[] {
    return this.#code.temps(() => {
      if (e.kind === 'un' && e.op === '!') return this.test(e.arg, !when);
      if (e.kind === 'bin' && (e.op === '&&' || e.op === '||')) {
        const either = (e.op === '&&') !== when;
        // `&&` jumping when false, `||` jumping when true: either side takes the jump
        if (either) return [...this.test(e.lhs, when), ...this.test(e.rhs, when)];
        const skip = this.test(e.lhs, !when);
        const taken = this.test(e.rhs, when);
        skip.forEach((site) => this.#code.land(site));
        return taken;
      }
      const register = this.register(e);
      return [this.#code.jump(when ? 'JT' : 'JF', register)];
    });
  }

  /** Whether writing `e` straight into `local` could overwrite it before `e` has read it. */
  overwrites(e: Expr, local: Local): boolean {
    return writesEarly(e) && this.#reads(e, local);
  }

  #reads(e: Expr, local: Local): boolean {
    const ref = this.#checked.info.get(e)?.ref;
    if (ref?.k === 'local' && ref.local === local) return true;
    return childExprs(e).some((c) => this.#reads(c, local));
  }

  #name(e: Expr, dst: number): void {
    const ref = this.#checked.info.get(e)!.ref!;
    if (ref.k === 'param') this.#code.op('PARAM', dst, ref.index);
    else if (ref.k === 'local' && ref.local.slot !== dst) this.#code.op('MOV', dst, ref.local.slot);
  }

  #binary(e: Expr & { kind: 'bin' }, dst: number): void {
    if (e.op === '&&' || e.op === '||') {
      this.into(e.lhs, dst, true);
      const end = this.#code.jump(e.op === '&&' ? 'JF' : 'JT', dst);
      this.into(e.rhs, dst, true);
      this.#code.land(end);
      return;
    }
    const lhs = byte(e.lhs);
    const rhs = byte(e.rhs);
    if (isComparison(e.op)) {
      const forms = COMPARISON[e.op];
      if (rhs !== null) this.#code.op(forms.imm, dst, this.register(e.lhs), rhs);
      else if (lhs !== null) this.#code.op(forms.flipped, dst, this.register(e.rhs), lhs);
      else {
        const l = this.register(e.lhs);
        const r = this.register(e.rhs);
        this.#code.op(forms.reg, dst, forms.swap ? r : l, forms.swap ? l : r);
      }
      return;
    }
    const [, immediate] = ARITHMETIC[e.op];
    if (lhs !== null && rhs === null && (e.op === '+' || e.op === '*')) {
      this.#code.op(immediate, dst, this.register(e.rhs), lhs);
    } else this.arithmetic(e.op, dst, this.register(e.lhs), e.rhs);
  }

  /** `dst = left OP value`, with the immediate form when `value` is a small number that allows it. */
  arithmetic(op: Arithmetic, dst: number, left: number, value: Expr): void {
    const [register, immediate] = ARITHMETIC[op];
    const n = value.kind === 'num' ? (op === '-' ? -value.value : value.value) : null;
    // the immediate forms of `/` and `%` cannot divide by 0: that stays a run error of the register form
    const usable = n !== null && fits8(n) && !((op === '/' || op === '%') && n === 0);
    if (usable) this.#code.op(immediate, dst, left, n);
    else this.#code.op(register, dst, left, this.register(value));
  }

  /** A new list in `dst`, then one append per element: a small number is in the instruction, anything else in a register. */
  #list(e: Expr & { kind: 'list' }, dst: number): void {
    const capacity = this.#code.alloc();
    this.#code.load(capacity, e.items.length);
    this.#code.list(this.#checked.capacity.get(e)!);
    this.#code.op('NEWI', dst, capacity);
    for (const item of e.items) {
      const n = item.kind === 'num' ? item.value : item.kind === 'bool' ? Number(item.value) : null;
      if (n !== null && fits16(n)) this.#code.immediate('PUSHI', dst, n);
      else this.#code.temps(() => this.#code.op('PUSH', dst, this.register(item)));
    }
  }

  #call(e: Expr & { kind: 'member' | 'call' }, dst: number, fresh: boolean): void {
    const ref = this.#checked.info.get(e)!.ref!;
    const args = e.kind === 'call' ? e.args : [];
    if (ref.k === 'builtin') {
      this.#builtin(e, ref.b, ref.recv, args, dst);
      return;
    }
    if (ref.k !== 'fn') throw new Error('a call that resolves to no function');
    // the callee's frame starts at its first argument, so whatever was evaluated above it is dead
    const inPlace = fresh && dst === this.#code.top() - 1;
    const base = inPlace ? dst : this.#code.alloc(Math.max(1, args.length));
    if (inPlace && args.length > 1) this.#code.alloc(args.length - 1);
    args.forEach((a, i) => this.into(a, base + i, true));
    this.#code.call(base, ref.fn.index);
    if (base !== dst && ref.fn.ret !== 'void') this.#code.op('MOV', dst, base);
  }

  #builtin(e: Expr, b: Builtin, recv: Expr | null, args: Expr[], dst: number): void {
    const operands = [...b.layout].map((place) => {
      if (place === 'd') return dst;
      return this.register(place === 'r' ? recv! : args[Number(place) - 1]!);
    });
    const items = this.#checked.capacity.get(e);
    if (items !== undefined) this.#code.list(items);
    this.#code.op(b.op, operands[0] ?? 0, operands[1] ?? 0, operands[2] ?? 0);
  }
}

/** Whether the code of `e` writes its result register before it has read every operand: a branch, or a list being filled. */
function writesEarly(e: Expr): boolean {
  if (e.kind === 'cond' || e.kind === 'list' || (e.kind === 'bin' && (e.op === '&&' || e.op === '||'))) return true;
  return childExprs(e).some(writesEarly);
}
