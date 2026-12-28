// The clippy ratchet: `rust-clippy` of every workspace crate runs `node tools/nx/clippy.mjs CRATE` (tools/nx/cargo.mjs makes the targets).
// clippy lints every target of the crate (`--all-targets`, dependencies compile but are not linted) and the diagnostics are counted
// (a lint seen from the library and from its test build counts once). The committed baseline `clippy-baseline.json` holds, per crate
// that still has diagnostics, the count of each lint (`{ "crate": { "clippy::too_many_arguments": 3 } }`); a crate that is not in it must
// be clean. A crate fails when the count of any one lint is above its baseline: a new case cannot hide behind a fixed one of another lint
// (the comparison is `risen` of tools/lint/ratchet.mjs, the one owner). The run prints each diagnostic (`file:line: lint: message`) so the new
// lines can be found. A lower count passes and prints a note: commit it with `--write`.
//
//   node tools/nx/clippy.mjs CRATE                           check one crate (what the Nx target runs)
//   node tools/nx/clippy.mjs --own DIR...                    check standalone crates (their own workspaces): no ratchet, three lint groups
//   node tools/nx/clippy.mjs --fetch                         `cargo fetch` for every standalone crate (CI, before the offline runs)
//   node tools/nx/clippy.mjs --limit CRATE                   print the baseline counts of one crate (`{}` when absent): the cache key
//                                                            of the cached `rust-clippy` targets reads only this entry
//   node tools/nx/clippy.mjs --write [--allow-increase CRATE]... [CRATE...]
//                                                            rewrite the baseline from a run of the named crates (all of them without names);
//                                                            refuses to raise a count of a crate unless it is named by --allow-increase
//                                                            (`--allow-increase '*'` names all: only to seed the baseline)
//
// The baseline may only go down: the dirty crates are firmware runtime and DSP code whose lint fixes need image or PCM proof.
import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { workspaceMembers } from './cargo-members.mjs';
import { read } from './toml.mjs';
import { LINKS_GEN, clippyCached } from './cargo.mjs';
import { ownWorkspaces } from './own-clippy.mjs';
import { fallen, risen, tally } from '../lint/ratchet.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const BASELINE = join(root, 'tools/nx/clippy-baseline.json');

export const baseline = () => JSON.parse(readFileSync(BASELINE, 'utf8'));

/** The lint of a diagnostic line `file:line: lint: message`. */
export const lintOf = (line) => line.split(': ')[1];

/** The counts per lint of the diagnostic lines of one crate. */
export const counts = (found) => tally(found.map(lintOf));

/** The distinct diagnostics (warnings and errors with a source span under `dir`) of a `--message-format=json` stream. */
export const diagnostics = (stream, dir = '') => {
  const seen = new Map();
  for (const line of stream.split('\n')) {
    if (!line.startsWith('{')) continue;
    let message;
    try {
      message = JSON.parse(line);
    } catch {
      continue;
    }
    if (message.reason !== 'compiler-message') continue;
    const d = message.message;
    if (!['warning', 'error'].includes(d.level)) continue;
    const span = d.spans.find((s) => s.is_primary) ?? d.spans[0];
    // "aborting due to N previous errors", "N warnings emitted": no span, no finding of their own
    // cargo replays the diagnostics of the workspace crates the crate depends on: each belongs to its own crate's count
    if (!span?.file_name.startsWith(dir)) continue;
    const text = `${span.file_name}:${span.line_start}: ${d.code?.code ?? d.level}: ${d.message}`;
    seen.set(`${text}:${span.column_start}`, text);
  }
  return [...seen.values()].toSorted();
};

// The crates under the paths of the ast-grep rule `no-raw-device-address` (its `files:`): the typed half of that rule is clippy's `fn_to_numeric_cast_any`, denied for each of them here, so a
// new crate or test target under those paths is covered with no line of its own. A crate root is no place for the list: cargo hands `[lints]` to rustc as a flag, which moves the constants
// of a device object.
const RULE = 'tools/lint/rules/no-raw-device-address.yml';
const DENIED = 'clippy::fn_to_numeric_cast_any';
export const ruleRoots = () =>
  [...readFileSync(join(root, RULE), 'utf8').matchAll(/^ {2}- '([^*']+)\/\*\*\//gm)].map((m) => `${m[1]}/`);
export const deniesCasts = (dir) => ruleRoots().some((r) => `${dir}/`.startsWith(r));

// The standalone crates (tools/nx/own-clippy.mjs `ownWorkspaces`) fail on these groups only; no other warning is shown, and none is counted.
const OWN_LINTS = [
  ['-A', 'warnings'],
  ['-D', 'clippy::correctness'],
  ['-D', 'clippy::suspicious'],
  ['-D', 'unused_must_use'],
  // the halt loops of the runtime's fault handlers: clippy reports no `loop {}` of the no_std target, only of the host test build
  ['-A', 'clippy::empty_loop'],
  // a repeated `no_mangle` on the runtime's export seams has no effect
  ['-A', 'clippy::duplicated_attributes'],
].flat();

// Every target under the test profile: a plain library build of a `no_std` staticlib stops on a second panic handler (E0152).
const runOwn = (dirs) => {
  for (const dir of dirs) {
    const done = spawnSync(
      'node',
      [
        'tools/nx/rust-env.mjs',
        // apart from the builds whose dependency files tools/nx/cargo-depfiles.mjs reads
        '--variant',
        'clippy-own',
        '--',
        'cargo',
        'clippy',
        '--manifest-path',
        `${dir}/Cargo.toml`,
        '--no-deps',
        '--lib',
        '--tests',
        '--profile',
        'test',
        '--locked',
        '--offline',
        '--message-format=short',
        '--',
        ...OWN_LINTS,
      ],
      { cwd: root, stdio: 'inherit' },
    );
    if (done.status !== 0) process.exit(done.status ?? 1);
  }
};

/** Downloads the dependencies of every standalone crate, so that `--own` runs offline (CI). */
const fetchOwn = () => {
  const listed = spawnSync('git', ['ls-files', '*Cargo.toml'], { cwd: root, encoding: 'utf8' });
  for (const dir of ownWorkspaces(root, listed.stdout.split('\n').filter(Boolean))) {
    const done = spawnSync(
      'node',
      ['tools/nx/rust-env.mjs', '--', 'cargo', 'fetch', '--locked', '--manifest-path', `${dir}/Cargo.toml`],
      { cwd: root, stdio: 'inherit' },
    );
    if (done.status !== 0) process.exit(done.status ?? 1);
  }
};

export const runCrate = (name, dir) => {
  const gen = LINKS_GEN.has(name) ? ['--gen'] : [];
  const env = { ...process.env };
  // the desktop crate embeds the UI at compile time (tauri reads `frontendDist`): an empty directory stands in, so no UI build runs first
  if (name === 'digiemu-desktop') {
    spawnSync('mkdir', ['-p', join(root, 'dist/clippy-ui')]);
    env.TAURI_CONFIG = JSON.stringify({ build: { frontendDist: '../../../dist/clippy-ui' } });
  }
  const done = spawnSync(
    'node',
    [
      'tools/nx/rust-env.mjs',
      ...gen,
      '--',
      'cargo',
      'clippy',
      '--no-deps',
      '--all-targets',
      '--keep-going',
      '-p',
      name,
      '--locked',
      '--offline',
      '--message-format=json',
      ...(deniesCasts(dir) ? ['--', '-D', DENIED] : []),
    ],
    { cwd: root, env, encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 },
  );
  const stdout = done.stdout ?? '';
  const found = diagnostics(stdout, `${dir}/`);
  // a build that failed without a diagnostic (a missing tool, a lockfile) is a failure, not a clean crate
  const broken = done.status !== 0 && found.length === 0;
  return { found, broken, incomplete: done.status !== 0, stdout, stderr: done.stderr ?? '' };
};

const main = async (argv) => {
  if (argv[0] === '--own') return runOwn(argv.slice(1));
  if (argv[0] === '--fetch') return fetchOwn();
  if (argv[0] === '--limit') {
    console.log(JSON.stringify(baseline()[argv[1]] ?? {}));
    return;
  }
  const write = argv.includes('--write');
  const allowed = new Set();
  const names = [];
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--allow-increase') allowed.add(argv[++i]);
    else if (!argv[i].startsWith('--')) names.push(argv[i]);
  }
  const dirs = Object.fromEntries(
    workspaceMembers(root).map((m) => [read(root, join(m, 'Cargo.toml')).package.name, m]),
  );
  const all = Object.keys(dirs);
  const base = baseline();
  if (!write) {
    const [name] = names;
    if (!name) {
      console.error('usage: node tools/nx/clippy.mjs CRATE | --write [--allow-increase CRATE]... [CRATE...]');
      process.exit(2);
    }
    const { found, broken, incomplete, stdout, stderr } = runCrate(name, dirs[name]);
    if (broken) {
      console.error(
        stderr
          .split('\n')
          .filter((l) => l.startsWith('error'))
          .join('\n') || stderr.slice(-2000),
      );
      console.error(`clippy: ${name}: cargo failed without a diagnostic`);
      process.exit(1);
    }
    // the denied lint is no ratchet entry: one finding fails the crate, whatever its baseline
    const casts = found.filter((l) => l.includes(`: ${DENIED}:`));
    if (casts.length) {
      for (const line of casts) console.error(line);
      console.error(`clippy: ${name}: a function cut to an integer; take its device address with DevAddr::of_code`);
      process.exit(1);
    }
    const limit = base[name] ?? {};
    const now = counts(found);
    const above = risen(now, limit);
    const total = Object.values(limit).reduce((a, b) => a + b, 0);
    if (above.length > 0) {
      for (const line of found.filter((l) => above.includes(lintOf(l)))) console.error(line);
      for (const rule of above)
        console.error(
          `clippy: ${name}: ${rule}: ${now[rule]} diagnostics, baseline ${limit[rule] ?? 0}. Fix the new ones: the baseline only goes down.`,
        );
      process.exit(1);
    }
    console.log(`clippy: ${name}: ${found.length} diagnostics, baseline ${total}`);
    // A cached result must be complete: a cargo run that did not finish (a compile error counted within the baseline) leaves no or stale dep-info
    // for the units it did not build, so it is never stored; and every file and variable cargo read is an input of the target.
    if (clippyCached(name)) {
      if (incomplete) {
        console.error(
          `clippy: ${name}: cargo exited with an error (${found.length} diagnostics): a cached result needs a run that completed; fix the build, or list the crate in CLIPPY_INCOMPLETE (tools/nx/cargo.mjs) so it stays uncached`,
        );
        process.exit(1);
      }
      const { checkCrate } = await import('./cargo-depfiles.mjs');
      const bad = checkCrate(name, 'clippy', stdout);
      if (bad.length) {
        console.error(bad.join('\n'));
        process.exit(1);
      }
    }
    if (fallen(now, limit).length > 0)
      console.log(
        `clippy: ${name}: below its baseline: commit the lower count with \`node tools/nx/clippy.mjs --write ${name}\``,
      );
    return;
  }
  const next = { ...base };
  const failures = [];
  for (const name of names.length ? names : all) {
    const { found, broken } = runCrate(name, dirs[name]);
    if (broken) {
      failures.push(`${name}: cargo failed without a diagnostic`);
      continue;
    }
    const now = counts(found);
    const above = risen(now, base[name] ?? {});
    if (above.length > 0 && !allowed.has(name) && !allowed.has('*')) {
      failures.push(`${name}: ${above.join(', ')} above the baseline; --allow-increase ${name} to raise it`);
      continue;
    }
    if (found.length) next[name] = Object.fromEntries(Object.entries(now).toSorted(([a], [b]) => (a < b ? -1 : 1)));
    else delete next[name];
  }
  for (const name of Object.keys(next)) if (!all.includes(name)) delete next[name];
  if (failures.length) {
    for (const f of failures) console.error(`clippy: ${f}`);
    console.error('clippy: baseline not written');
    process.exit(1);
  }
  const sorted = Object.fromEntries(Object.entries(next).toSorted(([a], [b]) => (a < b ? -1 : 1)));
  writeFileSync(BASELINE, `${JSON.stringify(sorted, null, 2)}\n`);
  console.log(
    `clippy: baseline written: ${Object.keys(sorted).length} crates, ${Object.values(sorted).reduce((a, b) => a + Object.values(b).reduce((x, y) => x + y, 0), 0)} diagnostics`,
  );
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url))
  main(process.argv.slice(2)).catch((error) => {
    console.error(error);
    process.exit(1);
  });
