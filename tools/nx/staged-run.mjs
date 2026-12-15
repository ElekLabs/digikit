// File-list routing for the pre-commit hook (lefthook.yml): runs CI's own command over the staged files and nothing else.
// Usage: staged-run.mjs [--fix] CMD [ARG...] -- FILE...
// --fix marks a formatter (lefthook re-stages its files): a file with unstaged changes fails the hook, see partial-staging.mjs.
// Drops the files the hook must not judge (a deleted file; during a merge a file taken unchanged from a parent, merge-skip.mjs; a
// generated Rust file, generated-file.mjs), runs `CMD ARG... FILE...` and passes its exit status on. A tool that is not installed
// (node_modules/.bin before `pnpm install`) warns and skips, as a checkout without it must still commit.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { isGenerated } from './generated-file.mjs';
import { takenFromEitherParent } from './merge-skip.mjs';
import { partialStagingMessage } from './partial-staging.mjs';

const argv = process.argv.slice(2);
const fix = argv[0] === '--fix';
if (fix) argv.shift();
const sep = argv.indexOf('--');
const [cmd, ...args] = argv.slice(0, sep);
const staged = argv.slice(sep + 1);

if (cmd.startsWith('node_modules') && !existsSync(cmd)) {
  console.error(`pre-commit: ${cmd} is missing: pnpm install (skipped)`);
  process.exit(0);
}
const rev = (r) => {
  const x = spawnSync('git', ['rev-parse', '-q', '--verify', r], { encoding: 'utf8' });
  return x.status === 0 ? x.stdout.trim() : null;
};
const indexText = (f) => spawnSync('git', ['show', `:${f}`], { encoding: 'utf8', maxBuffer: 1 << 28 }).stdout ?? '';
const merging = rev('MERGE_HEAD') !== null;
const files = staged.filter(
  (f) =>
    existsSync(f) &&
    !(merging && takenFromEitherParent(rev(`:${f}`), rev(`HEAD:${f}`), rev(`MERGE_HEAD:${f}`))) &&
    !(f.endsWith('.rs') && isGenerated(indexText(f).split('\n', 5).join('\n'))),
);
if (files.length === 0) process.exit(0);
if (fix) {
  const msg = partialStagingMessage(files, (f) => spawnSync('git', ['diff', '--quiet', '--', f]).status !== 0);
  if (msg !== null) {
    console.error(msg);
    process.exit(1);
  }
}
const run = spawnSync(cmd, [...args, ...files], { stdio: 'inherit' });
if (run.error?.code === 'ENOENT') {
  console.error(`pre-commit: ${cmd} is not installed (skipped)`);
  process.exit(0);
}
process.exit(run.status ?? 1);
