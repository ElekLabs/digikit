/** Emits code that puts an expression in a register, and code that jumps on a test. */
import type { Checked, Local } from '../checker/checked.ts';
import { childExprs } from '../checker/walk.ts';
import type { Builtin } from '../gen/builtins.ts';
import type { OpName } from '../gen/isa.ts';
import type { BinaryOp, Expr } from '../syntax-tree.ts';
import { fits16, fits8, type FunctionCode } from './function-code.ts';

type Arithmetic = '+' | '-' | '*' | '/' | '%';
type Comparison = '==' | '!=' | '<' | '<=' | '>' | '>=';

/** The register and immediate forms of each arithmetic operator. */
const ARITHMETIC: Record<Arithmetic, [OpName, OpName]> = {
  '+': ['ADD', 'ADDI'],
  '-': ['SUB', 'ADDI'],
  '*': ['MUL', 'MULI'],
  '/': ['DIV', 'DIVI'],
  '%': ['MOD', 'MODI'],
};

// The register form (operands swapped when `swap`), then `reg OP n` and `n OP reg` immediate forms.
const COMPARISON: Record<Comparison, { reg: OpName; swap: boolean; imm: OpName; flipped: OpName }> = {
  '==': { reg: 'EQ', swap: false, imm: 'EQI', flipped: 'EQI' },
  '!=': { reg: 'NE', swap: false, imm: 'NEI', flipped: 'NEI' },
  '<': { reg: 'LT', swap: false, imm: 'LTI', flipped: 'GTI' },
  '<=': { reg: 'LE', swap: false, imm: 'LEI', flipped: 'GEI' },
  '>': { reg: 'LT', swap: true, imm: 'GTI', flipped: 'LTI' },
  '>=': { reg: 'LE', swap: true, imm: 'GEI', flipped: 'LEI' },
};

const isComparison = (op: BinaryOp): op is Comparison => op in COMPARISON;

/** The number of `e` when it fits a signed byte. */
const byte = (e: Expr): number | null => (e.kind === 'num' && fits8(e.value) ? e.value : null);

export class ExpressionEmitter {
  readonly #checked: Checked;
  readonly #code: FunctionCode;

  constructor(checked: Checked, code: FunctionCode) {
    this.#checked = checked;
    this.#code = code;
  }

  /** The register with the value of `e`: a local's own, else a temporary that the caller frees. */
  register(e: Expr): number {
    if (e.kind === 'name') {
      const ref = this.#checked.info.get(e)?.ref;
      if (ref?.k === 'local') return ref.local.slot;
    }
    const temporary = this.#code.alloc();
    this.into(e, temporary, true);
    return temporary;
  }

  /** Compiles `e` into `dst`. `fresh`: `e` does not read `dst`, so a call can build arguments there. */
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

  /** Emits code that jumps when `e` equals `when`. Returns the jumps to land. */
  test(e: Expr, when: boolean): number[] {
    return this.#code.temps(() => {
      if (e.kind === 'un' && e.op === '!') return this.test(e.arg, !when);
      if (e.kind === 'bin' && (e.op === '&&' || e.op === '||')) {
        const either = (e.op === '&&') !== when;
        // `&&` jumps when false and `||` when true: either side takes the jump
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

  /** Whether writing `e` straight into `local` could overwrite it before `e` reads it. */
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

  /** `dst = left OP value`, with the immediate form for a suitable small number. */
  arithmetic(op: Arithmetic, dst: number, left: number, value: Expr): void {
    const [register, immediate] = ARITHMETIC[op];
    const n = value.kind === 'num' ? (op === '-' ? -value.value : value.value) : null;
    // immediate `/` and `%` cannot divide by 0, so 0 uses the register form, which fails at run time
    const usable = n !== null && fits8(n) && !((op === '/' || op === '%') && n === 0);
    if (usable) this.#code.op(immediate, dst, left, n);
    else this.#code.op(register, dst, left, this.register(value));
  }

  /** A new list in `dst`, then one append per item. A small number is in the instruction. */
  #list(e: Expr & { kind: 'list' }, dst: number): void {
    const capacity = this.#code.alloc();
    this.#code.load(capacity, e.items.length);
    this.#code.recordList(this.#checked.capacity.get(e)!);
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
    // the callee's frame starts at its first argument, so registers above it are free
    const inPlace = fresh && dst === this.#code.top() - 1;
    const base = inPlace ? dst : this.#code.alloc(Math.max(1, args.length));
    if (inPlace && args.length > 1) this.#code.alloc(args.length - 1);
    args.forEach((a, i) => this.into(a, base + i, true));
    this.#code.call(base, ref.fn.index);
    if (base !== dst && ref.fn.ret !== 'void') this.#code.op('MOV', dst, base);
  }

  #builtin(e: Expr, b: Builtin, recv: Expr | null, args: Expr[], dst: number): void {
    // `layout` names the operands: d result, r receiver, 1 and 2 arguments, u last argument and result
    const updated = b.layout.includes('u') ? this.#code.alloc() : null;
    const values = [...(recv ? [recv] : []), ...args];
    // evaluate in source order: an argument can draw from a random generator
    const registers = values.map((value, i) => {
      if (updated === null || i < values.length - 1) return this.register(value);
      this.into(value, updated, true);
      return updated;
    });
    const operands = [...b.layout].map((place) => {
      if (place === 'd') return dst;
      if (place === 'u') return updated!;
      return registers[place === 'r' ? 0 : Number(place) - (recv ? 0 : 1)]!;
    });
    const items = this.#checked.capacity.get(e);
    if (items !== undefined) this.#code.recordList(items);
    this.#code.op(b.op, operands[0] ?? 0, operands[1] ?? 0, operands[2] ?? 0);
    if (updated !== null) this.#code.op('MOV', dst, updated);
  }
}

/** Whether `e` writes its result register before it reads all operands (branch or list). */
function writesEarly(e: Expr): boolean {
  if (e.kind === 'cond' || e.kind === 'list' || (e.kind === 'bin' && (e.op === '&&' || e.op === '||'))) return true;
  return childExprs(e).some(writesEarly);
}
