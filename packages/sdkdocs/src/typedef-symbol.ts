import type { Callable } from './callable.ts';
import type { DocComment } from './doc-comment.ts';

/** A typedef that is not a struct or enum definition: `aliasOf` is the source text of the aliased type, `callable` is set for a function type. */
export interface TypedefSymbol {
  kind: 'typedef';
  name: string;
  aliasOf: string;
  callable: Callable | undefined;
  doc: DocComment | undefined;
  line: number;
}
