import type { Parser } from 'web-tree-sitter';

/** The paths of the `#include <...>` lines of a C source, from its parse tree. */
export function includesOf(parser: Parser, source: string): string[] {
  const tree = parser.parse(source);
  if (!tree) throw new Error('the parser returned no tree');
  try {
    return tree.rootNode.descendantsOfType('preproc_include').flatMap((n) => {
      const path = n.childForFieldName('path');
      return path?.type === 'system_lib_string' ? [path.text.slice(1, -1)] : [];
    });
  } finally {
    tree.delete();
  }
}
