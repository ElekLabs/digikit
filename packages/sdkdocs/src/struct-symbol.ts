import type { DocComment } from './doc-comment.ts';
import type { MemberSymbol } from './member-symbol.ts';

export interface StructSymbol {
  kind: 'struct';
  name: string;
  members: MemberSymbol[];
  doc: DocComment | undefined;
  line: number;
}
