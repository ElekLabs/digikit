/** What the checker learned about a program, for the emitter and the worst case of a run. */
import type { Builtin } from '../gen/builtins.ts';
import type { Expr, FnDecl, Program, Stmt } from '../syntax-tree.ts';
import type { Ty } from '../ty.ts';

/** A local variable, an argument or a loop counter; `slot` is its register in the frame. */
export interface Local {
  name: string;
  ty: Ty;
  slot: number;
  /** a loop counter and an argument of list type can be read but not given a new value */
  mutable: boolean;
  /** given a new value somewhere after its `let` or call, so its value has no known range */
  assigned: boolean;
}

export interface FnInfo {
  decl: FnDecl;
  index: number;
  args: Local[];
  ret: Ty;
}

export type Ref =
  | { k: 'local'; local: Local }
  | { k: 'param'; index: number }
  | { k: 'fn'; fn: FnInfo }
  | { k: 'builtin'; b: Builtin; recv: Expr | null };

export interface ExprInfo {
  ty: Ty;
  ref?: Ref;
}

export interface Checked {
  program: Program;
  fns: FnInfo[];
  entry: FnInfo;
  info: Map<Expr, ExprInfo>;
  /** the local each `let` or `for` declares */
  declared: Map<Stmt, Local>;
  /** the most turns each `for` can make */
  loopMax: Map<Stmt, number>;
  /** the most items each expression that makes a list of its own can hold */
  capacity: Map<Expr, number>;
}
