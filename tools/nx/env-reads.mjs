// The environment variables that sources read, for a `runtime` input of a cached target, so that no list of variables is kept:
//   node tools/nx/env-reads.mjs [--crate NAME]... [DIR]...
// `--crate` scans the crate and its path dependencies (dev-dependencies too), DIR a folder; only files git tracks or would track.
// Prints one `NAME=value` line per variable a source names (the value's file hash too, when the value is a file), so a change of
// any of them changes the key. A variable is one the sources read by name (`env::var`, `process.env`, `os.environ`) or a quoted
// `DIGI_*` or `PATCHKIT_*` name (read through a constant or a table). `env!` and `CARGO_*` are cargo's own, set from inputs.
import { execFileSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pathDeps } from './cargo.mjs';
import { workspaceMembers } from './cargo-members.mjs';
import { sha256FileOrMissing } from './digest.mjs';
import { read } from './toml.mjs';

const ROOT = resolve(fileURLToPath(new URL('../..', import.meta.url)));
const PATTERNS = [
  /\benv::var(?:_os)?\(\s*"([A-Za-z_][A-Za-z0-9_]*)"/g,
  /\bprocess\.env(?:\.|\[\s*['"])([A-Za-z_][A-Za-z0-9_]*)/g,
  /\bos\.(?:environ(?:\.get\(|\[)|getenv\()\s*['"]([A-Za-z_][A-Za-z0-9_]*)/g,
  /['"]((?:DIGI|PATCHKIT)_[A-Z0-9_]*[A-Z0-9])['"]/g,
];
// Per machine or per run, not a choice that changes a result: the tools found through them are inputs by version or bytes, and
// DIGI_JOBS (set by the launcher) only bounds parallel work.
const NOT_KEYED = /^(CARGO_|DIGI_JOBS$|HOME$|PATH$|PWD$|TMPDIR$|OUT_DIR$|RUSTUP_HOME$)/;

export const namesIn = (text) =>
  PATTERNS.flatMap((pattern) => [...text.matchAll(pattern)].map((match) => match[1])).filter(
    (name) => !NOT_KEYED.test(name),
  );

const crateDirs = (crates) => {
  const byName = new Map(workspaceMembers(ROOT).map((r) => [read(ROOT, join(r, 'Cargo.toml')).package.name, r]));
  const dirs = new Set(crates.map((name) => byName.get(name)));
  for (const dir of dirs) for (const dep of pathDeps(ROOT, dir)) dirs.add(dep);
  return [...dirs];
};

export const envReads = (dirs) => {
  const files = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '--', ...dirs], {
    cwd: ROOT,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter((file) => /\.(rs|ts|mjs|py)$/.test(file));
  return [...new Set(files.flatMap((file) => namesIn(readFileSync(join(ROOT, file), 'utf8'))))].toSorted();
};

const fileHash = async (value) => {
  try {
    const path = resolve(ROOT, value);
    return statSync(path).isFile() ? ` ${await sha256FileOrMissing(path)}` : '';
  } catch {
    return '';
  }
};

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const crates = args.flatMap((arg, i) => (arg === '--crate' ? [args[i + 1]] : []));
  const dirs = args.filter((arg, i) => arg !== '--crate' && args[i - 1] !== '--crate');
  for (const name of envReads([...crateDirs(crates), ...dirs])) {
    const value = process.env[name];
    console.log(value === undefined ? name : `${name}=${value}${await fileHash(value)}`);
  }
}
