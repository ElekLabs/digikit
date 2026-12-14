// The per-test coverage map (docs/TESTING.md "Coverage map"): which source files and lines each device test ran in our guest code, from the raw
// files of a `DIGI_COVERAGE=1` run (the full gate sets it). One file per test and device, `<out>/<device>/<test id>.json`:
//   { test, device, commit, files: { path: { sha256, lines: [...] } } }
// keyed by the content hash of each covered file, so a later change can tell a test whose files are unchanged from one to rerun. Never committed.
//
//   node tools/devtools/coverage_map.ts [DIR...] [--out DIR]
//
// DIR: where the raw files are (default `dist/coverage`, where an Nx run puts them). --out: default `out/coverage-map`. A device's directory is
// replaced as a whole, so a test that no longer exists leaves no entry. Code the snapshot restore skips (boot, init) is never in a map.
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { CliArgs } from './coverage/cli-args.ts';
import { deviceLines } from './coverage/device-lines.ts';
import { ensureLineTables } from './coverage/line-tables.ts';
import { readProfiles } from './coverage/profiles.ts';
import { reportTools } from './coverage/tools.ts';

const root = fs.realpathSync(path.resolve(import.meta.dirname, '../..'));
const args = new CliArgs(process.argv.slice(2));
const out = path.resolve(root, args.option('--out', 'out/coverage-map'));
const dirs = (args.rest.length ? args.rest : ['dist/coverage']).map((d) => path.resolve(root, d));
const maps = path.resolve(root, 'dist/modules');

const { cases, ships } = readProfiles(dirs, reportTools(root, maps));
if (cases.length === 0)
  throw new Error(`no raw coverage files under ${dirs.join(', ')} (the full gate sets DIGI_COVERAGE=1)`);
const linesDir = path.join(out, '.lines');
ensureLineTables(root, linesDir, new Set(cases.flatMap((c) => [...c.insns.keys()])));
const device = deviceLines(cases, {
  linesDir,
  mapFile: (dev, module) =>
    /^runtime-[0-9a-f]{8}$/.test(module)
      ? (ships.get(module.slice(-8)) ?? '')
      : path.join(maps, dev, `${module.split('/').at(-1)}.addrmap.json`),
});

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

const tests = new Map<string, { test: string; device: string; lines: Map<string, Set<number>> }>();
for (const c of cases) {
  const id = `${c.device}/${idOf(c.file, c.test)}`;
  const entry =
    tests.get(id) ?? tests.set(id, { test: `${c.file} ${c.test}`, device: c.device, lines: new Map() }).get(id)!;
  for (const [file, lines] of device.perCase.get(c) ?? []) {
    const into = entry.lines.get(file) ?? entry.lines.set(file, new Set()).get(file)!;
    for (const line of lines) into.add(line);
  }
}
for (const dev of new Set([...tests.values()].map((t) => t.device)))
  fs.rmSync(path.join(out, dev), { recursive: true, force: true });
let written = 0;
for (const [id, t] of tests) {
  const files: Record<string, { sha256: string; lines: number[] }> = {};
  for (const [file, lines] of [...t.lines].sort(([a], [b]) => a.localeCompare(b))) {
    const sha256 = hashOf(file);
    if (sha256 && lines.size) files[file] = { sha256, lines: [...lines].sort((a, b) => a - b) };
  }
  const target = path.join(out, `${id}.json`);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(`${target}.tmp`, JSON.stringify({ test: t.test, device: t.device, commit, files }));
  fs.renameSync(`${target}.tmp`, target);
  written++;
}
console.log(`coverage map: ${written} tests -> ${path.relative(root, out)}`);
