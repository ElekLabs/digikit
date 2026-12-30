/** The names that an editor can offer at a place in a script, also when the script does not compile. */
import { Declarations, typeNamed } from '../checker/declarations.ts';
import { ExpressionCheck } from '../checker/expression-check.ts';
import { Scope } from '../checker/scope.ts';
import { ScriptError } from '../diagnostic.ts';
import type { Expr, FnDecl, ParamDecl, Program, Stmt } from '../syntax-tree.ts';
import type { Ty } from '../ty.ts';
import { expressionBefore } from './expression-before.ts';
import { declarationsIn, parsed, splitDeclarations, type Declaration } from './read-declarations.ts';
import { withoutBrokenStatements } from './without-broken-statements.ts';
import { withoutComments } from './without-comments.ts';

export interface FunctionName {
  name: string;
  args: readonly { name: string; type: string }[];
  /** the result type as the script writes it */
  ret: string | null;
}

export interface VariableName {
  name: string;
  /** null when the type is not known */
  type: Ty | null;
}

export interface Names {
  params: ParamDecl[];
  functions: FunctionName[];
  /** the arguments and variables that the place can use */
  variables: VariableName[];
  /** the type before the `.`; null when it is not known; undefined when there is no `.` */
  beforeDot: Ty | null | undefined;
  /** true when the place is inside a function body */
  inBody: boolean;
}

/** A call with this name marks the place in the parsed function. */
const CURSOR = 'dkPlaceHere';

export function namesAt(source: string, at: number): Names {
  const code = withoutComments(source);
  const parts = splitDeclarations(code);
  const declared = declarationsIn(parts);
  const word = at - /\w*$/.exec(code.slice(0, at))![0].length;
  const dotted = /\.\s*$/.exec(code.slice(0, word));
  const dotText = dotted ? expressionBefore(code, dotted.index) : undefined;
  const part = parts.findLast((p) => p.start < at);
  const seen = part && insideFunction(part, at - part.start, declared, dotText);
  return {
    params: declared.params,
    functions: declared.fns.map(({ name, args, ret }) => ({ name, args, ret })),
    variables: seen?.variables ?? [],
    beforeDot: dotText === undefined ? undefined : (seen?.beforeDot ?? null),
    inBody: seen !== undefined,
  };
}

/** Leaves out each declaration that the checker does not accept. */
function validDeclarations(program: Program): Declarations {
  const good: Program = { params: [], fns: [] };
  let declarations = new Declarations(good);
  const add = (more: Program) => {
    try {
      declarations = new Declarations(more);
      Object.assign(good, more);
    } catch (error) {
      if (!(error instanceof ScriptError)) throw error;
    }
  };
  for (const p of program.params) add({ ...good, params: [...good.params, p] });
  for (const f of program.fns) add({ ...good, fns: [...good.fns, f] });
  return declarations;
}

/** Parses the function up to the place, with its braces closed. Returns undefined when the place is not in a function body. */
function functionUpTo(text: string, at: number, dotText: string | undefined): FnDecl | undefined {
  const head = text.slice(0, at);
  const complete = head.slice(0, Math.max(head.lastIndexOf(';'), head.lastIndexOf('{'), head.lastIndexOf('}')) + 1);
  const open = complete.split('{').length - complete.split('}').length;
  if (open < 1) return undefined;
  const marker = `${CURSOR}(${dotText ?? ''});`;
  const closed = `${withoutBrokenStatements(complete)}${marker}${'}'.repeat(open)}`;
  // the text before the `.` can be wrong itself
  return parsed(closed)?.fns[0] ?? parsed(closed.replace(marker, `${CURSOR}();`))?.fns[0];
}

function insideFunction(part: Declaration, at: number, declared: Program, dotText: string | undefined) {
  const fn = functionUpTo(part.text, at, dotText);
  if (!fn) return undefined;
  const declarations = validDeclarations(declared);
  const args = fn.args.flatMap((a, slot) => {
    const type = orNull(() => typeNamed(a.type, a));
    return type ? [{ name: a.name, ty: type, slot, mutable: true, assigned: false }] : [];
  });
  const scope = new Scope(args);
  const expr = new ExpressionCheck(declarations, scope, new Map());
  const typeOf = (e: Expr) => orNull(() => expr.check(e).ty);
  const found: { variables: VariableName[]; beforeDot: Ty | null } = { variables: [], beforeDot: null };

  const declare = (name: string, ty: Ty | null, s: Stmt) => orNull(() => scope.declare(name, ty ?? 'void', true, 1, s));
  const walk = (stmts: Stmt[]): boolean => scope.block(() => stmts.some((s) => statement(s)));
  const statement = (s: Stmt): boolean => {
    switch (s.kind) {
      case 'let':
        declare(s.name, typeOf(s.init) ?? orNull(() => typeNamed(s.type ?? '', s)), s);
        return false;
      case 'if':
        return walk(s.yes) || (s.no !== null && walk(s.no));
      case 'for':
        return scope.block(() => {
          declare(s.name, 'int', s);
          return s.body.some(statement);
        });
      case 'expr': {
        const call = s.expr;
        if (call.kind !== 'call' || call.callee.kind !== 'name' || call.callee.name !== CURSOR) return false;
        found.variables = scope.visible().map(({ name, ty }) => ({ name, type: ty === 'void' ? null : ty }));
        found.beforeDot = call.args[0] ? typeOf(call.args[0]) : null;
        return true;
      }
      case 'assign':
      case 'return':
        return false;
    }
  };
  walk(fn.body);
  return found;
}

/** Returns null when the script has an error there. */
function orNull<T>(read: () => T): T | null {
  try {
    return read();
  } catch (error) {
    if (error instanceof ScriptError) return null;
    throw error;
  }
}
