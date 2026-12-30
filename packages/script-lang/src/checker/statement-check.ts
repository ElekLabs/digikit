/** Checks the statements of one function: declarations, assignments and returns. */
import { ScriptError } from '../diagnostic.ts';
import type { Stmt } from '../syntax-tree.ts';
import type { FnInfo, Local } from './checked.ts';
import { typeNamed } from './declarations.ts';
import type { ExpressionCheck } from './expression-check.ts';
import type { Scope } from './scope.ts';

export class StatementCheck {
  readonly #fn: FnInfo;
  readonly #scope: Scope;
  readonly #expr: ExpressionCheck;
  readonly #declared: Map<Stmt, Local>;

  constructor(fn: FnInfo, scope: Scope, expr: ExpressionCheck, declared: Map<Stmt, Local>) {
    this.#fn = fn;
    this.#scope = scope;
    this.#expr = expr;
    this.#declared = declared;
  }

  block(stmts: Stmt[]): void {
    this.#scope.block(() => stmts.forEach((s) => this.#statement(s)));
  }

  #statement(s: Stmt): void {
    switch (s.kind) {
      case 'let': {
        const ty = this.#expr.check(s.init).ty;
        if (ty === 'void') throw new ScriptError('type', 'this call returns nothing', s.init);
        if (s.type !== null && typeNamed(s.type, s) !== ty) {
          throw new ScriptError('type', `expected ${s.type}, found ${ty}`, s.init);
        }
        this.#declared.set(s, this.#scope.declare(s.name, ty, true, 1, s));
        return;
      }
      case 'assign':
        this.#assign(s);
        return;
      case 'if':
        this.#expr.want(s.test, 'bool');
        this.block(s.yes);
        if (s.no) this.block(s.no);
        return;
      case 'for':
        this.#expr.want(s.from, 'int');
        this.#expr.want(s.to, 'int');
        this.#scope.block(() => {
          // the counter and its limit
          this.#declared.set(s, this.#scope.declare(s.name, 'int', false, 2, s));
          s.body.forEach((b) => this.#statement(b));
        });
        return;
      case 'return':
        if (this.#fn.ret === 'void') {
          if (s.value) throw new ScriptError('type', `'${this.#fn.decl.name}' returns nothing`, s.value);
          return;
        }
        if (!s.value) throw new ScriptError('type', `'${this.#fn.decl.name}' must return ${this.#fn.ret}`, s);
        this.#expr.want(s.value, this.#fn.ret);
        return;
      case 'expr':
        this.#expr.check(s.expr);
        return;
    }
  }

  #assign(s: Stmt & { kind: 'assign' }): void {
    const target = s.target;
    if (target.kind === 'name') {
      const { ty, ref } = this.#expr.check(target);
      if (ref?.k !== 'local') throw new ScriptError('assign', `'${target.name}' is not a variable`, target);
      if (!ref.local.mutable) throw new ScriptError('assign', `'${target.name}' cannot be assigned`, target);
      if (s.op !== '=' && ty !== 'int') throw new ScriptError('type', `'${s.op}' needs an int`, target);
      ref.local.assigned = true;
      this.#expr.want(s.value, ty);
    } else if (target.kind === 'index') {
      const element = this.#expr.check(target).ty;
      if (s.op !== '=' && element !== 'int') throw new ScriptError('type', `'${s.op}' needs an int`, target);
      this.#expr.want(s.value, element);
    } else {
      throw new ScriptError('assign', 'only a variable or a list element can be assigned', target);
    }
  }
}

/** Whether every path through `stmts` returns. A loop can run zero times, so its `return` does not count. */
export function alwaysReturns(stmts: Stmt[]): boolean {
  return stmts.some(
    (s) => s.kind === 'return' || (s.kind === 'if' && s.no !== null && alwaysReturns(s.yes) && alwaysReturns(s.no)),
  );
}
