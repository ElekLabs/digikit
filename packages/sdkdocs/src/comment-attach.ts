import type { Node } from 'web-tree-sitter';
import { parseDocComment } from './doc-comment-parse.ts';
import type { DocComment } from './doc-comment.ts';

export interface Attached {
  node: Node;
  doc: DocComment | undefined;
}

/**
 * Pairs the declarations among `siblings` with their comments. A comment on the line right before a declaration is its
 * doc; a comment that starts on the row where the previous declaration ends is that declaration's trailing doc.
 * Any other comment is dropped, as is every comment before a node that is not a declaration (`keep` false).
 */
export function attachComments(siblings: readonly Node[], keep: (node: Node) => boolean): Attached[] {
  const out: Attached[] = [];
  let pending: Node | undefined;
  let last: Attached | undefined;
  for (const node of siblings) {
    if (node.type === 'comment') {
      if (last && node.startPosition.row === last.node.endPosition.row) {
        // A trailing comment belongs to the declaration it follows; if that one already has a doc it is dropped.
        last.doc ??= parseDocComment(node.text);
        pending = undefined;
      } else {
        pending = node;
      }
      continue;
    }
    if (!keep(node)) {
      pending = undefined;
      last = undefined;
      continue;
    }
    const adjacent = pending && node.startPosition.row - pending.endPosition.row <= 1;
    last = { node, doc: adjacent && pending ? parseDocComment(pending.text) : undefined };
    pending = undefined;
    out.push(last);
  }
  return out;
}
