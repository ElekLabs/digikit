/** A checked tree to instructions, one function at a time. */
import type { Checked, FnInfo } from '../checker/checked.ts';
import type { Compiled, CompiledFn } from './compiled.ts';
import { ExpressionEmitter } from './expression-emitter.ts';
import { Constants, FunctionCode } from './function-code.ts';
import { StatementEmitter } from './statement-emitter.ts';

export function emit(checked: Checked): Compiled {
  const constants = new Constants();
  const emitFn = (fn: FnInfo): CompiledFn => {
    const code = new FunctionCode(constants, fn.args.length, fn.decl);
    const expr = new ExpressionEmitter(checked, code);
    new StatementEmitter(checked, code, expr).block(fn.decl.body);
    // a function that returns nothing may end without a `return`; one that returns a value never gets here
    code.op(fn.ret === 'void' ? 'RETV' : 'HALT');
    return code.finish(fn.args.length);
  };
  return {
    params: checked.program.params.map((p) => ({ name: p.name, min: p.min, max: p.max, def: p.def })),
    fns: checked.fns.map(emitFn),
    consts: constants.values,
    entry: checked.entry.index,
  };
}
