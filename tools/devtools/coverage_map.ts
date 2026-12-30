// The per-test coverage map (docs/TESTING.md "Coverage map"): which source files and lines each device test ran in our guest code, from the raw
// files of a `DIGI_COVERAGE=1` run (`mise run tia:record` sets it). One file per test and device, `<out>/<device>/<test id>.json`:
//   { test, device, commit, incomplete?: [module], files: { path: { sha256, lines: [...] } } }
// keyed by the content hash of each covered file, so a later change can tell a test whose files are unchanged from one to rerun. Never committed.
//
//   node tools/devtools/coverage_map.ts [DIR...] [--out DIR]
//
// DIR: where the raw files are (default `dist/coverage`, where an Nx run puts them). --out: default `out/coverage-map/<worktree name>` (tools/nx/tia/map-files.ts: `out/` is shared by the lanes, so each keeps its own map). The map is updated per test:
// a test this run recorded gets its entry replaced, a test it did not (a failed or partial gate, a cached task that holds no coverage) keeps the
// entry it had, and an entry is dropped only when its test file no longer exists in the repository. The code of the first boot and init is in a map
// only when the test's load missed the snapshot (`start_used: cold`); a restored start records what runs after it.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { mapDir } from '../nx/tia/map-files.ts';
import { CliArgs } from './coverage/cli-args.ts';
import { deviceLines } from './coverage/device-lines.ts';
import { ensureLineTables } from './coverage/line-tables.ts';
import { readProfiles } from './coverage/profiles.ts';
import { reportTools } from './coverage/tools.ts';

const root = fs.realpathSync(path.resolve(import.meta.dirname, '../..'));
const args = new CliArgs(process.argv.slice(2));
const out = path.resolve(root, args.option('--out', mapDir(root)));
const dirs = (args.rest.length ? args.rest : ['dist/coverage']).map((d) => path.resolve(root, d));
const maps = path.resolve(root, 'dist/modules');

const missing = dirs.filter((d) => !fs.existsSync(d));
if (missing.length) {
  console.error(`coverage map: no ${missing.join(', ')}: nothing was recorded (mise run tia:record records)`);
  process.exit(1);
}

const { cases, ships } = readProfiles(dirs, reportTools(root, maps));
if (cases.length === 0)
  throw new Error(`no raw coverage files under ${dirs.join(', ')} (mise run tia:record sets DIGI_COVERAGE=1)`);
const linesDir = path.join(out, '.lines');
ensureLineTables(
  root,
  linesDir,
  cases.flatMap((c) => [...c.insns.keys()].map((module) => ({ module, device: c.device }))),
  maps,
  [...new Set([...ships.values()].map((f) => path.dirname(f)))],
);
const device = deviceLines(cases, {
  linesDir,
  mapFile: (dev, module) =>
    /^runtime-[0-9a-f]{8}$/.test(module)
      ? (ships.get(module.slice(-8)) ?? '')
      : path.join(maps, dev, `${module.split('/').at(-1)}.addrmap.json`),
});

// A runtime or module with no line table (a runtime's image plan is gone: a test that applies its own modules live keeps the plan in a run directory; a
// module the line tool could not read) leaves its code out of a test's lines. The entry says so (`incomplete`): a consumer must run such a test, never read its absent files as "does not touch them".
const noLines = new Set(device.withoutLines);
if (noLines.size)
  console.warn(
    `coverage map: no line table for ${[...noLines].join(', ')}: the tests that ran on them are marked incomplete (a runtime: its image plan under dist/bytes/images or runtime/core/build is missing, build the runtime; a module: patchkit lines made no table for it)`,
  );

// A table that places few of the instructions that ran is as silent as a missing one (the side build of a module reproduced little of its object):
// say so per module, so a map with a hole in it is not read as a map of untouched code.
const ranTotal = [...device.attribution.values()].reduce((n, a) => n + a.ran, 0);
const placedTotal = [...device.attribution.values()].reduce((n, a) => n + a.placed, 0);
console.log(
  `coverage map: ${placedTotal} of ${ranTotal} executed instructions have a source line (${ranTotal ? ((100 * placedTotal) / ranTotal).toFixed(1) : '0'}%)`,
);
const thin = [...device.attribution].filter(([, a]) => a.ran > 0 && a.placed / a.ran < 0.5);
if (thin.length)
  console.warn(
    `coverage map: under half of the executed instructions have a line in ${thin.map(([m, a]) => `${m} (${Math.round((100 * a.placed) / a.ran)}%)`).join(', ')}: their tables place few sections of the object (\`unmapped_sections\` in the table)`,
  );

const commit = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: root, encoding: 'utf8' }).stdout.trim();
const hashes = new Map<string, string | undefined>();
const hashOf = (file: string) => {
  if (!hashes.has(file)) {
    const abs = path.join(root, file);
    hashes.set(file, fs.existsSync(abs) ? createHash('sha256').update(fs.readFileSync(abs)).digest('hex') : undefined);
  }
  return hashes.get(file);
};

/** The id of a test: its file and name as a file name. */
const idOf = (file: string, test: string) => `${file}.${test}`.replace(/[^A-Za-z0-9._-]+/g, '_').slice(0, 200);

const tests = new Map<
  string,
  { test: string; device: string; lines: Map<string, Set<number>>; incomplete: Set<string> }
>();
for (const c of cases) {
  const id = `${c.device}/${idOf(c.file, c.test)}`;
  let entry = tests.get(id);
  if (!entry) {
    entry = { test: `${c.file} ${c.test}`, device: c.device, lines: new Map(), incomplete: new Set() };
    tests.set(id, entry);
  }
  for (const module of c.insns.keys()) if (noLines.has(module)) entry.incomplete.add(module);
  for (const [file, lines] of device.perCase.get(c) ?? []) {
    const into = entry.lines.get(file) ?? entry.lines.set(file, new Set()).get(file)!;
    for (const line of lines) into.add(line);
  }
}
// Entries of tests whose file is gone: the test files of the repository by stem, as the recorder names them.
const stems = new Set(
  spawnSync('git', ['ls-files', '*.test.ts'], { cwd: root, encoding: 'utf8' })
    .stdout.split('\n')
    .filter(Boolean)
    .map((f) => path.basename(f).replace(/(\.device)?\.test\.ts$/, '')),
);
let pruned = 0;
if (stems.size && fs.existsSync(out))
  for (const dev of fs
    .readdirSync(out, { withFileTypes: true })
    .filter((e) => e.isDirectory() && !e.name.startsWith('.')))
    for (const f of fs.readdirSync(path.join(out, dev.name)).filter((n) => n.endsWith('.json'))) {
      const file = path.join(out, dev.name, f);
      const stem = (JSON.parse(fs.readFileSync(file, 'utf8')) as { test?: string }).test?.split(' ')[0];
      if (stem && !stems.has(stem)) {
        fs.rmSync(file);
        pruned++;
      }
    }
let written = 0;
for (const [id, t] of tests) {
  const files: Record<string, { sha256: string; lines: number[] }> = {};
  for (const [file, lines] of [...t.lines].toSorted(([a], [b]) => a.localeCompare(b))) {
    const sha256 = hashOf(file);
    if (sha256 && lines.size) files[file] = { sha256, lines: [...lines].toSorted((a, b) => a - b) };
  }
  const target = path.join(out, `${id}.json`);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(
    `${target}.tmp`,
    JSON.stringify({
      test: t.test,
      device: t.device,
      commit,
      ...(t.incomplete.size ? { incomplete: [...t.incomplete].toSorted() } : {}),
      files,
    }),
  );
  fs.renameSync(`${target}.tmp`, target);
  written++;
}
console.log(`coverage map: ${written} tests updated, ${pruned} pruned -> ${path.relative(root, out)}`);
