// `node tools/nx/overlap.mjs --gated <sha>`: does what landed on main since a branch's device gate overlap the branch's areas?
// The rule is docs/TESTING.md "Re-proving after main moves": overlap is the same Nx project (a service and a module are projects), or a
// shared interface touched on main. A file's project is its owner in Nx's project graph (the deepest project root, as the gate's
// ownership selection reads it; a dependent project is not "changed"); this adds no selection rule.
import { spawnSync } from 'node:child_process';
import { realpathSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ownerOf } from './device-owners.mjs';
import { loadProjects } from './test-subset.mjs';

/** The shared interfaces, the one list: a path under one of these is touched by every project that uses it. */
export const SHARED_INTERFACES = [
  'runtime/core/abi/',
  'runtime/core/abi.toml',
  'runtime/core/include/',
  'packages/runtime-abi/',
  'sdk/include/',
  'sdk/decl/',
  'ports/',
  'devices/',
  'packages/dk-session/',
  'packages/test-support/',
  'packages/emulator/',
];

const sharedOf = (files) =>
  SHARED_INTERFACES.filter((p) => files.some((f) => f === p.replace(/\/$/, '') || f.startsWith(p)));

/**
 * The verdict from the two sides: `mainProjects` and `mainFiles` landed on main since the gate; `branchProjects` and `branchFiles` are the
 * branch's own change. `deviceTargetsOf(project)` lists a project's device targets.
 * Returns `{ common, shared, reprove, targets }`: `reprove` is true on a common project or a shared interface touched on main while the branch changes any project.
 */
export const overlapReport = ({
  mainProjects,
  branchProjects,
  mainFiles,
  branchFiles,
  deviceTargetsOf,
  dependentsOf = () => [],
}) => {
  const branch = new Set(branchProjects);
  const common = [...new Set(mainProjects)].filter((p) => branch.has(p)).toSorted();
  const mainShared = sharedOf(mainFiles);
  const branchShared = sharedOf(branchFiles);
  // A shared interface touched on main reaches every project that uses it, so it counts against any branch that changes a project;
  // the branch's own touch of one is listed for the reader.
  const shared = mainShared;
  const reprove = common.length > 0 || (shared.length > 0 && branchProjects.length > 0);
  const named = common.length ? common : [...new Set(branchProjects)].toSorted();
  // the device tests of a project that depends on a named project count too (a test project names the module it tests)
  const users = (p) => [p, ...dependentsOf(p)];
  const targets = reprove
    ? [...new Set(named.flatMap((p) => users(p).flatMap((u) => deviceTargetsOf(u).map((t) => `${u}:${t}`))))].toSorted()
    : [];
  return { common, shared, branchShared, reprove, targets };
};

export const reportLines = (r, { base, gated }) => [
  `overlap: gated ${gated}, main moved since ${base}`,
  `overlap: shared interfaces touched on main: ${r.shared.join(' ') || 'none'}; on the branch: ${r.branchShared.join(' ') || 'none'}`,
  `overlap: projects in both: ${r.common.join(' ') || 'none'}`,
  r.reprove
    ? `overlap: RE-PROVE the device tasks of ${r.common.length ? 'the common projects' : "the branch's projects (a shared interface moved)"}:`
    : 'overlap: none: the gate stands (merge on it plus green CI); test:integration reruns after any merge of main',
  ...r.targets.map((t) => `  ${t}`),
];

const git = (root, ...args) => {
  const done = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  if (done.status !== 0) throw new Error(`git ${args.join(' ')}: ${done.stderr.trim()}`);
  return done.stdout.trim();
};
const lines = (s) => s.split('\n').filter(Boolean);
const projectsOf = (files, projects) => [...new Set(files.map((f) => ownerOf(f, projects)?.name).filter(Boolean))];

const main = () => {
  const args = process.argv.slice(2);
  const i = args.indexOf('--gated');
  if (i < 0 || !args[i + 1]) {
    console.error('usage: node tools/nx/overlap.mjs --gated <sha> [--main <ref>]   (main defaults to origin/main)');
    process.exit(2);
  }
  const gated = args[i + 1];
  const j = args.indexOf('--main');
  const mainRef = j >= 0 ? args[j + 1] : 'origin/main';
  const root = resolve(fileURLToPath(import.meta.url), '../../..');
  const base = git(root, 'merge-base', gated, mainRef);
  const projects = loadProjects(root);
  const deviceTargets = new Map(projects.map((p) => [p.name, p.targets.filter((t) => t.startsWith('test-device'))]));
  const mainFiles = lines(git(root, 'diff', '--name-only', base, mainRef));
  const branchFiles = lines(git(root, 'diff', '--name-only', base, gated));
  const r = overlapReport({
    mainProjects: projectsOf(mainFiles, projects),
    branchProjects: projectsOf(branchFiles, projects),
    mainFiles,
    branchFiles,
    deviceTargetsOf: (p) => deviceTargets.get(p) ?? [],
    dependentsOf: (p) => projects.filter((q) => q.modulesUnderTest.includes(p)).map((q) => q.name),
  });
  console.log(reportLines(r, { base: base.slice(0, 9), gated: gated.slice(0, 9) }).join('\n'));
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) main();
