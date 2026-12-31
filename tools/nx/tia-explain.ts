// `mise run tia:explain -- --base SHA [--record FILE] [--map DIR] [--root WORKTREE] [--worktree]`: what test impact analysis (docs/TESTING.md "Test impact analysis") selects for
// the change from the map's commit `SHA` to HEAD, with the reason per device run. Runs nothing. `--record` is a gate's selection.json (default:
// the newest in out/runs/gate): its device runs are judged (keep or would skip) and the runs the map adds are listed; without one, only the
// runs the map reaches are listed. `--worktree` judges the uncommitted tracked changes instead of HEAD. `--base` defaults to the newest map commit that is an ancestor of HEAD.
import { readdirSync, readFileSync, realpathSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
// @ts-expect-error gate-selection.mjs is untyped JavaScript
import { loadProjects as untypedProjects } from './gate-selection.mjs';
import type { Reason, SelectedRun } from './tia/select.ts';
import { isOk, shadowSelection } from './tia/shadow.ts';

const loadProjects = untypedProjects as (root: string) => { name: string; targets: string[] }[];

const here = resolve(fileURLToPath(import.meta.url), '../../..');

const newestRecord = (root: string): { file: string; record: { deviceRuns?: SelectedRun[] } } | undefined => {
  const dir = join(root, 'out/runs/gate');
  try {
    for (const d of readdirSync(dir).toSorted().reverse()) {
      try {
        const r = JSON.parse(readFileSync(join(dir, d, 'selection.json'), 'utf8')) as { deviceRuns?: SelectedRun[] };
        if (r.deviceRuns?.length) return { file: join(dir, d, 'selection.json'), record: r };
      } catch {
        /* next */
      }
    }
  } catch {
    /* none */
  }
  return undefined;
};

const reasonText = (r: Reason): string =>
  ({
    'basic-check': 'basic device check always runs',
    wide: `select-wide ${r.class} file ${r.file}`,
    'no-map': 'no map for this test: wide',
    incomplete: `map incomplete (${(r.modules ?? []).join(' ')}): wide`,
    'stale-commit': 'map commit is not an ancestor of HEAD: wide',
    'st-unverified': 'Syntakt peer layout unverified: wide',
    'no-test-file': 'no test file in the target name: wide',
    'selection-reason': `selected by ${r.rule} with no file`,
    unmapped: `${r.file} is in no map (selected by ${r.rule}): wide`,
    'new-file': `${r.file} is new (selected by ${r.rule}): wide`,
    stale: `${r.file} changed since the map (before the base): wide`,
    changed: `${r.file} ${r.status === 'M' ? 'changed' : r.status === 'D' ? 'deleted' : r.status === 'R' ? 'renamed' : r.status}${
      r.lineLevel === undefined
        ? ' (no line data)'
        : r.lineLevel
          ? `, lines ${(r.lines ?? []).join(',')} run`
          : ', its changed lines were not run'
    } by ${r.test}`,
  })[r.kind] ?? r.kind;

const main = () => {
  const args = process.argv.slice(2);
  const opt = (name: string): string | undefined => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const rootArg = opt('--root');
  const root = rootArg ? resolve(rootArg) : here;
  const recordArg = opt('--record');
  const found =
    recordArg && recordArg !== 'none'
      ? { file: recordArg, record: JSON.parse(readFileSync(recordArg, 'utf8')) as { deviceRuns?: SelectedRun[] } }
      : newestRecord(root);
  // the universe of device runs is this checkout's graph; `--root` only moves the git and file reads
  const projects = loadProjects(here);
  const universe = projects.flatMap((p) =>
    p.targets.filter((t) => t.startsWith('test-device')).map((t) => `${p.name}:${t}`),
  );
  const mapArg = opt('--map');
  const env = mapArg ? { ...process.env, DIGI_COVERAGE_MAP: resolve(mapArg) } : process.env;
  const selected = found?.record.deviceRuns ?? [];
  const r = shadowSelection({
    root,
    selected,
    universe,
    base: opt('--base'),
    worktree: args.includes('--worktree'),
    env,
  });
  if (!isOk(r)) {
    console.log(`tia: ${r.status}`);
    return;
  }
  console.log(
    `tia: ${r.maps} maps (${r.incomplete} incomplete), base ${r.base.slice(0, 9)}, head ${r.head.slice(0, 9)}, ${r.changed} changed files (${r.typeOnly.length} type-only, ignored)`,
  );
  if (found) console.log(`tia: judging the ${selected.length} device runs of ${found.file}`);
  for (const w of r.wide) console.log(`  wide: ${w.file} (${w.class})`);
  for (const run of r.runs) {
    console.log(`  ${run.keep ? 'KEEP' : 'skip'} ${run.id}`);
    for (const reason of run.reasons.slice(0, 3)) console.log(`      ${reasonText(reason)}`);
  }
  for (const a of r.add) {
    console.log(`  ADD  ${a.id}`);
    for (const reason of a.reasons.slice(0, 3)) console.log(`      ${reasonText(reason)}`);
  }
  console.log(
    `tia: of ${selected.length} selected, keep ${r.keep.length}, would skip ${r.skip.length} (line level: ${r.skip.length + r.lineSkip.length}); the map adds ${r.add.length}. Nothing is skipped: shadow mode`,
  );
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
