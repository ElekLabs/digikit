import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';

/** A field of a struct. A function-pointer field has `callable`. */
export interface MemberSymbol {
  kind: 'member';
  name: string;
  signature: string;
  type: string;
  callable: Callable | undefined;
  doc: DocComment | undefined;
  line: number;
}
