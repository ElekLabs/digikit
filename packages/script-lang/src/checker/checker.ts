/**
 * Resolves the names of a tree to slots and checks types, calls, recursion, writes to the inputs and loop bounds. Throws a ScriptError at
 * the first fault.
 */
import { ScriptError } from '../diagnostic.ts';
import { MAX_LIST } from '../gen/limits.ts';
import type { Expr, Program, Stmt } from '../syntax-tree.ts';
import { Bounds } from './bounds.ts';
import { callersFirst } from './call-graph.ts';
import type { Checked, ExprInfo, Local } from './checked.ts';
import { Declarations } from './declarations.ts';
import { ExpressionCheck } from './expression-check.ts';
import { ReadOnly } from './read-only.ts';
import { Scope } from './scope.ts';
import { alwaysReturns, StatementCheck } from './statement-check.ts';

/** `longest` is the longest track the loop maxima and list capacities are to hold for. */
export function check(program: Program, longest: number = MAX_LIST): Checked {
  const declarations = new Declarations(program);
  const entry = declarations.entry();
  const fns = declarations.functions();
  const info = new Map<Expr, ExprInfo>();
  const declared = new Map<Stmt, Local>();

  for (const fn of fns) {
    const scope = new Scope(fn.args);
    const expr = new ExpressionCheck(declarations, scope, info);
    new StatementCheck(fn, scope, expr, declared).block(fn.decl.body);
    if (fn.ret !== 'void' && !alwaysReturns(fn.decl.body)) {
      throw new ScriptError(
        'missing-return',
        `'${fn.decl.name}' does not return ${fn.ret} on every path`,
        fn.decl.nameSpan,
      );
    }
  }

  const order = callersFirst(fns, info);
  new ReadOnly(info, declared).check(order.toReversed());
  const bounds = new Bounds(program.params, info, declared, longest).of(order);
  return { program, fns, entry, info, declared, ...bounds };
}
