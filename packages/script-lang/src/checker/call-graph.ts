/** Which function calls which. A script has no recursion, so the functions have an order with every caller before what it calls. */
import { ScriptError } from '../diagnostic.ts';
import type { Expr, Stmt } from '../syntax-tree.ts';
import type { ExprInfo, FnInfo } from './checked.ts';
import { childExprs, stmtBlocks, stmtExprs } from './walk.ts';

export function callersFirst(fns: FnInfo[], info: Map<Expr, ExprInfo>): FnInfo[] {
  const done: FnInfo[] = [];
  const state = new Map<FnInfo, 'open' | 'done'>();

  const visit = (fn: FnInfo) => {
    state.set(fn, 'open');
    for (const { callee, at } of callsOf(fn.decl.body, info)) {
      if (state.get(callee) === 'open') {
        const through = callee === fn ? 'itself' : `'${callee.decl.name}', which calls it`;
        throw new ScriptError('recursion', `'${fn.decl.name}' calls ${through}: functions cannot recurse`, at);
      }
      if (!state.has(callee)) visit(callee);
    }
    state.set(fn, 'done');
    done.push(fn);
  };
  for (const fn of fns) if (!state.has(fn)) visit(fn);
  return done.reverse();
}

function callsOf(stmts: Stmt[], info: Map<Expr, ExprInfo>): { callee: FnInfo; at: Expr }[] {
  const found: { callee: FnInfo; at: Expr }[] = [];
  const expr = (e: Expr) => {
    const ref = info.get(e)?.ref;
    if (e.kind === 'call' && ref?.k === 'fn') found.push({ callee: ref.fn, at: e });
    childExprs(e).forEach(expr);
  };
  const stmt = (s: Stmt) => {
    stmtExprs(s).forEach(expr);
    stmtBlocks(s).forEach((b) => b.forEach(stmt));
  };
  stmts.forEach(stmt);
  return found;
}
