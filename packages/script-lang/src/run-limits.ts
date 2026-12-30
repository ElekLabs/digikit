/**
 * Compares a script's worst case with the limits of a run.
 * Too deep calls or too many registers are errors, as the source alone decides them.
 * Loop turns and list memory depend on the run, so they give a warning with the shortest track.
 */
import { ScriptError, type DiagnosticKind, type Span } from './diagnostic.ts';
import { ARENA_WORDS, BUDGET, CALL_DEPTH, MAX_LIST, STACK_WORDS } from './gen/limits.ts';
import type { WorstCase } from './worst-case.ts';

export interface Warning {
  kind: DiagnosticKind;
  message: string;
}

/** `worstAt` gives the worst case up to that many steps. It never falls when the length grows. */
export function runLimits(worstAt: (length: number) => WorstCase, at: Span): Warning[] {
  const longest = worstAt(MAX_LIST);
  if (longest.depth > CALL_DEPTH) {
    const message = `calls go ${longest.depth} deep; a run allows ${CALL_DEPTH}`;
    throw new ScriptError('limit', message, at);
  }
  if (longest.registers > STACK_WORDS) {
    const message = `the functions that call each other need ${longest.registers} registers; a run has ${STACK_WORDS}`;
    throw new ScriptError('limit', message, at);
  }

  const warnings: Warning[] = [];
  const warn = (kind: DiagnosticKind, use: 'turns' | 'lists', limit: number, what: string) => {
    if (longest[use] <= limit) return;
    // the shortest track that can pass the limit
    let [low, high] = [1, MAX_LIST];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (worstAt(middle)[use] > limit) high = middle;
      else low = middle + 1;
    }
    const where = low === 1 ? 'on a track of any length' : `on a track of ${low} steps or more`;
    const message = `${where}, a run can ${what} (up to ${longest[use]} at ${MAX_LIST} steps): it then stops with no result, and the pass in force stays`;
    warnings.push({ kind, message });
  };
  warn('turns', 'turns', BUDGET, `take more than ${BUDGET} loop turns and calls`);
  warn('memory', 'lists', ARENA_WORDS, `need more than ${ARENA_WORDS} words of lists`);
  return warnings;
}
