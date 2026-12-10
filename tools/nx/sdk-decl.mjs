// The declaration folder of the module contract, sdk/decl/, read for JavaScript tools: the one reader of the folder in this language.
// A tool asks for the concern it needs (the runtime version, the imports); nothing here merges the folder into one document.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';

export const DECL = 'sdk/decl';

/** A file of the folder, parsed: `readDecl(root, 'version.toml')`, `readDecl(root, 'machine.toml')`. */
export function readDecl(root, file) {
  return parse(readFileSync(join(root, DECL, file), 'utf8'));
}

/** Whether `root` has the folder (a tree of a test may not). */
export const hasDecl = (root) => existsSync(join(root, DECL, 'imports'));

/**
 * The provider files of the imports: `[{ file, text, imports }]` for each `imports/<provider>.toml` that holds `[[import]]` entries, in file name order
 * (`file` is relative to the root). The table order of the imports is `imports/order.toml`; a tool that needs only the set of imports does not read it.
 */
export function importFiles(root) {
  const dir = join(root, DECL, 'imports');
  return readdirSync(dir)
    .filter((n) => n.endsWith('.toml') && n !== 'order.toml')
    .sort()
    .map((n) => {
      const text = readFileSync(join(dir, n), 'utf8');
      return { file: `${DECL}/imports/${n}`, text, imports: parse(text).import ?? [] };
    })
    .filter((f) => f.imports.length > 0);
}

/** Every `[[import]]` of the contract (the order of the files, not the table). */
export const readImports = (root) => importFiles(root).flatMap((f) => f.imports);
