// The scope of a pull request. Two rules:
//  1. A module leaves the repository only with the label `module-removal`.
//  2. A pull request from outside (a fork) changes one module or shared code, not both. The label `agreed-scope` allows it.
// Usage: node tools/lint/pr-scope.mjs --base REV --head REV [--outside] [--label NAME]...
// Use only node built-ins: the workflow runs this script with no install.

import { execFileSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

// What every module or every check depends on: folders and root files.
const SHARED = [
  'apps',
  'config',
  'devices',
  'packages',
  'ports',
  'runtime',
  'sdk',
  'services',
  'tests',
  'tools',
  '.github',
  'lefthook.yml',
  'mise-tasks.toml',
  'mise.toml',
  'nx.json',
  'package.json',
  'project.json',
];
const NAMED = 8;

const moduleFolders = (files) => [
  ...new Set(files.flatMap((file) => /^modules\/[^/]+\/[^/]+\/[^/]+(?=\/)/.exec(file)?.[0] ?? [])),
];

/** `modules/KIND/AUTHOR/NAME` -> `AUTHOR/NAME`. The kind is not part of the id. */
export const moduleIdOf = (folder) => folder.split('/').slice(2).join('/');

/** The distinct ids of module folders: a move to another kind is one module. */
export const moduleIdsOf = (folders) => [...new Set(folders.map(moduleIdOf))];

const list = (names) =>
  names.length > NAMED ? `${names.slice(0, NAMED).join(', ')} and ${names.length - NAMED} more` : names.join(', ');

/** `modulesBefore`, `modulesAfter`: module ids. `outside`: the pull request is from a fork. */
export function scopeProblems({ files, modulesBefore, modulesAfter, outside, labels }) {
  const problems = [];
  const removed = modulesBefore.filter((id) => !modulesAfter.includes(id));
  if (removed.length && !labels.includes('module-removal'))
    problems.push(
      `removed modules: ${removed.join(', ')}. Put the module back, or ask a maintainer for the label ` +
        '`module-removal` if the removal is intended.',
    );
  if (!outside || labels.includes('agreed-scope')) return problems;
  const touched = moduleIdsOf(moduleFolders(files));
  const shared = files.filter((file) => SHARED.includes(file.split('/')[0]));
  if (touched.length > 1)
    problems.push(
      `one pull request changes one module, this one changes ${list(touched)}. ` +
        'A maintainer can allow it with the label `agreed-scope`.',
    );
  if (touched.length && shared.length) {
    const folders = [...new Set(shared.map((file) => file.split('/')[0]))];
    problems.push(
      `a module and shared code go in separate pull requests (${shared.length} shared files in ${list(folders)}); ` +
        'agree on a change of shared code in an issue first. A maintainer can allow it with the label `agreed-scope`.',
    );
  }
  return problems;
}

const git = (args) => execFileSync('git', args, { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 });

const names = (output) => output.split('\0').filter(Boolean);

const moduleIds = (rev) =>
  names(git(['ls-tree', '-r', '-z', '--name-only', rev, 'modules']))
    .filter((path) => /^modules\/[^/]+\/[^/]+\/[^/]+\/module\.toml$/.test(path))
    .map((path) => moduleIdOf(path.slice(0, path.lastIndexOf('/'))));

/** The problems of `base...head`, its changed files and the module folders it touches. */
export function scopeOf({ base, head, outside, labels }) {
  const from = git(['merge-base', base, head]).trim();
  const files = names(git(['diff', '--name-only', '--no-renames', '-z', from, head]));
  const problems = scopeProblems({
    files,
    modulesBefore: moduleIds(from),
    modulesAfter: moduleIds(head),
    outside,
    labels,
  });
  return { problems, files, modules: moduleFolders(files) };
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { values } = parseArgs({
    options: {
      base: { type: 'string' },
      head: { type: 'string' },
      outside: { type: 'boolean', default: false },
      label: { type: 'string', multiple: true, default: [] },
    },
  });
  const { base, head, outside, label: labels } = values;
  const { problems, files, modules } = scopeOf({ base, head, outside, labels });
  for (const problem of problems) console.error(`pr-scope: ${problem}`);
  if (problems.length) process.exitCode = 1;
  else {
    const removal = labels.includes('module-removal') ? 'removal allowed by label' : 'no module removed';
    console.log(`pr-scope: ${files.length} files, ${moduleIdsOf(modules).length} modules changed, ${removal}`);
  }
}
