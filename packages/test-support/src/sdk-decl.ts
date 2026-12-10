import fs from 'node:fs';
import path from 'node:path';
import { parse } from 'smol-toml';

/**
 * The declaration folder of the module contract, `sdk/decl/`, read for TypeScript tests: the one reader of the folder in this language. A caller names the
 * concern it needs; nothing here merges the folder into one document, so a test's recorded reads name the files it uses.
 */

const DECL = 'sdk/decl';

/** One `[[import]]` of the contract, as far as the tests read it. */
export interface SdkImport {
  name: string;
  service?: string;
  since?: string;
  provided?: boolean;
}

/** A file of the folder, parsed (`readSdkFile(root, 'version.toml')`, `'log.toml'`, `'machine.toml'`). */
export function readSdkFile<T>(root: string, file: string): T {
  return parse(fs.readFileSync(path.join(root, DECL, file), 'utf8')) as T;
}

/** `[runtime] version` of the contract: "major.minor.patch". */
export const sdkRuntimeVersion = (root: string): string =>
  readSdkFile<{ runtime: { version: string } }>(root, 'version.toml').runtime.version;

/** Every `[[import]]` of the contract, provider file by provider file (not the table order, which only `imports/order.toml` holds). */
export function sdkImports(root: string): SdkImport[] {
  const dir = path.join(root, DECL, 'imports');
  return fs
    .readdirSync(dir)
    .filter((n) => n.endsWith('.toml') && n !== 'order.toml')
    .sort()
    .flatMap((n) => (parse(fs.readFileSync(path.join(dir, n), 'utf8')) as { import?: SdkImport[] }).import ?? []);
}
