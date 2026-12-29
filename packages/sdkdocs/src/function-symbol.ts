import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';

export interface FunctionSymbol {
  kind: 'function';
  name: string;
  signature: string;
  callable: Callable;
  /** The signature as a code block shows it (`format-signature.ts`). */
  block: string;
  doc: DocComment | undefined;
  line: number;
}
