import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';

export interface FunctionSymbol {
  kind: 'function';
  name: string;
  signature: string;
  callable: Callable;
  doc: DocComment | undefined;
  line: number;
}
