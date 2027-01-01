/** The tree that the parser gives the checker. Each node has its place in the source. */
import type { Span } from './diagnostic.ts';

export type Expr =
  | (Span & { kind: 'num'; value: number })
  | (Span & { kind: 'bool'; value: boolean })
  | (Span & { kind: 'name'; name: string })
  | (Span & { kind: 'un'; op: '!' | '-'; arg: Expr })
  | (Span & { kind: 'bin'; op: BinaryOp; lhs: Expr; rhs: Expr })
  | (Span & { kind: 'cond'; test: Expr; yes: Expr; no: Expr })
  | (Span & { kind: 'call'; callee: Expr; args: Expr[] })
  | (Span & { kind: 'member'; obj: Expr; name: string })
  | (Span & { kind: 'index'; obj: Expr; index: Expr })
  | (Span & { kind: 'list'; items: Expr[] });

export type BinaryOp = '||' | '&&' | '==' | '!=' | '<' | '<=' | '>' | '>=' | '+' | '-' | '*' | '/' | '%';
export type AssignOp = '=' | '+=' | '-=' | '*=';

export type Stmt =
  | (Span & { kind: 'let'; name: string; type: string | null; init: Expr })
  | (Span & { kind: 'assign'; target: Expr; op: AssignOp; value: Expr })
  | (Span & { kind: 'if'; test: Expr; yes: Stmt[]; no: Stmt[] | null })
  | (Span & { kind: 'for'; name: string; from: Expr; to: Expr; body: Stmt[] })
  | (Span & { kind: 'return'; value: Expr | null })
  | (Span & { kind: 'expr'; expr: Expr });

export interface ParamDecl extends Span {
  name: string;
  min: number;
  /** `'length'`: the largest value is the length of the track */
  max: number | 'length';
  def: number;
  /** of a choice param: the value is the place in the list */
  choices?: readonly string[];
}

export interface FnDecl extends Span {
  name: string;
  /** the place of the name, for errors about the whole function */
  nameSpan: Span;
  args: (Span & { name: string; type: string })[];
  ret: string | null;
  body: Stmt[];
}

export interface Program {
  params: ParamDecl[];
  fns: FnDecl[];
}
