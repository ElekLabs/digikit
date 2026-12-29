import type { DocComment } from './doc-comment.ts';
import type { Skipped } from './skipped.ts';
import type { DocSymbol } from './doc-symbol.ts';

/** One header: its path under the include root (`dk/platform/canvas.h`), the file comment and the symbols in source order. */
export interface HeaderDoc {
  path: string;
  /** The file comment's first sentence, without the `<path>:` lead. */
  summary: string;
  doc: DocComment | undefined;
  symbols: DocSymbol[];
  /** Syntax errors tree-sitter reported (macros it cannot read); the symbols around them may be missing. */
  parseErrors: number;
  /** What was left out of `symbols`. */
  skipped: Skipped;
  /** The SDK headers that the header's shared source (`sdk/src/<same path>.c`) includes; none without such a source. */
  sourceIncludes?: string[];
}
