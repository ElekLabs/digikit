/** Every expression a list of statements evaluates, in source order, with the statements' own nesting. */
import type { Expr, Stmt } from '../syntax-tree.ts';

export function childExprs(e: Expr): Expr[] {
  switch (e.kind) {
    case 'num':
    case 'bool':
    case 'name':
      return [];
    case 'un':
      return [e.arg];
    case 'bin':
      return [e.lhs, e.rhs];
    case 'cond':
      return [e.test, e.yes, e.no];
    case 'call':
      return [e.callee, ...e.args];
    case 'member':
      return [e.obj];
    case 'index':
      return [e.obj, e.index];
    case 'list':
      return e.items;
  }
}

export function stmtExprs(s: Stmt): Expr[] {
  switch (s.kind) {
    case 'let':
      return [s.init];
    case 'assign':
      return [s.target, s.value];
    case 'if':
      return [s.test];
    case 'for':
      return [s.from, s.to];
    case 'return':
      return s.value ? [s.value] : [];
    case 'expr':
      return [s.expr];
  }
}

export function stmtBlocks(s: Stmt): Stmt[][] {
  if (s.kind === 'if') return s.no ? [s.yes, s.no] : [s.yes];
  return s.kind === 'for' ? [s.body] : [];
}
