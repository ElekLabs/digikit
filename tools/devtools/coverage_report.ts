// The combined guest coverage report of device test runs (docs/TESTING.md "Coverage"): resolves and merges the per-test raw files (`*.raw.json`) that
// `DIGI_COVERAGE=1` runs write (tests/regression/runtime/coverage-recorder.ts) into totals per module, the functions each test ran and the
// functions that many tests run.
//
//   node tools/devtools/coverage_report.ts [DIR...] [--out DIR] [--min-tests N] [--top N]
//     [--lines DIR] [--maps DIR] [--host LEVEL=FILE.lcov]... [--baseline REGEX] [--min-unique N]
//
// DIR: a directory searched for `*.raw.json` and the ship maps beside them (default `out/coverage`; an Nx run's are under `dist/coverage/`).
// Writes `coverage.json` and `coverage.md` to --out (default the first DIR) and prints the Markdown.
//
// With the line tables of the modules (`--lines`: what `patchkit lines` wrote, default `<out>/lines`) it also writes the lines the guest code ran as
// lcov, `lcov/device.info` (test name `device`), `audit.json`, the audit of the tests in `coverage.md` and `audit.html`. `--host LEVEL=FILE` adds a
// tracefile of a lower level (`unit` or `integration`, e.g. `out/coverage/rust.lcov` of `mise run coverage`), written as `lcov/LEVEL.info`; the audit
// compares the device tests with them. `--maps`: where the module maps are (default `dist/modules`). docs/TESTING.md "Coverage".
import fs from 'node:fs';
import path from 'node:path';
import { aggregate, markdown } from './coverage/function-coverage.ts';
import { readProfiles, type CoverageCase } from './coverage/profiles.ts';
import { reportTools } from './coverage/tools.ts';
import { audit, auditHtml, auditMarkdown, type AuditCase } from './coverage/audit.ts';
import { CliArgs } from './coverage/cli-args.ts';
import { deviceLines } from './coverage/device-lines.ts';
import { mergeLcov, writeLcov } from './coverage/lcov.ts';
import type { LineSets } from './coverage/line-table.ts';

const args = new CliArgs(process.argv.slice(2));
const out = args.option('--out', '');
const minTests = Number(args.option('--min-tests', '5'));
const top = Number(args.option('--top', '30'));
const linesOption = args.option('--lines', '');
const maps = args.option('--maps', 'dist/modules');
const hostFiles = args.options('--host');
const baselineFiles = args.option('--baseline', '');
const minUnique = Number(args.option('--min-unique', '2'));
const [firstDir = 'out/coverage'] = args.rest;
const dirs = args.rest.length ? args.rest : [firstDir];

const root = fs.realpathSync(path.resolve(import.meta.dirname, '../..'));
const { cases, totals, ships } = readProfiles(dirs, reportTools(root, path.resolve(root, maps)));
if (cases.length === 0)
  throw new Error(`no raw coverage files under ${dirs.join(', ')} (run device tests with DIGI_COVERAGE=1)`);
const report = aggregate(cases, totals, minTests);
const target = out || firstDir;
fs.mkdirSync(target, { recursive: true });
fs.writeFileSync(path.join(target, 'coverage.json'), JSON.stringify(report, null, 1));
let md = markdown(report, top);
const linesDir = linesOption || path.join(target, 'lines');
if (fs.existsSync(linesDir)) md += lineCoverage(cases, ships, linesDir, target);
fs.writeFileSync(path.join(target, 'coverage.md'), md);
console.log(md);

/** The line coverage of the guest code and the host levels as lcov, and the audit of the device tests against them. Returns the Markdown of the audit. */
function lineCoverage(cases: CoverageCase[], ships: Map<string, string>, linesDir: string, out: string): string {
  const device = deviceLines(cases, {
    linesDir,
    // the runtime of an image is placed by its ship map
    mapFile: (dev, module) =>
      /^runtime-[0-9a-f]{8}$/.test(module)
        ? (ships.get(module.slice(-8)) ?? '')
        : path.join(maps, dev, `${module.split('/').at(-1)}.addrmap.json`),
  });
  const lcovDir = path.join(out, 'lcov');
  fs.mkdirSync(lcovDir, { recursive: true });
  fs.writeFileSync(path.join(lcovDir, 'device.info'), writeLcov('device', device.coverage));
  const lower = new Map<string, LineSets>();
  const relative = (file: string) => {
    const rel = file.startsWith('/') ? (file.startsWith(`${root}/`) ? file.slice(root.length + 1) : undefined) : file;
    return rel && !rel.startsWith('node_modules/') ? rel : undefined;
  };
  for (const level of new Set(hostFiles.map((h) => h.split('=')[0] ?? h))) {
    const files = hostFiles.filter((h) => h.startsWith(`${level}=`)).map((h) => h.slice(level.length + 1));
    const merged = mergeLcov(
      files.map((f) => fs.readFileSync(f, 'utf8')),
      relative,
    );
    fs.writeFileSync(path.join(lcovDir, `${level}.info`), writeLcov(level, merged));
    lower.set(
      level,
      new Map([...merged].map(([file, c]) => [file, new Set([...c.lines].filter(([, n]) => n > 0).map(([l]) => l))])),
    );
  }
  // a case that ran nothing in a module with a line table has no lines: it would only empty the baseline
  const auditCases: AuditCase[] = cases
    .filter((c) => c.insns.size > 0)
    .map((c) => ({
      device: c.device,
      file: c.file,
      test: c.test,
      startUsed: c.startUsed,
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
