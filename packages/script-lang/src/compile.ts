/** Source in, a bytecode file or diagnostics out. */
import { check } from './checker/checker.ts';
import { descriptionOf } from './description.ts';
import { diagnosticAt, ScriptError, type Diagnostic } from './diagnostic.ts';
import { emit } from './emitter/emitter.ts';
import { writeFile } from './file-writer.ts';
import { OP_CODE, type OpName } from './gen/isa.ts';
import { MAX_BYTES, MAX_LIST } from './gen/limits.ts';
import { parse } from './parser.ts';
import { runLimits } from './run-limits.ts';
import type { ParamDecl, Program } from './syntax-tree.ts';
import { worstCase } from './worst-case.ts';

/** The run inputs that the script's instructions read, besides its params. */
export interface Reads {
  trigs: boolean;
  previous: boolean;
}

export type CompileResult =
  | {
      ok: true;
      bytes: Uint8Array;
      description: string;
      params: readonly ParamDecl[];
      reads: Reads;
      cost: number;
      diagnostics: Diagnostic[];
    }
  | { ok: false; diagnostics: Diagnostic[] };

/** Compiles `tree` for tracks of at most `length` steps, with its worst case on them. */
function compileAt(tree: Program, length: number, description = '') {
  const checked = check(tree, length);
  const program = emit(checked, description);
  return { checked, program, worst: worstCase(program, length) };
}

/** The diagnostic for an error from a compile stage. A deeply nested script fills the JavaScript stack. */
function errorDiagnostic(source: string, error: unknown): Diagnostic {
  if (error instanceof ScriptError) return diagnosticAt(source, 'error', error.kind, error.message, error.span);
  if (error instanceof RangeError) {
    return diagnosticAt(source, 'error', 'limit', 'this script is nested too deeply', { start: 0, end: 0 });
  }
  throw error;
}

export function compile(source: string): CompileResult {
  try {
    const tree = parse(source);
    const description = descriptionOf(source);
    const { checked, program, worst } = compileAt(tree, MAX_LIST, description);
    const at = checked.entry.decl.nameSpan;
    const warnings = runLimits((length) => compileAt(tree, length).worst, at);
    const bytes = writeFile(program);
    if (bytes.length > MAX_BYTES) {
      const message = `the compiled script has ${bytes.length} bytes; a script has at most ${MAX_BYTES}`;
      throw new ScriptError('limit', message, { start: 0, end: 0 });
    }
    const cost = worst.instructions;
    const diagnostics = warnings.map((w) => diagnosticAt(source, 'warning', w.kind, w.message, at));
    const uses = (op: OpName) => program.fns.some((f) => f.code.some((word) => word >>> 24 === OP_CODE[op]));
    const reads = { trigs: uses('TRIGS'), previous: uses('PREV') };
    return { ok: true, bytes, description, params: tree.params, reads, cost, diagnostics };
  } catch (error) {
    return { ok: false, diagnostics: [errorDiagnostic(source, error)] };
  }
}
