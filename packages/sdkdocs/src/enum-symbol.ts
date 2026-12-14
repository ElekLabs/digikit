import type { DocComment } from './doc-comment.ts';
import type { EnumeratorSymbol } from './enumerator-symbol.ts';

export interface EnumSymbol {
  kind: 'enum';
  name: string;
  members: EnumeratorSymbol[];
  doc: DocComment | undefined;
  line: number;
}
