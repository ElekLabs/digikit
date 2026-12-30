/** The type of an expression and what its names resolve to. */
import { ScriptError } from '../diagnostic.ts';
import { BUILTINS, type Builtin } from '../gen/builtins.ts';
import { MAX_LIST } from '../gen/limits.ts';
import type { Expr } from '../syntax-tree.ts';
import type { Ty } from '../ty.ts';
import type { ExprInfo, Ref } from './checked.ts';
import type { Declarations } from './declarations.ts';
import type { Scope } from './scope.ts';

const MAX_LITERAL = 2147483647;

const builtinOf = (owner: Ty | '', name: string) => BUILTINS.find((b) => b.owner === owner && b.name === name);

export class ExpressionCheck {
  readonly #decls: Declarations;
  readonly #scope: Scope;
  readonly #info: Map<Expr, ExprInfo>;

  constructor(decls: Declarations, scope: Scope, info: Map<Expr, ExprInfo>) {
    this.#decls = decls;
    this.#scope = scope;
    this.#info = info;
  }

  check(e: Expr): ExprInfo {
    const result = this.#check(e);
    this.#info.set(e, result);
    return result;
  }

  want(e: Expr, ty: Ty): void {
    const got = this.check(e).ty;
    if (got !== ty) throw new ScriptError('type', `expected ${ty}, found ${got}`, e);
  }

  /** The element type of `list[i]`. */
  element(e: Expr & { kind: 'index' }): Ty {
    const list = this.check(e.obj).ty;
    if (list !== 'bools' && list !== 'ints') throw new ScriptError('type', `expected a list, found ${list}`, e.obj);
    this.want(e.index, 'int');
    const ty: Ty = list === 'bools' ? 'bool' : 'int';
    this.#info.set(e, { ty });
    return ty;
  }

  #check(e: Expr): ExprInfo {
    switch (e.kind) {
      case 'num':
        if (e.value > MAX_LITERAL) throw new ScriptError('limit', 'number too large', e);
        return { ty: 'int' };
      case 'bool':
        return { ty: 'bool' };
      case 'name':
        return this.#name(e);
      case 'un':
        this.want(e.arg, e.op === '!' ? 'bool' : 'int');
        return { ty: e.op === '!' ? 'bool' : 'int' };
      case 'bin':
        return this.#binary(e);
      case 'cond': {
        this.want(e.test, 'bool');
        const ty = this.check(e.yes).ty;
        if (ty === 'void') throw new ScriptError('type', 'this call returns nothing', e.yes);
        this.want(e.no, ty);
        return { ty };
      }
      case 'index':
        return { ty: this.element(e) };
      case 'list':
        return this.#list(e);
      case 'member': {
        const owner = this.check(e.obj).ty;
        const b = builtinOf(owner, e.name);
        if (!b) throw new ScriptError('unknown-name', `${owner} has no member '${e.name}'`, e);
        if (!b.field) throw new ScriptError('arguments', `'${e.name}' is a method: call it with ()`, e);
        return { ty: b.result, ref: { k: 'builtin', b, recv: e.obj } };
      }
      case 'call':
        return this.#call(e);
    }
  }

  #list(e: Expr & { kind: 'list' }): ExprInfo {
    const [first] = e.items;
    if (!first) throw new ScriptError('type', 'an empty list has no type: write ints(n) or ctx.none()', e);
    if (e.items.length > MAX_LIST) {
      throw new ScriptError('limit', `a list has at most ${MAX_LIST} elements`, e);
    }
    const element = this.check(first).ty;
    if (element !== 'int' && element !== 'bool') {
      throw new ScriptError('type', `a list holds int or bool, not ${element}`, first);
    }
    e.items.slice(1).forEach((item) => this.want(item, element));
    return { ty: element === 'int' ? 'ints' : 'bools' };
  }

  #name(e: Expr & { kind: 'name' }): ExprInfo {
    const local = this.#scope.lookup(e.name);
    if (local) return { ty: local.ty, ref: { k: 'local', local } };
    const param = this.#decls.param(e.name);
    if (param !== undefined) return { ty: 'int', ref: { k: 'param', index: param } };
    if (this.#decls.fn(e.name) || builtinOf('', e.name)) {
      throw new ScriptError('type', `'${e.name}' is a function: call it with ()`, e);
    }
    throw new ScriptError('unknown-name', `unknown name '${e.name}'`, e);
  }

  #binary(e: Expr & { kind: 'bin' }): ExprInfo {
    if (e.op === '&&' || e.op === '||') {
      this.want(e.lhs, 'bool');
      this.want(e.rhs, 'bool');
      return { ty: 'bool' };
    }
    const lhs = this.check(e.lhs).ty;
    if (e.op === '==' || e.op === '!=') {
      if (lhs !== 'int' && lhs !== 'bool') throw new ScriptError('type', `cannot compare ${lhs}`, e.lhs);
      this.want(e.rhs, lhs);
      return { ty: 'bool' };
    }
    if (lhs !== 'int') throw new ScriptError('type', `expected int, found ${lhs}`, e.lhs);
    this.want(e.rhs, 'int');
    return { ty: e.op.startsWith('<') || e.op.startsWith('>') ? 'bool' : 'int' };
  }

  #call(e: Expr & { kind: 'call' }): ExprInfo {
    const { params, ret, ref, name } = this.#callee(e.callee);
    if (e.args.length !== params.length) {
      const plural = params.length === 1 ? '' : 's';
      throw new ScriptError(
        'arguments',
        `'${name}' takes ${params.length} argument${plural}, found ${e.args.length}`,
        e,
      );
    }
    e.args.forEach((a, i) => this.want(a, params[i]!));
    return { ty: ret, ref };
  }

  #callee(callee: Expr): { name: string; params: readonly Ty[]; ret: Ty; ref: Ref } {
    const builtin = (b: Builtin, recv: Expr | null) => ({
      name: b.name,
      params: b.args,
      ret: b.result,
      ref: { k: 'builtin', b, recv } as const,
    });
    if (callee.kind === 'name') {
      if (this.#scope.lookup(callee.name)) {
        throw new ScriptError('type', `'${callee.name}' is a variable, not a function`, callee);
      }
      const fn = this.#decls.fn(callee.name);
      if (fn) return { name: callee.name, params: fn.args.map((a) => a.ty), ret: fn.ret, ref: { k: 'fn', fn } };
      const b = builtinOf('', callee.name);
      if (b) return builtin(b, null);
      throw new ScriptError('unknown-name', `unknown function '${callee.name}'`, callee);
    }
    if (callee.kind === 'member') {
      const owner = this.check(callee.obj).ty;
      const b = builtinOf(owner, callee.name);
      if (!b || b.field) throw new ScriptError('unknown-name', `${owner} has no method '${callee.name}'`, callee);
      return builtin(b, callee.obj);
    }
    throw new ScriptError('type', 'only a function or a method can be called', callee);
  }
}
