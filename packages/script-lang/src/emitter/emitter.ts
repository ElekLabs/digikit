/** Turns a checked tree into instructions, one function at a time. */
import type { Checked, FnInfo } from '../checker/checked.ts';
import { LENGTH_BOUND } from '../gen/isa.ts';
import type { Compiled, CompiledFn } from './compiled.ts';
import { ExpressionEmitter } from './expression-emitter.ts';
import { Constants, FunctionCode } from './function-code.ts';
import { StatementEmitter } from './statement-emitter.ts';

export function emit(checked: Checked, description = ''): Compiled {
  const constants = new Constants();
  const emitFn = (fn: FnInfo): CompiledFn => {
    const code = new FunctionCode(constants, fn.args.length, fn.decl);
    const expr = new ExpressionEmitter(checked, code);
    new StatementEmitter(checked, code, expr).block(fn.decl.body);
    // a void function can end without `return`; a function with a value always returns before
    code.op(fn.ret === 'void' ? 'RETV' : 'HALT');
    return code.finish();
  };
  return {
    description,
    params: checked.program.params.map((p) => ({
      name: p.name,
      min: p.min,
      max: p.max === 'length' ? LENGTH_BOUND : p.max,
      def: p.def,
      choices: p.choices,
    })),
    fns: checked.fns.map(emitFn),
    consts: constants.values,
    entry: checked.entry.index,
  };
}
