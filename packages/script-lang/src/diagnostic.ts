/** The kind of a problem, so callers need not parse the message. `turns` and `memory` are warnings. */
export type DiagnosticKind =
  | 'syntax'
  | 'quoted-text'
  | 'unknown-name'
  | 'duplicate'
  | 'type'
  | 'arguments'
  | 'assign'
  | 'missing-return'
  | 'param'
  | 'entry'
  | 'recursion'
  | 'loop-bound'
  | 'read-only'
  | 'limit'
  | 'turns'
  | 'memory';

export interface Span {
  start: number;
  end: number;
}

export interface Diagnostic extends Span {
  severity: 'error' | 'warning';
  kind: DiagnosticKind;
  message: string;
  /** 1-based */
  line: number;
  column: number;
}

/** The error that a compile stage throws: the problem and its place in the source. */
export class ScriptError extends Error {
  readonly kind: DiagnosticKind;
  readonly span: Span;

  constructor(kind: DiagnosticKind, message: string, span: Span) {
    super(message);
    this.kind = kind;
    this.span = { start: span.start, end: span.end };
  }
}

export function diagnosticAt(
  source: string,
  severity: Diagnostic['severity'],
  kind: DiagnosticKind,
  message: string,
  { start, end }: Span,
): Diagnostic {
  const before = source.slice(0, start).split('\n');
  return { severity, kind, message, start, end, line: before.length, column: before.at(-1)!.length + 1 };
}
