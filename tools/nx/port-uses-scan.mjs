// The files port-uses.mjs reads, at a git ref or in the working tree: the ports/fw declarations and every candidate name in the tracked
// files outside the declarations and the documentation (one `git grep`).
import { spawnSync } from 'node:child_process';
import { globSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileAtRef } from './file-at-ref.mjs';
import { ownerOf } from './device-owners.mjs';
import { TOKEN_PATTERN, buildIndex, declarations } from './port-uses.mjs';

// Prose (docs, markdown), the generated ports and bindings, build output and the selection tooling itself (tools/nx: its baseline and test
// fixtures name entries without reading them) are not readers. Other tools, packages and test objects are.
const EXCLUDE = [
  ':(exclude)tools/nx',
  ':(exclude)ports',
  ':(exclude)docs',
  ':(exclude)dist',
  ':(exclude)out',
  ':(exclude)*.md',
  ':(exclude)pnpm-lock.yaml',
];

/** { declarations: [{ file, text }], hits: [{ file, token }], generated: { file: project } } at `ref` (the working tree, tracked and new files, when undefined). */
export const usesSource = (root, ref) => {
  const git = (...args) =>
    spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 30, env: { ...process.env, LC_ALL: 'C' } });
  let files;
  let read;
  if (ref === undefined) {
    files = globSync('ports/fw/**/*.toml', { cwd: root });
    read = (f) => {
      try {
        return readFileSync(join(root, f), 'utf8');
      } catch {
        return undefined;
      }
    };
  } else {
    files = git('ls-tree', '-r', '--name-only', ref, '--', 'ports/fw')
      .stdout.split('\n')
      .filter((f) => f.endsWith('.toml'));
    read = (f) => fileAtRef(root, ref, f);
  }
  const declarations = files.sort().map((file) => ({ file, text: read(file) }));
  const args = ['grep', '-a', '-o', '-n', ...(ref === undefined ? ['--untracked'] : []), '-E', TOKEN_PATTERN];
  if (ref !== undefined) args.push(ref);
  const done = git(...args, '--', '.', ...EXCLUDE);
  if (done.status !== 0 && done.status !== 1) throw new Error(`git grep failed: ${done.stderr.trim()}`);
  const prefix = ref === undefined ? '' : `${ref}:`;
  const hits = [];
  for (const line of done.stdout.split('\n')) {
    if (!line) continue;
    const path = line.slice(prefix.length);
    const a = path.indexOf(':');
    const b = path.indexOf(':', a + 1);
    hits.push({ file: path.slice(0, a), token: path.slice(b + 1) });
  }
  return { declarations, hits, generated: generatedOf(read(GENERATED_FILE)) };
};

// ports/fw declaration file -> the project that generates its entries, read at the ref that is indexed.
const GENERATED_FILE = 'tools/nx/port-uses.generated.json';
const generatedOf = (text) => (text === undefined ? {} : JSON.parse(text));

/** The index (port-uses.mjs `buildIndex`) of the checkout at `ref`; `source`: the result of usesSource when already read. */
export const indexAt = (root, ref, projects, source = usesSource(root, ref)) =>
  buildIndex({
    decls: declarations(source.declarations, source.generated),
    hits: source.hits,
    ownerOf: (file) => ownerOf(file, projects)?.name,
  });
