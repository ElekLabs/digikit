// The combined guest coverage report of device test runs (docs/TESTING.md "Coverage"): merges the per-test `dk.profile/1` files that
// `DIGI_COVERAGE=1` runs write (tests/regression/runtime/coverage-recorder.ts) into totals per module, the functions each test ran and the
// functions that many tests run.
//
//   node tools/devtools/coverage_report.ts [DIR...] [--out DIR] [--min-tests N] [--top N]
//
// DIR: a directory searched for `*.profile.json` and `functions.json` (default `out/coverage`; an Nx run's are under `dist/coverage/`).
// Writes `coverage.json` and `coverage.md` to --out (default the first DIR) and prints the Markdown.
import fs from 'node:fs';
import path from 'node:path';
import {
  aggregate,
  caseOfProfile,
  markdown,
  type CoverageCase,
  type FunctionTotals,
} from '../../tests/regression/runtime/coverage-report.ts';

const args = process.argv.slice(2);
const option = (name: string, fallback: string) => {
  const i = args.indexOf(name);
  return i < 0 ? fallback : args.splice(i, 2)[1]!;
};
const out = option('--out', '');
const minTests = Number(option('--min-tests', '5'));
const top = Number(option('--top', '30'));
const dirs = args.length ? args : ['out/coverage'];

function* walk(dir: string): Generator<string> {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

const cases: CoverageCase[] = [];
const totals: FunctionTotals = new Map();
for (const dir of dirs)
  for (const file of walk(dir)) {
    if (file.endsWith('.profile.json')) {
      const c = caseOfProfile(JSON.parse(fs.readFileSync(file, 'utf8')), path.basename(file).split('.')[0]!);
      if (c) cases.push(c);
    } else if (path.basename(file) === 'functions.json') {
      const device = path.basename(path.dirname(file));
      const into = totals.get(device) ?? totals.set(device, new Map()).get(device)!;
      for (const [module, names] of Object.entries(
        JSON.parse(fs.readFileSync(file, 'utf8')) as Record<string, string[]>,
      ))
        into.set(module, [...new Set([...(into.get(module) ?? []), ...names])].sort());
    }
  }
if (cases.length === 0)
  throw new Error(`no coverage profiles under ${dirs.join(', ')} (run device tests with DIGI_COVERAGE=1)`);
const report = aggregate(cases, totals, minTests);
const target = out || dirs[0]!;
fs.mkdirSync(target, { recursive: true });
fs.writeFileSync(path.join(target, 'coverage.json'), JSON.stringify(report, null, 1));
const md = markdown(report, top);
fs.writeFileSync(path.join(target, 'coverage.md'), md);
console.log(md);
