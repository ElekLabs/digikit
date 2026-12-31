/** The top-level names: params, function signatures and the entry. */
import { ScriptError, type Span } from '../diagnostic.ts';
import { BUILTINS } from '../gen/builtins.ts';
import { MAX_CHOICES, MAX_CHOICE_BYTES, MAX_LIST, MAX_PARAMS, MAX_PARAM_NAME_BYTES } from '../gen/limits.ts';
import type { ParamDecl, Program } from '../syntax-tree.ts';
import { TYPE_NAMES, type Ty } from '../ty.ts';
import type { FnInfo, Local } from './checked.ts';

const MAX_PARAM_VALUE = 32767;
const MAX_FUNCTIONS = 255;

export class Declarations {
  readonly #params = new Map<string, number>();
  readonly #fns = new Map<string, FnInfo>();

  constructor(program: Program) {
    program.params.forEach((p, i) => this.#addParam(p, i));
    for (const d of program.fns) {
      if (this.#fns.has(d.name))
        throw new ScriptError('duplicate', `function '${d.name}' is declared twice`, d.nameSpan);
      if (this.#params.has(d.name) || BUILTINS.some((b) => b.owner === '' && b.name === d.name)) {
        throw new ScriptError('duplicate', `'${d.name}' is already taken`, d.nameSpan);
      }
      const args: Local[] = d.args.map((a, i) => {
        if (d.args.findIndex((o) => o.name === a.name) !== i) {
          throw new ScriptError('duplicate', `argument '${a.name}' is declared twice`, a);
        }
        const ty = typeNamed(a.type, a);
        return { name: a.name, ty, slot: i, mutable: ty === 'int' || ty === 'bool', assigned: false };
      });
      const ret: Ty = d.ret === null ? 'void' : typeNamed(d.ret, d);
      this.#fns.set(d.name, { decl: d, index: this.#fns.size, args, ret });
    }
    if (this.#fns.size > MAX_FUNCTIONS) {
      throw new ScriptError('limit', `more than ${MAX_FUNCTIONS} functions`, program.fns[MAX_FUNCTIONS]!.nameSpan);
    }
  }

  #addParam(p: ParamDecl, index: number) {
    const fail = (kind: 'param' | 'duplicate' | 'limit', message: string) => new ScriptError(kind, message, p);
    if (index >= MAX_PARAMS) throw fail('limit', `a script has at most ${MAX_PARAMS} params`);
    if (byteLength(p.name) > MAX_PARAM_NAME_BYTES) {
      throw fail('limit', `a param name has at most ${MAX_PARAM_NAME_BYTES} bytes`);
    }
    if (this.#params.has(p.name)) throw fail('duplicate', `param '${p.name}' is declared twice`);
    if (p.choices) this.#checkChoices(p, p.choices);
    // a track has 1 to MAX_LIST steps, so only these minima fit every track
    if (p.max === 'length' && p.min > 1) {
      throw fail('param', `param '${p.name}': with MAX 'length', MIN is 0 or 1`);
    }
    const max = p.max === 'length' ? MAX_LIST : p.max;
    if (p.min > max || p.def < p.min || p.def > max) {
      throw fail('param', `param '${p.name}': write MIN..MAX = DEFAULT with MIN <= DEFAULT <= MAX`);
    }
    if (max > MAX_PARAM_VALUE) throw fail('limit', `param '${p.name}': a bound is at most ${MAX_PARAM_VALUE}`);
    this.#params.set(p.name, index);
  }

  #checkChoices(p: ParamDecl, choices: readonly string[]) {
    const fail = (kind: 'param' | 'limit', message: string) =>
      new ScriptError(kind, `param '${p.name}': ${message}`, p);
    if (choices.length < 2 || choices.length > MAX_CHOICES)
      throw fail('limit', `a choice has 2 to ${MAX_CHOICES} names`);
    for (const [i, name] of choices.entries()) {
      if (name === '' || name.includes('\0') || byteLength(name) > MAX_CHOICE_BYTES) {
        throw fail('limit', `a choice has 1 to ${MAX_CHOICE_BYTES} bytes`);
      }
      if (choices.indexOf(name) !== i) throw fail('param', `"${name}" is a choice twice`);
    }
    if (p.def < 0) throw fail('param', 'the default is one of the choices');
  }

  param(name: string): number | undefined {
    return this.#params.get(name);
  }

  fn(name: string): FnInfo | undefined {
    return this.#fns.get(name);
  }

  functions(): FnInfo[] {
    return [...this.#fns.values()];
  }

  entry(): FnInfo {
    const entry = this.#fns.get('generate');
    if (!entry) throw new ScriptError('entry', "a script needs 'fn generate(ctx: ctx) -> bools'", { start: 0, end: 0 });
    if (entry.args.length !== 1 || entry.args[0]!.ty !== 'ctx' || entry.ret !== 'bools') {
      throw new ScriptError('entry', "'generate' must be 'fn generate(ctx: ctx) -> bools'", entry.decl.nameSpan);
    }
    return entry;
  }
}

const byteLength = (text: string) => new TextEncoder().encode(text).length;

export function typeNamed(name: string, at: Span): Ty {
  const found = TYPE_NAMES.find((t) => t === name);
  if (!found) throw new ScriptError('type', `unknown type '${name}'`, at);
  return found;
}
