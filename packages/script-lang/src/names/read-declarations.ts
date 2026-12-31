/** Reads each `param` and `fn` of a script separately, so that an error in one does not hide the others. */
import { ScriptError } from '../diagnostic.ts';
import { parse } from '../parser.ts';
import type { FnDecl, ParamDecl, Program } from '../syntax-tree.ts';

export interface Declaration {
  /** the offset of its first word */
  start: number;
  /** its code up to the next declaration */
  text: string;
}

export function splitDeclarations(code: string): Declaration[] {
  // a word in a quoted name starts nothing
  const starts = [...code.matchAll(/"[^"\n]*"|\b(?:param|fn)\b/g)]
    .filter((m) => !m[0].startsWith('"'))
    .map((m) => m.index);
  return starts.map((start, i) => ({ start, text: code.slice(start, starts[i + 1]) }));
}

/** Returns undefined when `text` does not parse. */
export function parsed(text: string): Program | undefined {
  try {
    return parse(text);
  } catch (error) {
    if (error instanceof ScriptError || error instanceof RangeError) return undefined;
    throw error;
  }
}

/** A function with a body that does not parse keeps its name and arguments. */
export function declarationsIn(parts: readonly Declaration[]): Program {
  const params: ParamDecl[] = [];
  const fns: FnDecl[] = [];
  for (const { text } of parts) {
    const header = /^fn\s+\w+\s*\([^)]*\)(?:\s*->\s*\w+)?/.exec(text);
    const program = parsed(text) ?? (header ? parsed(`${header[0]} {}`) : undefined);
    params.push(...(program?.params ?? []));
    fns.push(...(program?.fns ?? []));
  }
  return { params, fns };
}
