// The import order of sdk/decl against the merge-base with origin/main (packages/runtime-abi/src/import-order.ts): the optional
// imports are positional, and `imports/order.toml` only grows at its end, until RESIDENT_MAJOR changes. `lint` runs it.
//
//   node tools/nx/import-order.mjs
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { orderRefusals, readImportOrder, RESIDENT_TABLE } from '../../packages/runtime-abi/src/import-order.ts';
import { DECL, readDeclFiles } from '../../packages/runtime-abi/src/sdk-decl.ts';
import { gitSource } from './file-at-ref.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const base = execFileSync('git', ['merge-base', 'HEAD', 'origin/main'], { cwd: root, encoding: 'utf8' }).trim();
const at = gitSource(root, base);
const was = Object.fromEntries(
  at
    .files(DECL)
    .filter((f) => f.endsWith('.toml'))
    .map((f) => [f.slice(DECL.length + 1), at.read(f)]),
);
const refused = orderRefusals(
  readImportOrder(was, at.read(RESIDENT_TABLE)),
  readImportOrder(readDeclFiles(root), readFileSync(join(root, RESIDENT_TABLE), 'utf8')),
);
if (refused.length) {
  console.error(`import-order: ${refused.join('\n')}`);
  process.exit(1);
}
console.log('import-order: the order of the merge base holds');
