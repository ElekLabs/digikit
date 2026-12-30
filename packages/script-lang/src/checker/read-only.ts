/**
 * The lists a script cannot change: `ctx.previous` and `ctx.trigs`, the inputs of a run. Every list expression has origins, the inputs
 * and arguments it may be. A variable has the origins of everything it is ever given, wherever that is in the function. Functions are
 * taken callees first, so a caller knows which arguments the called function writes to and which lists it may return. Writing where an
 * origin is an input is an error.
 */
import { ScriptError } from '../diagnostic.ts';
import type { Expr, Stmt } from '../syntax-tree.ts';
import type { ExprInfo, FnInfo, Local } from './checked.ts';
import { childExprs, stmtBlocks, stmtExprs } from './walk.ts';

/** An input of the run, or the place of an argument of the function. */
type Origin = 'ctx.previous' | 'ctx.trigs' | number;

interface Summary {
  /** the arguments whose list the function may change */
  writes: Set<number>;
  returns: Set<Origin>;
}

const INPUTS = { PREV: 'ctx.previous', TRIGS: 'ctx.trigs' } as const;

export class ReadOnly {
  readonly #info: Map<Expr, ExprInfo>;
  readonly #declared: Map<Stmt, Local>;
  readonly #summaries = new Map<FnInfo, Summary>();
  /** of the function being checked */
  #locals = new Map<Local, Set<Origin>>();

  constructor(info: Map<Expr, ExprInfo>, declared: Map<Stmt, Local>) {
    this.#info = info;
    this.#declared = declared;
  }

  check(calleesFirst: FnInfo[]): void {
    for (const fn of calleesFirst) this.#function(fn);
  }

  #function(fn: FnInfo): void {
    const summary: Summary = { writes: new Set(), returns: new Set() };
    this.#summaries.set(fn, summary);
    this.#locals = new Map(fn.args.map((a, i) => [a, new Set<Origin>([i])]));
    // a variable may be given a list later in the source than where it is read: repeat until nothing is added
    while (this.#gather(fn.decl.body, summary));
    this.#writes(fn.decl.body, summary);
  }

  /** Adds what the variables and the result may be; whether anything was new. */
  #gather(stmts: Stmt[], summary: Summary): boolean {
    let grew = false;
    const add = (to: Set<Origin>, from: Set<Origin>) => {
      for (const origin of from) {
        grew ||= !to.has(origin);
        to.add(origin);
      }
    };
    const statement = (s: Stmt) => {
      if (s.kind === 'let') add(this.#local(this.#declared.get(s)!), this.#origins(s.init));
      if (s.kind === 'assign' && s.target.kind === 'name') {
        const ref = this.#info.get(s.target)!.ref!;
        if (ref.k === 'local') add(this.#local(ref.local), this.#origins(s.value));
      }
      if (s.kind === 'return' && s.value) add(summary.returns, this.#origins(s.value));
      stmtBlocks(s).forEach((b) => b.forEach(statement));
    };
    stmts.forEach(statement);
    return grew;
  }

  #writes(stmts: Stmt[], summary: Summary): void {
    const write = (list: Expr, at: Expr, by: string) => {
      for (const origin of this.#origins(list)) {
        if (typeof origin === 'number') summary.writes.add(origin);
        else
          throw new ScriptError(
            'read-only',
            `${by}${origin} cannot be changed: make a copy in a new variable (let own = ${origin}.copy())`,
            at,
          );
      }
    };
    const expr = (e: Expr) => {
      childExprs(e).forEach(expr);
      const ref = this.#info.get(e)?.ref;
      if (e.kind !== 'call' || ref?.k !== 'fn') return;
      for (const i of this.#summaries.get(ref.fn)!.writes) {
        write(e.args[i]!, e.args[i]!, `'${ref.fn.decl.name}' changes its argument '${ref.fn.args[i]!.name}', and `);
      }
    };
    const statement = (s: Stmt) => {
      stmtExprs(s).forEach(expr);
      if (s.kind === 'assign' && s.target.kind === 'index') write(s.target.obj, s.target, '');
      stmtBlocks(s).forEach((b) => b.forEach(statement));
    };
    stmts.forEach(statement);
  }

  #local(local: Local): Set<Origin> {
    let origins = this.#locals.get(local);
    if (!origins) this.#locals.set(local, (origins = new Set()));
    return origins;
  }

  #origins(e: Expr): Set<Origin> {
    if (e.kind === 'cond') return new Set([...this.#origins(e.yes), ...this.#origins(e.no)]);
    const ref = this.#info.get(e)?.ref;
    if (ref?.k === 'local') return this.#local(ref.local);
    if (ref?.k === 'builtin' && (ref.b.op === 'PREV' || ref.b.op === 'TRIGS')) return new Set([INPUTS[ref.b.op]]);
    if (e.kind !== 'call' || ref?.k !== 'fn') return new Set();
    const returned = [...this.#summaries.get(ref.fn)!.returns];
    return new Set(returned.flatMap((o) => (typeof o === 'number' ? [...this.#origins(e.args[o]!)] : [o])));
  }
}
