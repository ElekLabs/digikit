/**
 * The most turns of each `for` and the most items of each new list, from number ranges.
 * A range comes from a number, a param, `ctx.length`, `len()`, `rng.int`, a constant `let`,
 * a loop counter, `min`, `max`, `abs` and arithmetic on these.
 * An argument has the range of all values that callers pass, so callers are checked first.
 * A loop with no known bound is an error.
 */
import { ScriptError } from '../diagnostic.ts';
import type { Builtin } from '../gen/builtins.ts';
import type { OpName } from '../gen/isa.ts';
import { MAX_LIST } from '../gen/limits.ts';
import type { BinaryOp, Expr, ParamDecl, Stmt } from '../syntax-tree.ts';
import type { ExprInfo, FnInfo, Local } from './checked.ts';
import * as range from './interval.ts';
import { childExprs, stmtBlocks, stmtExprs } from './walk.ts';

export class Bounds {
  readonly #params: ParamDecl[];
  readonly #info: Map<Expr, ExprInfo>;
  readonly #declared: Map<Stmt, Local>;
  /** the longest track the answers hold for */
  readonly #longest: number;
  /** the longest list of booleans: one of `ctx.length` steps, or a literal */
  readonly #bools: number;
  readonly #ranges = new Map<Local, range.Interval>();
  readonly #turns = new Map<Stmt, number>();
  readonly #capacity = new Map<Expr, number>();

  constructor(params: ParamDecl[], info: Map<Expr, ExprInfo>, declared: Map<Stmt, Local>, longest: number) {
    this.#params = params;
    this.#info = info;
    this.#declared = declared;
    this.#longest = longest;
    this.#bools = longest;
    for (const [e, { ty }] of info) {
      if (e.kind === 'list' && ty === 'bools') this.#bools = Math.max(this.#bools, e.items.length);
    }
  }

  /** The turns of every `for` and the capacity of every list. `callersFirst` comes from the call graph. */
  of(callersFirst: FnInfo[]): { loopMax: Map<Stmt, number>; capacity: Map<Expr, number> } {
    for (const fn of callersFirst) fn.decl.body.forEach((s) => this.#statement(s));
    return { loopMax: this.#turns, capacity: this.#capacity };
  }

  #statement(s: Stmt): void {
    stmtExprs(s).forEach((e) => this.#visit(e));
    const local = this.#declared.get(s);
    if (s.kind === 'let' && local && !local.assigned) this.#ranges.set(local, this.#eval(s.init));
    if (s.kind === 'for') this.#loop(s, local!);
    stmtBlocks(s).forEach((b) => b.forEach((inner) => this.#statement(inner)));
  }

  #loop(s: Stmt & { kind: 'for' }, counter: Local): void {
    const from = this.#eval(s.from);
    const to = this.#eval(s.to);
    const unbounded = from.lo === null ? s.from : to.hi === null ? s.to : null;
    if (unbounded) {
      throw new ScriptError(
        'loop-bound',
        'this loop has no known maximum: bound it by a number, a param, ctx.length, a len() or min(x, N)',
        unbounded,
      );
    }
    this.#turns.set(s, Math.max(0, to.hi! - from.lo!));
    this.#ranges.set(counter, { lo: from.lo, hi: to.hi! - 1 });
  }

  /** Handles the parts of `e`, then `e`. */
  #visit(e: Expr): void {
    childExprs(e).forEach((c) => this.#visit(c));
    this.#recordCapacity(e);
    this.#passRanges(e);
  }

  /** The most items of the list that `e` makes. */
  #recordCapacity(e: Expr): void {
    if (e.kind === 'list') this.#capacity.set(e, e.items.length);
    const ref = this.#info.get(e)?.ref;
    if (e.kind !== 'call') return;
    if (ref?.k === 'builtin' && ref.b.op === 'NEWI') {
      // a run refuses a list of more than MAX_LIST
      const n = this.#eval(e.args[0]!).hi ?? MAX_LIST;
      this.#capacity.set(e, Math.max(0, Math.min(n, MAX_LIST)));
    } else if (ref?.k === 'builtin' && ref.b.op === 'HIGHEST') {
      // as long as the list it picks from
      this.#capacity.set(e, this.#bools);
    } else if (ref?.k === 'builtin' && ref.b.op === 'COPY') {
      this.#capacity.set(e, ref.b.owner === 'bools' ? this.#bools : MAX_LIST);
    }
  }

  /** Adds the ranges of the arguments to those of the called function's arguments. */
  #passRanges(e: Expr): void {
    const ref = this.#info.get(e)?.ref;
    if (e.kind !== 'call' || ref?.k !== 'fn') return;
    ref.fn.args.forEach((arg, i) => {
      const passed = this.#eval(e.args[i]!);
      const before = this.#ranges.get(arg);
      this.#ranges.set(arg, before ? range.hull(before, passed) : passed);
    });
  }

  #eval(e: Expr): range.Interval {
    switch (e.kind) {
      case 'num':
        return range.interval(e.value, e.value);
      case 'un':
        return e.op === '-' ? range.negate(this.#eval(e.arg)) : range.UNKNOWN;
      case 'bin':
        return this.#binary(e);
      case 'cond':
        return range.hull(this.#eval(e.yes), this.#eval(e.no));
      case 'name':
      case 'member':
      case 'call':
        return this.#resolved(e);
      case 'bool':
      case 'index':
      case 'list':
        return range.UNKNOWN;
    }
  }

  #binary(e: Expr & { kind: 'bin' }): range.Interval {
    const rules: Partial<Record<BinaryOp, typeof range.add>> = {
      '+': range.add,
      '-': range.sub,
      '*': range.mul,
      '/': range.div,
      '%': range.mod,
    };
    const rule = rules[e.op];
    return rule ? rule(this.#eval(e.lhs), this.#eval(e.rhs)) : range.UNKNOWN;
  }

  #resolved(e: Expr): range.Interval {
    const ref = this.#info.get(e)?.ref;
    if (ref?.k === 'local') return ref.local.assigned ? range.UNKNOWN : (this.#ranges.get(ref.local) ?? range.UNKNOWN);
    if (ref?.k === 'param') {
      const p = this.#params[ref.index]!;
      return range.interval(p.min, p.max === 'length' ? this.#longest : p.max);
    }
    if (ref?.k !== 'builtin') return range.UNKNOWN;
    return this.#builtin(ref.b, e.kind === 'call' ? e.args : []);
  }

  #builtin(b: Builtin, args: Expr[]): range.Interval {
    const arg = (i: number) => this.#eval(args[i]!);
    const rules: Partial<Record<OpName, () => range.Interval>> = {
      CTXLEN: () => range.interval(1, this.#longest),
      // any pass or track number: no upper bound
      CTXPASS: () => ({ lo: 0, hi: null }),
      CTXTRACK: () => ({ lo: 0, hi: null }),
      LEN: () => range.interval(0, b.owner === 'bools' ? this.#bools : MAX_LIST),
      RNGINT: () => {
        const n = arg(0).hi;
        return { lo: 0, hi: n === null ? null : Math.max(0, n - 1) };
      },
      MIN: () => range.min(arg(0), arg(1)),
      MAX: () => range.max(arg(0), arg(1)),
      ABS: () => range.abs(arg(0)),
    };
    return rules[b.op]?.() ?? range.UNKNOWN;
  }
}
