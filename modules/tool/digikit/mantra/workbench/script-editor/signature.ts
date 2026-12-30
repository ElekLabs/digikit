import { type Builtin, type FunctionName, type ParamDecl, type VariableName } from '@digi/script-lang';

/** The text that completion and hover help show for each kind of name. */
export function builtinSignature(b: Builtin): string {
  const owner = b.owner === '' ? '' : `${b.owner}.`;
  const args = b.field ? ': ' : `(${b.args.join(', ')})${b.result === 'void' ? '' : ' -> '}`;
  return `${owner}${b.name}${args}${b.result === 'void' ? '' : b.result}`;
}

export function paramSignature(p: ParamDecl): string {
  return `param ${p.name} ${p.min}..${p.max} = ${p.def}`;
}

export function functionSignature(f: FunctionName): string {
  const args = f.args.map((a) => `${a.name}: ${a.type}`).join(', ');
  return `fn ${f.name}(${args})${f.ret === null ? '' : ` -> ${f.ret}`}`;
}

export function variableSignature(v: VariableName): string {
  return v.type === null ? v.name : `${v.name}: ${v.type}`;
}

export const PARAM_HELP = 'A setting of this script. The preview has a slider for it.';
export const FUNCTION_HELP = 'A function of this script.';
export const VARIABLE_HELP = 'A variable of this script.';
