// Run it through its Nx task (`pnpm nx:pilot run workspace:port-users`).
// Check (the `port-users` target, a `lint` input): a service that names a firmware entry in `[object.externs]` is in that entry's `users`
// in ports/fw. The port file lists only the names whose users include a service, so a service that names another one is refused at load.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import { parse } from 'smol-toml';

const root = fileURLToPath(new URL('../..', import.meta.url));
const tracked = (...globs) =>
  execFileSync('git', ['ls-files', ...globs], { cwd: root, encoding: 'utf8' })
    .split('\n')
    .filter(Boolean);

const problems = [];
// a service module that names a firmware entry in `[object.externs]` must be in that entry's `users`: the port file lists only the names whose users include a service, so a
// service that names another one is refused at load with E_IMPORT ("an import is unknown")
const listed = new Map();
for (const file of tracked('ports/fw/*.toml', 'ports/fw/**/*.toml'))
  for (const entries of Object.values(parse(readFileSync(join(root, file), 'utf8'))))
    if (Array.isArray(entries))
      for (const e of entries) if (typeof e.name === 'string') listed.set(e.name, e.users ?? []);
for (const file of tracked('services/*/module.toml', 'services/**/module.toml')) {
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
  console.error(`port-users: ${problems.length} problem(s)`);
  process.exit(1);
}
console.log('port-users: every service extern is listed in the users of its entry');
