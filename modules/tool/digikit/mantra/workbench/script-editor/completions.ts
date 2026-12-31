/** The completions at a place in a script. */
import { BUILTINS, KEYWORDS, TYPE_NAMES, namesAt, type Builtin, type Names } from '@digi/script-lang';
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

export interface Completion {
  label: string;
  kind: 'keyword' | 'type' | 'function' | 'property' | 'variable';
  /** the name with its arguments and result */
  detail?: string;
  help?: string;
}

export interface Completions {
  /** the start of the word that a completion replaces */
  from: number;
  options: Completion[];
}

/** These words start a declaration. `while` is reserved but not in the language. */
const ITEM_WORDS = ['param', 'fn'];
const UNUSED_WORDS = ['while'];

const builtin = (b: Builtin): Completion => ({
  label: b.name,
  kind: b.field ? 'property' : 'function',
  detail: builtinSignature(b),
  help: b.help,
});
const word = (kind: 'keyword' | 'type') => (label: string): Completion => ({ label, kind });

function inBody(names: Names): Completion[] {
  return [
    ...names.variables.map((v): Completion => ({ label: v.name, kind: 'variable', detail: variableSignature(v), help: VARIABLE_HELP })),
    ...names.params.map((p): Completion => ({ label: p.name, kind: 'variable', detail: paramSignature(p), help: PARAM_HELP })),
    ...names.functions
      .filter((f) => f.name !== 'generate')
      .map((f): Completion => ({ label: f.name, kind: 'function', detail: functionSignature(f), help: FUNCTION_HELP })),
    ...BUILTINS.filter((b) => b.owner === '').map(builtin),
    ...KEYWORDS.filter((k) => !ITEM_WORDS.includes(k) && !UNUSED_WORDS.includes(k)).map(word('keyword')),
  ];
}

/**
 * Returns null when there is nothing to offer. Without a request from the user (`asked`), there must be a typed word or a `.`.
 */
export function completionsAt(source: string, at: number, asked: boolean): Completions | null {
  const line = source.slice(source.lastIndexOf('\n', at - 1) + 1, at);
  if (line.includes('//')) return null;
  const typed = /\w*$/.exec(line)![0];
  const before = line.slice(0, line.length - typed.length);
  // a number, or the new name of a declaration
  if (/^\d/.test(typed) || /\b(?:let|for|fn|param)\s+$/.test(before)) return null;
  // after the name of a param, a range or a choice
  if (/^\s*param\s+\w+\s+$/.test(before)) return { from: at - typed.length, options: [{ label: 'choice', kind: 'keyword', detail: CHOICE_SIGNATURE, help: CHOICE_HELP }] };
  const dotted = /(?<!\.)\.\s*$/.test(before);
  if (!asked && typed === '' && !dotted) return null;
  const from = at - typed.length;
  if (/(?:->|[(,]\s*\w+\s*:|\blet\s+\w+\s*:)\s*$/.test(before)) return { from, options: TYPE_NAMES.map(word('type')) };
  const names = namesAt(source, at);
  if (names.beforeDot !== undefined) {
    return { from, options: BUILTINS.filter((b) => b.owner === names.beforeDot).map(builtin) };
  }
  return { from, options: names.inBody ? inBody(names) : ITEM_WORDS.map(word('keyword')) };
}
