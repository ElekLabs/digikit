/** Source in, a bytecode file or diagnostics out. */
import { check } from './checker/checker.ts';
import { diagnosticAt, ScriptError, type Diagnostic } from './diagnostic.ts';
import { emit } from './emitter/emitter.ts';
import { writeFile } from './file-writer.ts';
import { MAX_BYTES, MAX_LIST } from './gen/limits.ts';
import { parse } from './parser.ts';
import { runLimits } from './run-limits.ts';
import type { ParamDecl, Program } from './syntax-tree.ts';
import { worstCase } from './worst-case.ts';

export type CompileResult =
  | { ok: true; bytes: Uint8Array; params: readonly ParamDecl[]; cost: number; diagnostics: Diagnostic[] }
  | { ok: false; diagnostics: Diagnostic[] };

export interface CompileOptions {
  /** warn when a run could execute more instructions than this; the caller knows the hardware, the compiler does not */
  costBudget?: number;
}

/** The program of `tree` with the maxima that hold on tracks of at most `length` steps, and its worst case on them. */
function built(tree: Program, length: number) {
  const checked = check(tree, length);
  const program = emit(checked);
  return { checked, program, worst: worstCase(program, length) };
}

/** The diagnostic of what a stage threw. The stages recurse into the script, so one nested too deeply fills the JavaScript stack. */
function refusal(source: string, error: unknown): Diagnostic {
  if (error instanceof ScriptError) return diagnosticAt(source, 'error', error.kind, error.message, error.span);
  if (error instanceof RangeError) {
    return diagnosticAt(source, 'error', 'limit', 'this script is nested too deeply', { start: 0, end: 0 });
  }
  throw error;
}

export function compile(source: string, options: CompileOptions = {}): CompileResult {
  try {
    const tree = parse(source);
    const { checked, program, worst } = built(tree, MAX_LIST);
    const at = checked.entry.decl.nameSpan;
    const warnings = runLimits((length) => built(tree, length).worst, at);
    const bytes = writeFile(program);
    if (bytes.length > MAX_BYTES) {
      const message = `the compiled script has ${bytes.length} bytes; a script has at most ${MAX_BYTES}`;
      throw new ScriptError('limit', message, { start: 0, end: 0 });
    }
    const cost = worst.instructions;
    if (options.costBudget !== undefined && cost > options.costBudget) {
      const message = `a run can take ${cost} instructions, over the budget of ${options.costBudget}`;
      warnings.push({ kind: 'cost', message });
    }
    const diagnostics = warnings.map((w) => diagnosticAt(source, 'warning', w.kind, w.message, at));
    return { ok: true, bytes, params: tree.params, cost, diagnostics };
  } catch (error) {
    return { ok: false, diagnostics: [refusal(source, error)] };
  }
}
