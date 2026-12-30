// Rule `test-reach` (docs/TESTING.md "Test names and locations"): a quick test reads only its own owner's folder, the SDK, shared data
// and the shared test helpers (ALLOWED). A test that joins two other real parts is an integration test.
//
// Judged: the files under a `tests/` folder, the `tests.rs` files of a crate and the build.rs of a test crate, when they are of level
// `test` (a TypeScript file by its suffix and the Vitest project that includes it; a Rust or C file by its crate, as tools/nx/cargo.mjs
// caches it). Owner: the folder above `tests/` (for a Rust unit test file, its crate); when that folder has no module.toml and the folder
// right above it has one, the module owns it (a test crate inside a module). Under the repository's `tests/`, the first folder below it.
//
// It does NOT see everything. It reads literal relative paths only: C `#include "../.."`, Rust `include!`, `include_str!`,
// `include_bytes!`, `#[path]`, `CARGO_MANIFEST_DIR` plus a literal and `.join("../..")`, TypeScript imports, `import()`, `new URL`,
// `join(import.meta.dirname, ..)` and file reads of a literal. Not seen: a path built from a repository-root constant or helper or from a
// variable, a join split over functions, `push` or a variable that no `let` took from the manifest folder, a climb to the repository root itself, a package or Cargo dependency, an include found through `-I`, a Rust `extern` subject
// and `#[cfg(test)]` blocks inside a source file.
//
// Today's cases are config/test-reach-baseline.json (`"file: target"` entries). The list only shrinks: an entry that is gone must be
// removed, and one the merge-base does not have is a violation.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, posix } from 'node:path';
import { parse } from 'smol-toml';
import { listAtMergeBase, renamedSince } from '../../lint/ratchet.mjs';
import { crates as workspaceCrates } from '../crate-config.mjs';
import { levelOfTarget, targetOfVitestProject } from '../test-levels.mjs';
import { stripComments } from './comments.mjs';
import { violation } from './violation.mjs';

export const BASELINE = 'config/test-reach-baseline.json';

/** What any quick test may read besides its owner's folder. The one list: a new shared helper is added here. */
export const ALLOWED = [
  // the SDK and its public headers
  'sdk',
  // the SDK's drawing code, which the import table hands out to modules; it holds real .c files, not only headers
  'runtime/apps/ui-components',
  'runtime/core/include',
  'runtime/platform/ui/include',
  // shared test helpers and fixtures
  'packages/test-support',
  'runtime/platform/ui/host',
  'runtime/core/test-support',
  'tests/fixtures',
  // shared data
  'devices',
  'ports',
  'runtime/core/vectors',
];

/** The workspace crates, which say which Rust tests are of level `test`. */
export const CRATES = workspaceCrates();

const SKIP = new Set([
  '.git',
  '.claude',
  '.local',
  '.nx',
  '.venv',
  'dist',
  'firmware',
  'node_modules',
  'out',
  'target',
]);
const EXTENSIONS = new Set(['.c', '.h', '.rs', '.ts', '.tsx', '.mjs']);
const under = (path, folder) => path === folder || path.startsWith(`${folder}/`);

/** The repository files the rule may need, as `/` paths, and the folders that hold a manifest of each kind. */
function scanTree(root) {
  const files = [];
  const crates = new Set();
  const modules = new Set();
  const walk = (dir) => {
    for (const e of readdirSync(join(root, dir), { withFileTypes: true })) {
      const path = dir ? `${dir}/${e.name}` : e.name;
      if (e.isDirectory()) {
        if (!SKIP.has(e.name)) walk(path);
        continue;
      }
      if (e.name === 'Cargo.toml' && dir) crates.add(dir);
      if (e.name === 'module.toml') modules.add(dir);
      if (EXTENSIONS.has(posix.extname(e.name))) files.push(path);
    }
  };
  walk('');
  return { files: files.toSorted(), crates, modules };
}

const nearest = (folders, path) => {
  let dir = posix.dirname(path);
  while (dir !== '.' && !folders.has(dir)) dir = posix.dirname(dir);
  return dir === '.' ? undefined : dir;
};

const isTs = (ext) => ext === '.ts' || ext === '.tsx' || ext === '.mjs';
const SLOW_SUFFIX = /\.(integration|wasm|rig|device)\.test\.[a-z]+$/;

/** Whether a TypeScript test file is included by a Vitest host project whose target is of level `test`. */
function quickTests(root) {
  const dir = join(root, 'vitest.host');
  const projects = existsSync(dir)
    ? readdirSync(dir)
        .filter((f) => f.endsWith('.json'))
        .map((f) => JSON.parse(readFileSync(join(dir, f), 'utf8')))
        .filter((p) => levelOfTarget(p.name, targetOfVitestProject(p.name))?.level === 'test')
    : [];
  return (file) =>
    !SLOW_SUFFIX.test(file) &&
    projects.some((p) => {
      const base = posix.normalize(p.dir ?? '.');
      if (base !== '.' && !under(file, base)) return false;
      const path = posix.relative(base, file);
      const matches = (glob) => posix.matchesGlob(path, glob);
      return [p.include].flat().some(matches) && !(p.exclude ?? []).some(matches);
    });
}

/** The quick TypeScript tests and every helper under a `tests/` folder that one of them imports, at any depth. */
function quickTypeScript(files, read, isQuickTest) {
  const known = new Set(files);
  const quick = new Set(files.filter((f) => /\.test\.[a-z]+$/.test(f) && isQuickTest(f)));
  const queue = [...quick];
  while (queue.length > 0) {
    const file = queue.pop();
    for (const ref of references(withoutComments(read(file), '.ts'), '.ts')) {
      const target = posix.normalize(posix.join(posix.dirname(file), ref.path));
      const helper = [target, `${target}.ts`, `${target}.tsx`, `${target}.mjs`, `${target}/index.ts`].find((c) =>
        known.has(c),
      );
      // a `./` neighbour is a helper too, so both forms of relative path are followed
      if (helper !== undefined && !quick.has(helper) && helper.split('/').slice(0, -1).includes('tests')) {
        quick.add(helper);
        queue.push(helper);
      }
    }
  }
  return quick;
}

/** Whether files of the crate `dir` are tests of level `test`; `inSrc` for a unit test in its sources. */
function quickCrate(root, dir, file, known) {
  const manifest = parse(readFileSync(join(root, dir, 'Cargo.toml'), 'utf8'));
  const name = 'package' in manifest ? manifest.package.name : undefined;
  // a standalone crate is cached, so of level `test`, when it is the module's own (tools/nx/modules.mjs)
  if (manifest.workspace) return existsSync(join(root, dir, 'module.toml'));
  const crate = known.find((c) => c.name === name);
  if (!crate?.cached || !crate.hasTests()) return false;
  if (crate.lib) return under(file, `${dir}/src`);
  const slow = crate.artifacts() ?? '';
  if (slow.includes(`binary(${posix.basename(file, '.rs')})`)) return false;
  return !(slow.includes('real_host') && file.includes('real_host'));
}

/** The folder whose behaviour the test file proves. */
export function ownerOf(file, crate, modules) {
  const parts = file.split('/');
  const at = parts.indexOf('tests');
  if (at === 0) return parts.length > 2 ? parts.slice(0, 2).join('/') : 'tests';
  // a `tests/` folder among a crate's sources holds its unit tests: the crate owns them, not the folder above
  const inSources = crate !== undefined && file.endsWith('.rs') && file.startsWith(`${crate}/src/`);
  const folder = !inSources && at > 0 && at < parts.length - 1 ? parts.slice(0, at).join('/') : crate;
  if (folder === undefined || modules.has(folder)) return folder;
  const parent = posix.dirname(folder);
  return modules.has(parent) ? parent : folder;
}

const JOINS = String.raw`((?:\s*\.join\(\s*"[^"]*"\s*\))+)`;
const literals = (chain) => [...chain.matchAll(/"([^"]*)"/g)].map((m) => m[1]);

/**
 * The paths a Rust source builds with `.join` from the manifest folder: on `CARGO_MANIFEST_DIR` itself, or on a variable that a `let` took
 * from it. A join on any other receiver (a temporary folder) is not read.
 */
function manifestJoins(text) {
  const direct = new RegExp(
    `CARGO_MANIFEST_DIR"(?:\\s*\\))?(?:\\s*\\.(?:unwrap|expect)\\([^)]*\\))?\\s*\\)+${JOINS}`,
    'g',
  );
  const variables = new Map();
  for (const m of text.matchAll(/\blet\s+(?:mut\s+)?(\w+)(?:\s*:[^=;]+)?\s*=\s*([^;]+);/g)) {
    const [, name, value] = m;
    if (value.includes('CARGO_MANIFEST_DIR')) {
      const climbed = [...value.matchAll(direct)].flatMap((d) => literals(d[1]));
      variables.set(name, posix.join('.', ...climbed));
    } else {
      const from = new RegExp(`^&?\\s*(\\w+)${JOINS}`).exec(value);
      if (from && variables.has(from[1])) variables.set(name, posix.join(variables.get(from[1]), ...literals(from[2])));
    }
  }
  const out = [...text.matchAll(direct)].map((m) => ({ path: posix.join(...literals(m[1])), index: m.index }));
  for (const m of text.matchAll(new RegExp(`\\b(\\w+)${JOINS}`, 'g'))) {
    if (variables.has(m[1])) out.push({ path: posix.join(variables.get(m[1]), ...literals(m[2])), index: m.index });
  }
  return out.filter((r) => r.path.startsWith('..')).map((r) => ({ from: 'crate', ...r }));
}

/** The literal relative paths a source names: `{ from: 'file' | 'crate', path, index }`. */
function references(text, ext) {
  const out = [];
  const add = (from, regex, pick = (m) => m[1]) => {
    for (const m of text.matchAll(regex)) {
      const path = pick(m);
      if (path?.startsWith('.')) out.push({ from, path, index: m.index + m[0].length - 1 });
    }
  };
  if (ext === '.c' || ext === '.h') {
    add('file', /^[ \t]*#[ \t]*include[ \t]+"([^"]+)"/gm);
  } else if (ext === '.rs') {
    add('file', /(?:\binclude(?:_str|_bytes)?!\s*\(|#\[\s*path\s*=)\s*"([^"]+)"/g);
    add('crate', /env!\("CARGO_MANIFEST_DIR"\)\s*,\s*"\/?([^"{}]+)"/g);
    out.push(...manifestJoins(text));
  } else {
    add('file', /^[ \t]*(?:import|export)\b[^;'"]*?\bfrom\s*['"]([^'"]+)['"]/gm);
    add('file', /^\}[ \t]*from\s*['"]([^'"]+)['"]/gm);
    add('file', /^[ \t]*import\s*['"]([^'"]+)['"]/gm);
    add('file', /\bimport\s*\(\s*['"]([^'"]+)['"]/g);
    add('file', /\bnew URL\(\s*['"]([^'"]+)['"]\s*,\s*import\.meta\.url/g);
    add('file', /\b(?:readFileSync|readFile|readdirSync|existsSync)\(\s*['"]([^'"]+)['"]/g);
    add('file', /\b(?:join|resolve)\(\s*(?:import\.meta\.dirname|__dirname)\s*((?:,\s*['"][^'"]*['"]\s*)+)\)/g, (m) =>
      [...m[1].matchAll(/['"]([^'"]*)['"]/g)].map((x) => x[1]).join('/'),
    );
  }
  return out;
}

const withoutComments = (text, ext) =>
  isTs(ext)
    ? text.replace(/^[ \t]*(\/\/|\/\*|\*).*$/gm, (line) => ' '.repeat(line.length))
    : stripComments(text, '.rs');

/** Every reach of a quick test past its owner: `{ file, line, target, owner }`. */
export function testReaches(root, known = CRATES) {
  const { files, crates, modules } = scanTree(root);
  const harnessCrates = new Set(files.filter((f) => /\/tests\/c\/[^/]+\.c$/.test(f)).map((f) => nearest(crates, f)));
  const testFiles = files.filter((f) => f.endsWith('.test.ts'));
  const texts = new Map();
  const read = (file) => {
    if (!texts.has(file)) texts.set(file, readFileSync(join(root, file), 'utf8'));
    return texts.get(file);
  };
  const isQuickTest = quickTests(root);
  const typeScript = quickTypeScript(
    files.filter((f) => isTs(posix.extname(f))),
    read,
    isQuickTest,
  );

  const quick = (file, ext, crate, isBuild) => {
    if (ext === '.rs')
      return crate !== undefined && quickCrate(root, crate, isBuild ? `${crate}/src/lib.rs` : file, known);
    if (isTs(ext)) return typeScript.has(file);
    if (crate !== undefined && under(file, `${crate}/tests`))
      return quickCrate(root, crate, `${crate}/tests/c.rs`, known);
    // host C with no crate: of the level of the tests of its owner that name it
    const owner = ownerOf(file, crate, modules);
    const users = testFiles.filter((t) => under(t, `${owner}/tests`) && read(t).includes(posix.basename(file)));
    return users.length === 0 || users.some(isQuickTest);
  };

  const out = [];
  for (const file of files) {
    if (under(file, 'tests/fixtures')) continue;
    const ext = posix.extname(file);
    const crate = nearest(crates, file);
    const isBuild =
      posix.basename(file) === 'build.rs' &&
      crate !== undefined &&
      (crate.split('/').includes('tests') || harnessCrates.has(crate));
    const isTest =
      Boolean(file.split('/').slice(0, -1).includes('tests')) || (file.endsWith('/tests.rs') && crate !== undefined);
    if (!isTest && !isBuild) continue;
    const raw = read(file);
    if (!raw.includes('..') || !quick(file, ext, crate, isBuild)) continue;
    const owner = ownerOf(file, crate, modules);
    if (owner === undefined) continue;
    const text = withoutComments(raw, ext);
    for (const ref of references(text, ext)) {
      const base = ref.from === 'crate' ? crate : posix.dirname(file);
      const target = posix.normalize(posix.join(base, ref.path)).replace(/\/$/, '');
      // '.' is the repository root (a test that computes it); '..' leaves the repository
      if (target === '.' || target.startsWith('..') || under(target, owner)) continue;
      if (ALLOWED.some((a) => under(target, a))) continue;
      out.push({ file, line: text.slice(0, ref.index).split('\n').length, target, owner });
    }
  }
  return out;
}

export const entryOf = (reach) => `${reach.file}: ${reach.target}`;

/** A path as it was before the renames `renamed` (new -> old); a TypeScript import names its file without the extension. */
const before = (path, renamed) => {
  if (renamed.has(path)) return renamed.get(path);
  for (const end of ['.ts', '.tsx', '.mjs', '/index.ts']) {
    const old = renamed.get(`${path}${end}`);
    if (old !== undefined) return old.endsWith(end) ? old.slice(0, -end.length) : old;
  }
  return path;
};

/**
 * The entries of `now` that `was` (the merge-base list, undefined when the file is new) does not have. A renamed test or a renamed target
 * is the same reach.
 */
export function grownEntries(now, was, renamed = new Map()) {
  if (was === undefined) return [];
  return now.filter((entry) => {
    const [file, target] = entry.split(': ');
    return !was.includes(entry) && !was.includes(`${before(file, renamed)}: ${before(target, renamed)}`);
  });
}

export function checkTestReach(root, known = CRATES) {
  const listed = existsSync(join(root, BASELINE)) ? JSON.parse(readFileSync(join(root, BASELINE), 'utf8')) : [];
  const reaches = testReaches(root, known);
  const found = new Set(reaches.map(entryOf));
  const out = reaches
    .filter((r) => !listed.includes(entryOf(r)))
    .map((r) =>
      violation(
        `${r.file}:${r.line}`,
        'test-reach',
        `a quick test reaches ${r.target}, outside ${r.owner}`,
        'move the test beside what it tests, make it an integration test, or move what it shares into a test helper (ALLOWED in tools/nx/layercheck/test-reach.mjs)',
      ),
    );
  for (const entry of listed.filter((e) => !found.has(e))) {
    out.push(violation(BASELINE, 'test-reach', `\`${entry}\` is listed and no longer found`, 'remove the entry'));
  }
  if (existsSync(join(root, BASELINE))) {
    let grown = [];
    try {
      grown = grownEntries(
        listed,
        listAtMergeBase(root, BASELINE, (data) => data),
        renamedSince(root),
      );
    } catch {
      // no merge-base to compare with (a shallow clone, a made-up tree)
    }
    for (const entry of grown) {
      out.push(
        violation(
          BASELINE,
          'test-reach',
          `the baseline lists \`${entry}\`, which the merge-base does not`,
          'fix the test; the list only shrinks',
        ),
      );
    }
  }
  return out;
}
