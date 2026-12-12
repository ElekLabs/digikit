// The combined guest coverage report of device test runs (docs/TESTING.md "Coverage"): merges the per-test `dk.profile/1` files that
// `DIGI_COVERAGE=1` runs write (tests/regression/runtime/coverage-recorder.ts) into totals per module, the functions each test ran and the
// functions that many tests run.
//
//   node tools/devtools/coverage_report.ts [DIR...] [--out DIR] [--min-tests N] [--top N]
//     [--lines DIR] [--maps DIR] [--host LEVEL=FILE.lcov]... [--baseline REGEX] [--min-unique N]
//
// DIR: a directory searched for `*.profile.json` and `functions.json` (default `out/coverage`; an Nx run's are under `dist/coverage/`).
// Writes `coverage.json` and `coverage.md` to --out (default the first DIR) and prints the Markdown.
//
// With the line tables of the modules (`--lines`: what `patchkit lines` wrote, default `<out>/lines`) it also writes the lines the guest code ran as
// lcov, `lcov/device.info` (test name `device`), `audit.json`, the audit of the tests in `coverage.md` and `audit.html`. `--host LEVEL=FILE` adds a
// tracefile of a lower level (`unit` or `integration`, e.g. `out/coverage/rust.lcov` of `mise run coverage`), written as `lcov/LEVEL.info`; the audit
// compares the device tests with them. `--maps`: where the module maps are (default `dist/modules`). docs/TESTING.md "Coverage".
import fs from 'node:fs';
import path from 'node:path';
import { readProfiles } from './coverage/profiles.ts';
import { audit, type AuditCase } from './coverage/audit.ts';
import { auditHtml, auditMarkdown } from './coverage/audit-render.ts';
import { deviceLines } from './coverage/device-lines.ts';
import { readLcov, writeLcov, type Coverage } from './coverage/lcov.ts';
import type { LineSets } from './coverage/line-table.ts';
import { aggregate, markdown, type CoverageCase } from '../../tests/regression/runtime/coverage-report.ts';

const args = process.argv.slice(2);
const option = (name: string, fallback: string) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args.splice(i, 2)[1]!;
};
const options = (name: string): string[] => {
  const found: string[] = [];
  for (let i = args.indexOf(name); i >= 0; i = args.indexOf(name)) found.push(args.splice(i, 2)[1]!);
  return found;
};
const out = option('--out', '');
const minTests = Number(option('--min-tests', '5'));
const top = Number(option('--top', '30'));
const linesOption = option('--lines', '');
const maps = option('--maps', 'dist/modules');
const hostFiles = options('--host');
const baselineFiles = option('--baseline', '');
const minUnique = Number(option('--min-unique', '2'));
const dirs = args.length ? args : ['out/coverage'];

const { cases, totals } = readProfiles(dirs);
if (cases.length === 0)
  throw new Error(`no coverage profiles under ${dirs.join(', ')} (run device tests with DIGI_COVERAGE=1)`);
const report = aggregate(cases, totals, minTests);
const target = out || dirs[0]!;
fs.mkdirSync(target, { recursive: true });
fs.writeFileSync(path.join(target, 'coverage.json'), JSON.stringify(report, null, 1));
let md = markdown(report, top);
const linesDir = linesOption || path.join(target, 'lines');
if (fs.existsSync(linesDir)) md += lineCoverage(cases, linesDir, target);
fs.writeFileSync(path.join(target, 'coverage.md'), md);
console.log(md);

/** The line coverage of the guest code and the host levels as lcov, and the audit of the device tests against them. Returns the Markdown of the audit. */
function lineCoverage(cases: CoverageCase[], linesDir: string, out: string): string {
  const root = fs.realpathSync(path.resolve(import.meta.dirname, '../..'));
  const device = deviceLines(cases, {
    linesDir,
    mapFile: (dev, module) => path.join(maps, dev, `${module.split('/').at(-1)}.addrmap.json`),
  });
  const lcovDir = path.join(out, 'lcov');
  fs.mkdirSync(lcovDir, { recursive: true });
  fs.writeFileSync(path.join(lcovDir, 'device.info'), writeLcov('device', device.coverage));
  const lower = new Map<string, LineSets>();
  const relative = (file: string) => {
    const rel = file.startsWith('/') ? (file.startsWith(`${root}/`) ? file.slice(root.length + 1) : undefined) : file;
    return rel && !rel.startsWith('node_modules/') ? rel : undefined;
  };
  for (const level of new Set(hostFiles.map((h) => h.split('=')[0]!))) {
    const merged: Coverage = new Map();
    for (const spec of hostFiles.filter((h) => h.startsWith(`${level}=`))) {
      for (const [file, c] of readLcov(fs.readFileSync(spec.slice(level.length + 1), 'utf8'), relative)) {
        const into = merged.get(file) ?? merged.set(file, { lines: new Map(), functions: new Map() }).get(file)!;
        for (const [line, n] of c.lines) into.lines.set(line, Math.max(into.lines.get(line) ?? 0, n));
        for (const [name, f] of c.functions) into.functions.set(name, f);
      }
    }
    fs.writeFileSync(path.join(lcovDir, `${level}.info`), writeLcov(level, merged));
    lower.set(
      level,
      new Map([...merged].map(([file, c]) => [file, new Set([...c.lines].filter(([, n]) => n > 0).map(([l]) => l))])),
    );
  }
  // a profile written before the recorder kept instruction offsets has no lines: it would only empty the baseline
  const auditCases: AuditCase[] = cases
    .filter((c) => c.insns.size > 0)
    .map((c) => ({
      device: c.device,
      file: c.file,
      test: c.test,
      lines: device.perCase.get(c) ?? new Map(),
    }));
  const result = audit(auditCases, {
    minUnique,
    lower,
    baselineFiles: baselineFiles ? new RegExp(baselineFiles) : undefined,
  });
  fs.writeFileSync(path.join(out, 'audit.json'), JSON.stringify(result, null, 1));
  fs.writeFileSync(path.join(out, 'audit.html'), auditHtml(result));
  const missing = device.withoutLines.length
    ? `\nNo line table for: ${device.withoutLines.join(', ')} (\`patchkit lines MODULE --out ${linesDir}\`); their code is not in the line coverage (\`runtime-<image>\` is the resident runtime: \`patchkit lines --plan PLAN --out ${linesDir}\`).\n\n`
    : '\n';
  return missing + auditMarkdown(result, top);
}
