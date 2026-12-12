// The coverage report as HTML (docs/TESTING.md "Coverage"): the lines the device tests ran in our guest code, with the lines the lower levels cover,
// as one lcov tracefile and a genhtml page with source pages.
//
//   node tools/devtools/coverage_html.ts [DIR...] [--out DIR] [--host] [--level test|integration] [--lang rust,ts] [--project NAME...]
//     [--lcov LEVEL=FILE]... [--baseline REGEX] [--min-unique N]
//
// DIR: where the profiles of `DIGI_COVERAGE=1` device runs are (default `dist/coverage`, which is also where an Nx run puts them). The line tables
// of the modules come from `patchkit lines` (run here when `<out>/lines` has none). Without --host no host test runs; `--lcov unit=out/coverage/rust.lcov` takes
// the tracefile of an earlier `mise run coverage`. With --host, `mise run coverage -- --level L --lang ... --project ...` runs first (a separate
// instrumented build; its level `test` is `unit`). Writes `<out>/lcov.info` (test names `device`, `unit`, `integration`, merged with `lcov -a`) and
// `<out>/html/index.html`, with `audit.html` beside it.
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { linesFileOf } from './coverage/device-lines.ts';
import { readProfiles } from './coverage/profiles.ts';

const root = path.resolve(import.meta.dirname, '..', '..');
const args = process.argv.slice(2);
const flag = (name: string) => {
  const i = args.indexOf(name);
  if (i >= 0) args.splice(i, 1);
  return i >= 0;
};
const option = (name: string, fallback: string) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args.splice(i, 2)[1]!;
};
const options = (name: string) => {
  const found: string[] = [];
  for (let i = args.indexOf(name); i >= 0; i = args.indexOf(name)) found.push(args.splice(i, 2)[1]!);
  return found;
};

const out = path.resolve(root, option('--out', 'dist/coverage'));
const host = flag('--host');
const level = option('--level', 'test');
const lang = option('--lang', 'rust,ts');
const projects: string[] = [];
for (let i = args.indexOf('--project'); i >= 0; i = args.indexOf('--project')) {
  args.splice(i, 1);
  while (args[i] && !args[i]!.startsWith('--')) projects.push(args.splice(i, 1)[0]!);
}
const lcovs = options('--lcov');
const baseline = option('--baseline', '');
const minUnique = option('--min-unique', '2');
const dirs = args.length ? args : [path.relative(root, out) || '.'];

/** The plans of the images the device tests ran on (`dist/bytes/images/<device>/<list>.plan.json`), by the first 8 hex digits of the image's sha256. */
const planFiles = () => {
  const found = new Map<string, string>();
  const images = path.join(root, 'dist/bytes/images');
  if (!fs.existsSync(images)) return found;
  for (const device of fs.readdirSync(images))
    for (const f of fs.readdirSync(path.join(images, device)).filter((n) => n.endsWith('.plan.json'))) {
      const file = path.join(images, device, f);
      const sha = (JSON.parse(fs.readFileSync(file, 'utf8')) as { output?: { syx_sha256?: string } }).output
        ?.syx_sha256;
      if (sha) found.set(sha.slice(0, 8), file);
    }
  return found;
};

const run = (command: string, argv: string[], env: Record<string, string> = {}) => {
  const r = spawnSync(command, argv, { cwd: root, stdio: 'inherit', env: { ...process.env, ...env } });
  if (r.status !== 0) throw new Error(`${command} ${argv.slice(0, 3).join(' ')} exited ${r.status}`);
};

if (host) {
  run('node', [
    'tools/devtools/coverage.mjs',
    '--level',
    level,
    '--lang',
    lang,
    ...(projects.length ? ['--project', ...projects] : []),
  ]);
  const name = level === 'test' ? 'unit' : level;
  for (const l of lang.split(',')) {
    const file = path.join(root, 'out/coverage', `${l}.lcov`);
    if (fs.existsSync(file)) lcovs.push(`${name}=${path.relative(root, file)}`);
  }
}

// the modules whose code ran need a line table
const linesDir = path.join(out, 'lines');
const modules = new Set<string>();
for (const c of readProfiles(dirs.map((d) => path.resolve(root, d))).cases)
  for (const m of c.insns.keys()) modules.add(m);
fs.mkdirSync(linesDir, { recursive: true });
const missing = [...modules].filter((m) => !fs.existsSync(linesFileOf(linesDir, m)));
if (missing.length) {
  const patchkit = process.env.DIGI_PATCHKIT ?? path.join(root, 'dist/patchkit/patchkit');
  if (!fs.existsSync(patchkit)) throw new Error(`missing ${patchkit}: run nx run patchkit:cli`);
  // a module with no Rust or C object (assembly only) has no table: its lines are missing from the report, which says so
  const plans = planFiles();
  for (const module of missing) {
    const image = /^runtime-([0-9a-f]{8})$/.exec(module)?.[1];
    const plan = image ? plans.get(image) : undefined;
    const argv = image ? (plan ? ['lines', '--plan', plan] : []) : ['lines', module];
    const r = argv.length
      ? spawnSync(patchkit, ['--root', '.', ...argv, '--out', linesDir], { cwd: root, stdio: 'inherit' })
      : undefined;
    if (r?.status !== 0) console.warn(`coverage: no line table for ${module}`);
  }
}

run('node', [
  'tools/devtools/coverage_report.ts',
  ...dirs,
  '--out',
  out,
  '--lines',
  linesDir,
  ...lcovs.flatMap((l) => ['--host', l]),
  ...(baseline ? ['--baseline', baseline] : []),
  '--min-unique',
  minUnique,
]);

const infos = fs
  .readdirSync(path.join(out, 'lcov'))
  .filter((f) => f.endsWith('.info'))
  .map((f) => path.join(out, 'lcov', f));
const merged = path.join(out, 'lcov.info');
const ignore = ['--ignore-errors', 'inconsistent,mismatch,empty,unused,format,corrupt,category,source'];
run('lcov', [...infos.flatMap((f) => ['-a', f]), '-o', merged, '--rc', 'branch_coverage=0', ...ignore]);
const html = path.join(out, 'html');
fs.rmSync(html, { recursive: true, force: true });
run('genhtml', [
  merged,
  '-o',
  html,
  '--title',
  'digikit coverage',
  '--rc',
  'branch_coverage=0',
  '--synthesize-missing',
  ...ignore,
]);
fs.copyFileSync(path.join(out, 'audit.html'), path.join(html, 'audit.html'));
const index = path.join(html, 'index.html');
fs.writeFileSync(
  index,
  fs
    .readFileSync(index, 'utf8')
    .replace(
      /<body([^>]*)>/,
      '<body$1><p><a href="audit.html">Test audit: unique lines per device test, overlap with the lower levels</a></p>',
    ),
);
run('lcov', ['--summary', merged, '--rc', 'branch_coverage=0', ...ignore]);
console.log(`\ncoverage: ${merged}\ncoverage: ${index}\ncoverage: ${path.join(html, 'audit.html')}`);
