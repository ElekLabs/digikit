// The pre-commit checks (lefthook.yml): one formatter or linter over the STAGED content of each file, not the working tree, so a
// partly staged file is judged as committed and rustfmt never walks unstaged child modules. A missing tool warns and skips, as a
// checkout without node_modules or a toolchain must still commit. Usage: staged-check.mjs prettier|ruff|rustfmt|clang-format|ast-grep FILE...
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { isGenerated } from './generated-file.mjs';
import { takenFromEitherParent } from './merge-skip.mjs';
import { rustfmtArgs } from './rust-edition.mjs';

const [tool, ...files] = process.argv.slice(2);
const bin = (name) => `node_modules/.bin/${name}`;
const tools = {
  // prettier and rustfmt exit 0 on stdin whatever they find, so they format to stdout and the output is compared with the input.
  prettier: { cmd: bin('prettier'), args: (f) => ['--stdin-filepath', f], compare: true },
  ruff: {
    cmd: 'uv',
    args: (f) => ['run', 'python', '-m', 'ruff', 'format', '--check', '--no-cache', '--stdin-filename', f, '-'],
  },
  // the edition and config come from the file's crate, as cargo fmt reads them (rust-edition.mjs)
  rustfmt: { cmd: 'rustfmt', args: rustfmtArgs, compare: true },
  // the pinned clang-format (mise.toml) as CI's c-format.mjs runs it; the name picks .clang-format, and clang-format itself skips
  // the files .clang-format-ignore lists (the generated headers), so that file stays the one list
  'clang-format': { cmd: 'clang-format', args: (f) => ['--assume-filename', f, '--dry-run', '--Werror'] },
};

function skip(why) {
  console.error(`pre-commit: ${tool} skipped (${why})`);
  process.exit(0);
}

if (tool === 'ast-grep') {
  if (!existsSync(bin('ast-grep'))) skip(`${bin('ast-grep')} is missing: pnpm install`);
  const gitq = (...a) => spawnSync('git', a, { encoding: 'utf8' });
  const rev = (r) => {
    const x = gitq('rev-parse', '-q', '--verify', r);
    return x.status === 0 ? x.stdout.trim() : null;
  };
  const merging = rev('MERGE_HEAD') !== null;
  const own = files.filter(
    (f) => !(merging && takenFromEitherParent(rev(`:${f}`), rev(`HEAD:${f}`), rev(`MERGE_HEAD:${f}`))),
  );
  if (own.length === 0) process.exit(0);
  const run = spawnSync(bin('ast-grep'), ['scan', '--json=stream', ...own], { encoding: 'utf8', maxBuffer: 1 << 28 });
  if (run.status !== 0 && run.status !== 1) {
    console.error(run.stderr);
    process.exit(1);
  }
  // judged as CI does (tools/lint/test-contract.mjs): a baselined file passes, any other finding fails
  const { findingProblems, parseFindings } = await import('../lint/test-contract.mjs');
  const was = JSON.parse(readFileSync('config/test-contract-baseline.json', 'utf8'));
  const problems = findingProblems(parseFindings(run.stdout), was);
  for (const p of problems) console.error(`ast-grep: ${p}`);
  process.exit(problems.length > 0 ? 1 : 0);
}
const t = tools[tool];
if (!t) {
  console.error(`staged-check: unknown tool ${tool}`);
  process.exit(2);
}
if (t.cmd.startsWith('node_modules') && !existsSync(t.cmd)) skip(`${t.cmd} is missing: pnpm install`);
const git = (...args) => spawnSync('git', args, { encoding: 'utf8' });
const merging = git('rev-parse', '-q', '--verify', 'MERGE_HEAD').status === 0;
const blob = (rev) => {
  const r = git('rev-parse', '-q', '--verify', rev);
  return r.status === 0 ? r.stdout.trim() : null;
};
let failed = false;
for (const f of files) {
  if (merging && takenFromEitherParent(blob(`:${f}`), blob(`HEAD:${f}`), blob(`MERGE_HEAD:${f}`))) continue;
  const staged = spawnSync('git', ['show', `:${f}`], { maxBuffer: 1 << 28 });
  if (staged.status !== 0) continue; // not in the index (deleted or intent-to-add)
  if (tool === 'rustfmt' && isGenerated(staged.stdout.toString())) continue; // generated output, as cargo fmt skips it
  const r = spawnSync(t.cmd, t.args(f), { input: staged.stdout, encoding: 'utf8' });
  if (r.error?.code === 'ENOENT') skip(`${t.cmd} is not installed`);
  const bad = t.compare ? r.status !== 0 || r.stdout !== staged.stdout.toString() : r.status !== 0;
  if (bad) {
    failed = true;
    console.error(`${tool}: ${f} (staged) is not formatted ${t.compare ? r.stderr : r.stdout + r.stderr}`.trimEnd());
  }
}
process.exit(failed ? 1 : 0);
