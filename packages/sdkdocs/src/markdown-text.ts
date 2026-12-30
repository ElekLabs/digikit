import type { Root, RootContent } from 'mdast';
import remarkParse from 'remark-parse';
import remarkStringify from 'remark-stringify';
import { unified } from 'unified';

const parser = unified().use(remarkParse);
const printer = unified().use(remarkStringify, { bullet: '-', fences: true, emphasis: '_', rule: '-' });

/** Reads Markdown (a comment's description) into its block nodes. */
export function parseBlocks(markdown: string): RootContent[] {
  return parser.parse(markdown).children;
}

/** Writes a tree as Markdown; the library escapes what needs it. */
export function printMarkdown(children: RootContent[]): string {
  const root: Root = { type: 'root', children };
  return printer.stringify(root);
}
