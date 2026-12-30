// The one reader of the module contract in TypeScript: the folder sdk/decl/ (one TOML file per concern) to tables. The
// runtime interface (runtime-interface.ts), the service surfaces (service-surface.ts), the release tooling and the tests
// read their parts of it through this file; none of them lists the folder itself.
//
// The files hold disjoint tables, so the contract is their deep merge: tables merge, arrays append in path order. The one
// order that matters is the import table (the runtime's own tables are generated in it; modules bind by name): the `[[import]]` entries of
// imports/<provider>.toml are put in the order of `imports/order.toml`, then those it does not list by name, as the
// patchkit loader does (packages/dkdecl/src/import_order.rs).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'smol-toml';

export type Table = Record<string, unknown>;

export const isTable = (v: unknown): v is Table => typeof v === 'object' && v !== null && !Array.isArray(v);
export const tables = (v: unknown): Table[] => (Array.isArray(v) ? v.filter(isTable) : []);

/** The folder of the contract, relative to the repository root. */
export const DECL = 'sdk/decl';
/** The file (relative to the folder) that lists the recorded part of the import order. */
export const IMPORT_ORDER = 'imports/order.toml';

/** The files of the folder by path relative to it, or the text of one whole document (a test's contract). */
export type SdkSource = string | Readonly<Record<string, string>>;

function merge(into: Table, from: Table, where: string): void {
  for (const [key, value] of Object.entries(from)) {
    const have = into[key];
    if (have === undefined) into[key] = value;
    else if (Array.isArray(have) && Array.isArray(value)) have.push(...value);
    else if (isTable(have) && isTable(value)) merge(have, value, `${where}.${key}`);
    else throw new Error(`${DECL}: ${where}.${key} is declared in two files`);
  }
}

/** The contract of the folder's files (or of one document's text). */
export function readSdk(source: SdkSource): Table {
  if (typeof source === 'string') return parse(source);
  const out: Table = {};
  const imports: Table[] = [];
  for (const path of Object.keys(source).toSorted()) {
    if (path === IMPORT_ORDER) continue;
    const doc = parse(source[path]!) as Table;
    imports.push(...tables(doc.import));
    delete doc.import;
    merge(out, doc, path);
  }
  const order = (parse(source[IMPORT_ORDER] ?? 'order = []') as { order: string[] }).order;
  const listed = new Set(order);
  // Plain code-unit order, as Rust sorts the names.
  const rest = imports.map((i) => String(i.name)).filter((name) => !listed.has(name));
  const at = new Map([...order, ...rest.toSorted()].map((name, i) => [name, i]));
  out.import = imports.toSorted((a, b) => at.get(String(a.name))! - at.get(String(b.name))!);
  return out;
}

/** The files of `<root>/sdk/decl`, by path relative to it. */
export function readDeclFiles(root: string): Record<string, string> {
  const files: Record<string, string> = {};
  const walk = (dir: string, rel: string): void => {
    for (const e of readdirSync(join(dir), { withFileTypes: true })) {
      const path = rel === '' ? e.name : `${rel}/${e.name}`;
      if (e.isDirectory()) walk(join(dir, e.name), path);
      else if (e.name.endsWith('.toml')) files[path] = readFileSync(join(dir, e.name), 'utf8');
    }
  };
  walk(join(root, DECL), '');
  return files;
}

/** The contract of `<root>/sdk/decl`. */
export const readSdkDir = (root: string): Table => readSdk(readDeclFiles(root));

/** The `[[import]]` tables the service provides (`provided = true`). */
export const providedImports = (sdk: Table, service: string): Table[] =>
  tables(sdk.import).filter((i) => i.provided === true && i.service === service);

/** Whether `<root>` holds the folder (a fixture tree of a test may not). */
export const hasDecl = (root: string): boolean => existsSync(join(root, DECL, 'imports'));

/** One provider's file: its path relative to the root, its text and its `[[import]]` entries. */
export interface ImportFile {
  file: string;
  text: string;
  imports: Table[];
}

/** The provider files of the imports that hold `[[import]]` entries, in file name order (for the table order see `readSdk`). */
export function importFiles(root: string): ImportFile[] {
  const dir = join(root, DECL, 'imports');
  return readdirSync(dir)
    .filter((n) => n.endsWith('.toml') && n !== 'order.toml')
    .toSorted()
    .map((n) => {
      const text = readFileSync(join(dir, n), 'utf8');
      return { file: `${DECL}/imports/${n}`, text, imports: tables((parse(text) as Table).import) };
    })
    .filter((f) => f.imports.length > 0);
}

/** Every `[[import]]` of the contract, provider file by provider file. */
export const readImports = (root: string): Table[] => importFiles(root).flatMap((f) => f.imports);
