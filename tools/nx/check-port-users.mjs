// Run it through its Nx task (`pnpm nx:pilot run workspace:port-users`): that is the supported entry point; it reads the graph the Nx run cached (tools/nx/project-graph.mjs).
// Check (the `port-users` target, a `lint` input, wired like check-areas.mjs): no entry of ports/fw is read by a file no project owns.
//  - an entry that is wide (a file no project owns names it: isWide) is a selection blind spot: tools/nx/port-uses.baseline.json lists the ones known today; the check fails on a
//    new one and on a listed one that is now owned or gone (`--write` regenerates the baseline). An entry nothing names is defined and unused: allowed, a change selects nothing;
//  - `--report` prints, without failing, where the derived artifact users differ from the hand-kept `users` of ports/fw (which `patchkit gen` reads as the
//    service-membership input: `core/services/*` users), and the entries whose service membership would change.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { indexAt, usesSource } from './port-uses-scan.mjs';
import { declarations, isWide, writtenUsers } from './port-uses.mjs';
import { readTaskProjects } from './project-graph.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));
const baselineFile = join(root, 'tools/nx/port-uses.baseline.json');
const source = usesSource(root, undefined);
const index = indexAt(root, undefined, readTaskProjects(root), source);
const unsourced = [...index]
  .filter(([, e]) => isWide(e))
  .map(([name]) => name)
  .toSorted();

if (process.argv.includes('--report')) {
  const SERVICE = 'core/services/';
  const isService = (users) => users.some((u) => u.startsWith(SERVICE));
  let differ = 0;
  const membership = [];
  for (const { file, text } of source.declarations) {
    const have = writtenUsers(text);
    for (const name of declarations([{ file, text }]).keys()) {
      const hand = have.get(name) ?? [];
      const derived = [...index.get(name).artifacts].toSorted();
      const lacks = derived.filter((u) => !hand.includes(u));
      const extra = hand.filter((u) => !derived.includes(u));
      if (!lacks.length && !extra.length) continue;
      differ++;
      console.log(
        `${file}: ${name}: derived-not-listed [${lacks.join(', ')}] listed-not-derived [${extra.join(', ')}]`,
      );
      if (name.startsWith('cf.') && isService(hand) !== isService(derived))
        membership.push(`${name} service membership ${isService(hand)} -> ${isService(derived)}`);
    }
  }
  console.log(`\n${differ} entries differ; ${membership.length} cf entries would change service membership:`);
  membership.forEach((m) => console.log(`  ${m}`));
  process.exit(0);
}

if (process.argv.includes('--write')) {
  writeFileSync(baselineFile, `${JSON.stringify({ unsourced }, null, 2)}\n`);
  console.log(`port-users: baseline rewritten, ${unsourced.length} entries are read by a file no project owns`);
  process.exit(0);
}

const problems = [];
const known = new Set(JSON.parse(readFileSync(baselineFile, 'utf8')).unsourced);
for (const n of unsourced.filter((x) => !known.has(x)))
  problems.push(`${n} is read by a file no project owns: give the file an owner`);
for (const n of [...known].filter((x) => !unsourced.includes(x)))
  problems.push(`${n} is in tools/nx/port-uses.baseline.json but is owned or gone (run --write)`);
// a service module that names a firmware entry in `[object.externs]` must be in that entry's `users`: the port file lists only the names whose users include a service, so a
// service that names another one is refused at load with E_IMPORT ("an import is unknown")
const listed = new Map();
for (const { text } of source.declarations) for (const [name, users] of writtenUsers(text)) listed.set(name, users);
const manifests = execFileSync('git', ['ls-files', 'services/*/module.toml', 'services/**/module.toml'], {
  cwd: root,
  encoding: 'utf8',
})
  .split('\n')
  .filter(Boolean);
for (const file of manifests) {
  const text = readFileSync(join(root, file), 'utf8');
  const id = /^id\s*=\s*"([^"]+)"/m.exec(text)?.[1];
  const externs = /^\[object\.externs\]\n((?:(?!\[)[^\n]*\n?)*)/m.exec(text)?.[1] ?? '';
  for (const [, target] of externs.matchAll(/=\s*"(cf\.[^"]+)"/g))
    if (id && !(listed.get(target) ?? []).includes(id))
      problems.push(
        `${file}: ${target} is an extern of ${id} but its \`users\` in ports/fw does not list it: the port file leaves the name out and the service is refused with E_IMPORT`,
      );
}
for (const p of problems.slice(0, 40)) console.error(`port-users: ${p}`);
if (problems.length) {
  console.error(
    `port-users: ${problems.length} problem(s); \`node tools/nx/check-port-users.mjs --write\` regenerates the baseline`,
  );
  process.exit(1);
}
console.log(
  `port-users: every entry is named or baselined (${index.size} entries, ${unsourced.length} named by nothing)`,
);
