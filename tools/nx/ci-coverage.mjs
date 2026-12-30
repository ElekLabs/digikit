// What CI runs for a pull request, so what level `all` of the gate does not run again (docs/TESTING.md "What test:all leaves to CI").
// The names are those of .github/workflows/ci.yml; whatever this file cannot say CI runs stays local.
//
// The project tags that keep tasks local, each with its reason in the project.json that sets it:
//   integration-local  CI runs the level `test` of the project, not its integration tests
//   rust-local         CI runs nothing of the crate (it needs the generated core or the desktop libraries); set by tools/nx/cargo.mjs
//   test-local         CI does not run all of the project's tests (skipped on a runner, or macOS code): all its tests run here

/** The checks of a pull request that must have passed: the job `test` and both parts of the job `integration`. */
export const CI_CHECKS = ['test', 'integration (host)', 'integration (rust)'];

// What `integration (host)` runs, and the project it excludes by name.
const HOST_PART = ['workbench-ts-check', 'repo-check', 'catalog-check', 'test-host-integration'];
const HOST_PART_SKIPS = ['control-client'];
// Of the level `test`: its Python tests skip on a runner without the native library, firmware or a toolchain.
const SKIPPING = ['python-tests'];

/**
 * Whether CI runs `target` of the project. `testTargets`: what the level `test` names. `integration` is false when the job
 * `integration` may select less than the gate does (a lock or root manifest change: it runs `affected --base`, lock-touched.mjs).
 */
export const ciRuns = ({ name, tags = [] }, target, { testTargets, integration = true }) => {
  const has = (tag) => tags.includes(tag);
  if (has('rust-local') || (has('test-local') && target.includes('test'))) return false;
  const ownCrate = integration && has('rust') && !has('integration-local');
  if (target === 'rust-tests') return has('rust-cached') || ownCrate;
  if (target === 'rust-tests-integration') return ownCrate;
  if (HOST_PART.includes(target)) return integration && !has('integration-local') && !HOST_PART_SKIPS.includes(name);
  return testTargets.includes(target) && !SKIPPING.includes(target);
};

/**
 * The `targets` that are left to run here, in as few `nx affected` calls as their projects allow: `{ targets, only }`, where
 * `only` names the projects to keep and is undefined when CI runs none of those targets. `left`: the targets CI runs for some
 * project.
 */
export function ciSplit(targets, projects, options) {
  const groups = [];
  const left = [];
  for (const target of targets) {
    const have = projects.filter((p) => p.targets.includes(target));
    const here = have.filter((p) => !ciRuns(p, target, options)).map((p) => p.name);
    const there = have.map((p) => p.name).filter((name) => !here.includes(name));
    if (there.length) left.push(here.length ? `${target} (part)` : target);
    if (have.length && !here.length) continue;
    // one call serves two targets when neither wants a project that CI covers for the other
    const fits = (g) => !here.some((n) => g.there.has(n)) && !there.some((n) => g.here.has(n));
    const group = groups.find(fits) ?? { targets: [], here: new Set(), there: new Set() };
    if (!groups.includes(group)) groups.push(group);
    group.targets.push(target);
    for (const name of here) group.here.add(name);
    for (const name of there) group.there.add(name);
  }
  return {
    left,
    calls: groups.map((g) => ({ targets: g.targets, only: g.there.size ? [...g.here].toSorted() : undefined })),
  };
}

// A crate split off another one sits beside it, its folder name starting with the other's (packages/patchkit-build).
const ownsFile = (root, file) => [`${root}/`, `${root}-`].some((prefix) => file.startsWith(prefix));

/**
 * The projects whose `rust-tests-stock` level `all` runs: CI runs the rest of their integration tests, and a changed file is in
 * their folder or in the folder of a crate split off them.
 */
export const stockOwners = (projects, files, options) =>
  projects
    .filter((p) => p.targets.includes('rust-tests-stock') && ciRuns(p, 'rust-tests-integration', options))
    .filter((p) => files.some((file) => ownsFile(p.root, file)))
    .map((p) => p.name);
