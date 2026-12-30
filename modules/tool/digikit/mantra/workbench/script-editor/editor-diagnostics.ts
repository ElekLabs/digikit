import type { Diagnostic } from '@digi/script-lang';
import { capitalFirst } from './capital-first';

export interface EditorDiagnostic {
  /** the underlined range */
  from: number;
  to: number;
  severity: 'error' | 'warning';
  message: string;
  line: number;
  column: number;
}

/** Makes each range at least one character long, so that the underline shows. */
export function editorDiagnostics(diagnostics: readonly Diagnostic[], length: number): EditorDiagnostic[] {
  return diagnostics.map(({ start, end, severity, message, line, column }) => {
    let from = Math.min(start, length);
    let to = Math.min(Math.max(end, from), length);
    if (from === to) {
      if (from < length) to++;
      else from = Math.max(0, from - 1);
    }
    return { from, to, severity, message: capitalFirst(message), line, column };
  });
}
