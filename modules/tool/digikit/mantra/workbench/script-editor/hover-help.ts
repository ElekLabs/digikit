/** The help text for the name under the pointer. */
import { BUILTINS, namesAt } from '@digi/script-lang';
import {
  CHOICE_HELP,
  CHOICE_SIGNATURE,
  FUNCTION_HELP,
  PARAM_HELP,
  VARIABLE_HELP,
  builtinSignature,
  functionSignature,
  paramSignature,
  variableSignature,
} from './signature';

export interface HoverHelp {
  from: number;
  to: number;
  title: string;
  help: string;
}

export function helpAt(source: string, at: number): HoverHelp | null {
  const from = at - /\w*$/.exec(source.slice(0, at))![0].length;
  const to = at + /^\w*/.exec(source.slice(at))![0].length;
  const name = source.slice(from, to);
  const line = source.slice(source.lastIndexOf('\n', from - 1) + 1, from);
  if (!/^[a-zA-Z]/.test(name) || line.includes('//')) return null;
  const found = (title: string, help: string): HoverHelp => ({ from, to, title, help });
  if (name === 'choice' && /^\s*param\s+\w+\s+$/.test(line)) return found(CHOICE_SIGNATURE, CHOICE_HELP);
  const names = namesAt(source, to);
  if (names.beforeDot !== undefined) {
    const member = BUILTINS.find((b) => b.owner === names.beforeDot && b.name === name);
    return member ? found(builtinSignature(member), member.help) : null;
  }
  const variable = names.variables.find((v) => v.name === name);
  if (variable) return found(variableSignature(variable), VARIABLE_HELP);
  const param = names.params.find((p) => p.name === name);
  if (param) return found(paramSignature(param), PARAM_HELP);
  const fn = names.functions.find((f) => f.name === name);
  if (fn) return found(functionSignature(fn), FUNCTION_HELP);
  const free = BUILTINS.find((b) => b.owner === '' && b.name === name);
  return free ? found(builtinSignature(free), free.help) : null;
}
