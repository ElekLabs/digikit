import { createRequire } from 'node:module';
import { Language, Parser } from 'web-tree-sitter';

/** A C parser on the tree-sitter-c grammar (WASM: no compiler or native build needed). */
export async function createCParser(): Promise<Parser> {
  await Parser.init();
  const grammar = createRequire(import.meta.url).resolve('tree-sitter-c/tree-sitter-c.wasm');
  const parser = new Parser();
  parser.setLanguage(await Language.load(grammar));
  return parser;
}
