// `mise run test:fanout -- [--map DIR] [--top N] [--json]`: for each source file changed in the last 90 days, how many device runs a change to it
// reaches through Nx and the device cache keys (the gate selects by folder, not by this; the coverage map's executed lines), weighted by commits touching it. Runs nothing, edits nothing.
// Method: one `nx affected --explain` against the empty tree (every file changed) gives the reasons of every task; the gate's own cut
// (explain.mjs `reachedTasks`) is walked once per distinct set of tasks that name a file, so the cost is the graph, not the file count.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEVICE_AFFECTED_TARGETS, readExplain, reasonsOf } from './explain.mjs';
import { diffArgs } from './lock-touched.mjs';
import { loadProjects } from './gate-selection.mjs';
import {
  byArea,
  CLASSES,
  DEVICE_RUN,
  executedFanOut,
  mappedAreas,
  nxFanOut,
  parseChurn,
  rows,
  summarize,
  table,
  THRESHOLDS,
} from './tia/fanout.ts';
import { mapDir, readMap } from './tia/map-files.ts';

const here = resolve(fileURLToPath(import.meta.url), '../../..');
const git = (...args) => execFileSync('git', args, { cwd: here, encoding: 'utf8', maxBuffer: 1 << 28 });

const explainAll = (base) => {
  const dir = mkdtempSync(join(tmpdir(), 'fanout-'));
  const file = join(dir, 'affected.json');
  try {
    execFileSync(
      'node',
      [
        'tools/nx/nx.mjs',
        'affected',
        ...diffArgs(base, undefined, here),
        '-t',
        DEVICE_AFFECTED_TARGETS,
        `--explain=${file}`,
      ],
      { cwd: here, stdio: 'ignore' },
    );
    return readExplain(file);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

const main = () => {
  const args = process.argv.slice(2);
  const opt = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
  const top = Number(opt('--top', 30));
  const entries = readMap(opt('--map') ? resolve(opt('--map')) : mapDir(here));
  if (!entries.length)
    throw new Error('no coverage map: pass --map DIR (out/coverage-map/<worktree> after mise run tia:record)');
  const churn30 = parseChurn(git('log', '--no-merges', '--since=30.days', '--name-only', '--pretty=format:'));
  const churn90 = parseChurn(git('log', '--no-merges', '--since=90.days', '--name-only', '--pretty=format:'));
  const tracked = new Set(git('ls-files').split('\n').filter(Boolean));
  const files = [...churn90.keys()].filter((f) => tracked.has(f));
  const emptyTree = git('hash-object', '-t', 'tree', '/dev/null').trim();
  const reasons = reasonsOf(explainAll(emptyTree));
  const nxRuns = [...reasons.keys()].filter((id) => DEVICE_RUN.test(id)).length;
  const nx = nxFanOut(reasons, loadProjects(here), files);
  const { byFile, runs } = executedFanOut(entries);
  // the map is recorded at one commit; a file added since is outside it, not unexecuted
  const existedAtMap = new Set(git('ls-tree', '-r', '--name-only', entries[0].commit).split('\n').filter(Boolean));
  const all = rows({
    files,
    nx,
    exec: byFile,
    execRuns: runs.size,
    nxRuns,
    areas: mappedAreas(byFile.keys()),
    churn30,
    churn90,
    existedAtMap,
  });
  const result = {
    method: `Nx: reachedTasks per file against the empty tree over ${reasons.size} tasks, ${nxRuns} device runs; executed: ${entries.length} map entries (${entries.filter((e) => e.incomplete?.length).length} incomplete) in ${runs.size} device runs (device/test file); churn: non-merge commits in the last 30 and 90 days; ${files.length} tracked files changed in 90 days; thresholds high ${THRESHOLDS.high}, low ${THRESHOLDS.low} of the runs, hot churn ${THRESHOLDS.hotChurn} commits in 90 days`,
    nxRuns,
    execRuns: runs.size,
    summary: summarize(all),
    areas: byArea(all),
    top: all.slice(0, top),
    all,
  };
  if (args.includes('--json')) return console.log(JSON.stringify(result, null, 2));
  console.log(
    `# Device-run fan-out\n\n${result.method}\n\nn/a: the map holds guest code only; the file is outside it, so its executed fan-out is unknown.\n`,
  );
  console.log(`## Top ${top} by Nx fan-out x churn (90 days)\n\n${table(result.top)}\n`);
  console.log('## Classes\n\n| class | files | weight | heaviest |\n| --- | ---: | ---: | --- |');
  for (const s of result.summary)
    console.log(`| ${s.class} | ${s.files} | ${s.weight} | ${s.top.map((f) => `\`${f}\``).join(', ')} |`);
  console.log(
    `\n## Where the weight sits (first two path segments)\n\n${result.areas.map(([a, w]) => `- ${a}: ${w}`).join('\n')}`,
  );
  void CLASSES;
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
