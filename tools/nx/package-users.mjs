// The always loaded part against the rule of packages/runtime-abi/src/package-users.ts: each import that the system package serves has
// users of more than one kind among modules/ and services/ (or the menu, or the package's own C), or an exception in
// config/package-users.toml. `lint` runs it.
//
//   node tools/nx/package-users.mjs [--list]
//
// A user is a module or service whose sources name the import, directly or through the SDK: the static inline functions of the headers
// and the SDK sources (sdk/src) that a name of it links. Read from the text of the sources, with no build. --list prints every export
// with its users.
import { globSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parse } from 'smol-toml';
import { functionBodies, neededInPackage } from '../../packages/runtime-abi/src/package-callers.ts';
import { MENU, PACKAGE, packageUseProblems } from '../../packages/runtime-abi/src/package-users.ts';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const PACKAGE_UNIT = 'runtime/apps/ui-components/part.c';
const IMPORT_TABLE = 'runtime/core/src/rs/src/package/gen_import_table.rs';
const EXCEPTIONS = 'config/package-users.toml';

const read = (path) => readFileSync(join(root, path), 'utf8');
const code = (text) => text.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, '');
const names = (text) => new Set(code(text).match(/\bdk_\w+/g) ?? []);

/** The names that each function of the SDK brings with it: a static inline function or a macro its body's, a function of sdk/src its file's. */
function sdkDefinitions() {
  const out = new Map();
  const add = (name, brought) => out.set(name, new Set([...(out.get(name) ?? []), ...brought]));
  for (const path of globSync(['sdk/include/dk/**/*.h', 'sdk/src/**/*.h'], { cwd: root })) {
    const text = code(read(path));
    for (const [, name, body] of text.matchAll(/^#define (dk_\w+)\([^)]*\)((?:[^\n]*\\\n)*[^\n]*)/gm))
      add(name, names(body));
    for (const m of text.matchAll(/static\s+inline\s+[^;{(]*?\b(dk_\w+)\s*\([^{;]*\)\s*\{/g)) {
      let end = m.index + m[0].length;
      for (let depth = 1; depth && end < text.length; end++)
        depth += text[end] === '{' ? 1 : text[end] === '}' ? -1 : 0;
      add(m[1], names(text.slice(m.index + m[0].length, end)));
    }
  }
  for (const path of globSync('sdk/src/**/*.c', { cwd: root })) {
    let text = read(path);
    // a source of sdk/src may only include a component's source (sdk/src/ui)
    for (const [, included] of text.matchAll(/#include "(\.\.\/[^"]+\.c)"/g))
      text += read(join(dirname(path), included));
    const brought = names(text);
    for (const m of code(text).matchAll(/^(?!static)[A-Za-z_][^;={}()\n]*?\b(dk_\w+)\s*\([^;{]*\)\s*\{/gm))
      add(m[1], brought);
  }
  return out;
}

/** Every name that `seed` reaches through the SDK's functions. */
function reached(seed, definitions) {
  const seen = new Set();
  const todo = [...seed];
  while (todo.length) {
    const name = todo.pop();
    if (seen.has(name)) continue;
    seen.add(name);
    todo.push(...(definitions.get(name) ?? []));
  }
  return seen;
}

/** The functions of the package's C: its one translation unit with every source that it includes, and the SDK's header inlines. */
function packageFunctions() {
  const headers = globSync('sdk/include/dk/**/*.h', { cwd: root });
  const sources = [...read(PACKAGE_UNIT).matchAll(/^#include "([^"]+\.c)"/gm)].map(([, path]) =>
    join(dirname(PACKAGE_UNIT), path),
  );
  return new Map([...headers, ...sources].flatMap((path) => [...functionBodies(read(path))]));
}

/** Owner name to its folder: `machine/author/name`, `service/name`, and the menu. */
function owners() {
  const modules = globSync('modules/*/*/*', { cwd: root }).map((d) => [d.slice('modules/'.length), d]);
  const services = globSync('services/*', { cwd: root }).map((d) => [`service/${d.slice('services/'.length)}`, d]);
  return [...modules, ...services, [MENU, 'runtime/apps/digikit-menu']];
}

const exported = [...read(IMPORT_TABLE).matchAll(/\("(\w+)", own crate::package::/g)].map((m) => m[1]);
const known = new Set(exported);
const definitions = sdkDefinitions();
const users = new Map(exported.map((name) => [name, []]));
for (const [owner, folder] of owners()) {
  const seed = new Set();
  for (const path of globSync(`${folder}/**/*.{c,h,rs}`, { cwd: root }))
    if (!/\/(tests|build|target)\//.test(path)) for (const name of names(read(path))) seed.add(name);
  for (const name of reached(seed, definitions)) if (known.has(name)) users.get(name).push(owner);
}

for (const name of neededInPackage(exported, packageFunctions())) users.get(name).push(PACKAGE);

if (process.argv.includes('--list'))
  for (const [name, of] of users) console.log(`${name}: ${of.length ? of.toSorted().join(' ') : '-'}`);
const { exception: exceptions = [] } = parse(read(EXCEPTIONS));
const problems = packageUseProblems({ exports: exported, users, exceptions });
if (problems.length) {
  console.error(`package-users (${EXCEPTIONS}):\n${problems.join('\n')}`);
  process.exit(1);
}
console.log(`package-users: ${exported.length} exports of the system package, each shared or excepted`);
