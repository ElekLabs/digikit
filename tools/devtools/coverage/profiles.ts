// The per-case `dk.profile/1` files and the `functions.json` lists that `DIGI_COVERAGE=1` device runs write (tests/regression/runtime/coverage-recorder.ts).
import fs from 'node:fs';
import path from 'node:path';
import {
  caseOfProfile,
  type CoverageCase,
  type FunctionTotals,
} from '../../../tests/regression/runtime/coverage-report.ts';

function* walk(dir: string): Generator<string> {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else yield p;
  }
}

export function readProfiles(dirs: string[]): { cases: CoverageCase[]; totals: FunctionTotals } {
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

  return { cases, totals };
}
