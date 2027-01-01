import * as ohm from 'ohm-js';
import { ScriptError, type Span } from './diagnostic.ts';
import { GRAMMAR } from './gen/grammar.ts';
import type { AssignOp, BinaryOp, Expr, FnDecl, ParamDecl, Program, Stmt } from './syntax-tree.ts';

const grammar = ohm.grammar(GRAMMAR);
const semantics = grammar.createSemantics();

const sp = (n: ohm.Node): Span => ({ start: n.source.startIdx, end: n.source.endIdx });
const text = (n: ohm.Node) => n.sourceString;
/** The tree that the action of a child node built. */
const tree = <T>(n: ohm.Node) => (n as ohm.Node & { tree(): T }).tree();
const list = <T>(n: ohm.Node) => n.asIteration().children.map((c: ohm.Node) => tree<T>(c));
const unquoted = (n: ohm.Node) => text(n).slice(1, -1);
/** The child of an optional part, or null. */
const optional = <T>(n: ohm.Node) => (n.children.length ? tree<T>(n.children[0]!) : null);

function binary(this: ohm.Node, lhs: ohm.Node, op: ohm.Node, rhs: ohm.Node): Expr {
  return { ...sp(this), kind: 'bin', op: text(op) as BinaryOp, lhs: tree(lhs), rhs: tree(rhs) };
}

// A rule with one child and no action passes its child's tree through (Ohm's default).
semantics.addOperation<unknown>('tree', {
  Program(items) {
    const params: ParamDecl[] = [];
    const fns: FnDecl[] = [];
    for (const item of items.children) {
      const decl = tree<ParamDecl | FnDecl>(item);
      if ('min' in decl) params.push(decl);
      else fns.push(decl);
    }
    return { params, fns } satisfies Program;
  },
  Param_number(_k, name, range, _eq, def, _semi) {
    const [min, max] = tree<[number, ParamDecl['max']]>(range);
    return { ...sp(this), name: text(name), min, max, def: +text(def) } satisfies ParamDecl;
  },
  Param_choice(_k, name, list_, _eq, def, _semi) {
    const choices = tree<string[]>(list_);
    const place = choices.indexOf(unquoted(def));
    return { ...sp(this), name: text(name), min: 0, max: choices.length - 1, def: place, choices } satisfies ParamDecl;
  },
  ParamChoices(_c, _open, items, _close) {
    return items.asIteration().children.map(unquoted);
  },
  ParamRange(min, _dots, max) {
    return [+text(min), text(max) === 'length' ? 'length' : +text(max)];
  },
  Fn(_k, name, args, result, block) {
    return {
      ...sp(this),
      name: text(name),
      nameSpan: sp(name),
      args: tree<FnDecl['args']>(args),
      ret: optional<string>(result),
      body: tree<Stmt[]>(block),
    } satisfies FnDecl;
  },
  Args(_open, args, _close) {
    return list<FnDecl['args'][number]>(args);
  },
  Arg(name, _c, type) {
    return { ...sp(this), name: text(name), type: text(type) };
  },
  Result(_arrow, type) {
    return text(type);
  },
  Block(_l, stmts, _r) {
    return stmts.children.map((s: ohm.Node) => tree<Stmt>(s));
  },
  Let(_k, name, note, _eq, init, _semi) {
    const type = optional<string>(note);
    return { ...sp(this), kind: 'let', name: text(name), type, init: tree<Expr>(init) } satisfies Stmt;
  },
  TypeNote(_colon, type) {
    return text(type);
  },
  Assign(target, op, value, _s) {
    const assign = text(op) as AssignOp;
    return { ...sp(this), kind: 'assign', target: tree(target), op: assign, value: tree(value) } satisfies Stmt;
  },
  If(_k, test, yes, _else, no) {
    // `else if` is one statement, `else { }` a block
    const other = optional<Stmt | Stmt[]>(no);
    const otherwise = other === null || Array.isArray(other) ? other : [other];
    return { ...sp(this), kind: 'if', test: tree(test), yes: tree(yes), no: otherwise } satisfies Stmt;
  },
  For(_k, name, _in, range, body) {
    const [from, to] = tree<[Expr, Expr]>(range);
    return { ...sp(this), kind: 'for', name: text(name), from, to, body: tree(body) } satisfies Stmt;
  },
  Range(from, _dots, to) {
    return [tree(from), tree(to)];
  },
  Return(_k, value, _s) {
    return { ...sp(this), kind: 'return', value: optional<Expr>(value) } satisfies Stmt;
  },
  ExprStmt(e, _s) {
    return { ...sp(this), kind: 'expr', expr: tree(e) } satisfies Stmt;
  },
  Ternary_cond(test, _q, yes, _c, no) {
    return { ...sp(this), kind: 'cond', test: tree(test), yes: tree(yes), no: tree(no) } satisfies Expr;
  },
  Or_or: binary,
  And_and: binary,
  Eq_bin: binary,
  Rel_bin: binary,
  Add_bin: binary,
  Mul_bin: binary,
  Unary_un(op, arg) {
    return { ...sp(this), kind: 'un', op: text(op) as '!' | '-', arg: tree(arg) } satisfies Expr;
  },
  Postfix_call(callee, _l, args, _r) {
    return { ...sp(this), kind: 'call', callee: tree(callee), args: list<Expr>(args) } satisfies Expr;
  },
  Postfix_member(obj, _d, name) {
    return { ...sp(this), kind: 'member', obj: tree(obj), name: text(name) } satisfies Expr;
  },
  Postfix_index(obj, _l, index, _r) {
    return { ...sp(this), kind: 'index', obj: tree(obj), index: tree(index) } satisfies Expr;
  },
  Primary_list(_l, items, _r) {
    return { ...sp(this), kind: 'list', items: list<Expr>(items) } satisfies Expr;
  },
  Primary_paren(_l, e, _r) {
    return tree<Expr>(e);
  },
  Primary_num(n) {
    return { ...sp(this), kind: 'num', value: +text(n) } satisfies Expr;
  },
  Primary_bool(b) {
    return { ...sp(this), kind: 'bool', value: text(b) === 'true' } satisfies Expr;
  },
  Primary_name(n) {
    return { ...sp(this), kind: 'name', name: text(n) } satisfies Expr;
  },
});

/** Parses text to a tree. Throws a ScriptError with our own message at the farthest place reached. */
export function parse(source: string): Program {
  const match = grammar.match(source);
  if (match.failed()) {
    throw syntaxError(source, match.getRightmostFailurePosition(), match.getExpectedText());
  }
  return tree<Program>(semantics(match) as unknown as ohm.Node);
}

/** A short message for a failed parse. Ohm's expected tokens only select the hint. */
function syntaxError(source: string, at: number, expected: string): ScriptError {
  const span: Span = { start: at, end: Math.min(at + 1, source.length) };
  const rest = source.slice(at);
  if (rest.startsWith('"') || rest.startsWith("'")) {
    return new ScriptError('quoted-text', 'quoted text is only for the choices of a param', span);
  }
  if (/^while\b/.test(rest)) {
    const word = { start: at, end: at + 'while'.length };
    return new ScriptError('syntax', "'while' is not in the language: use 'for' over a range", word);
  }
  if (at >= source.length) return new ScriptError('syntax', "the script ends too early: a '}' or ';' is missing", span);
  const word = /^(?:\w+|.)/.exec(rest)![0];
  const hint = expected.includes('";"') ? " (is a ';' missing?)" : '';
  return new ScriptError('syntax', `unexpected '${word}'${hint}`, { start: at, end: at + word.length });
}
