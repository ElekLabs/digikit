import type { DocComment } from './doc-comment.ts';

export interface EnumeratorSymbol {
  kind: 'enumerator';
  name: string;
  value: string | undefined;
  doc: DocComment | undefined;
  line: number;
}
