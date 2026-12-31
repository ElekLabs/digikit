// The test level of every current Nx test target: `test` (hermetic, no firmware, no emulator), `integration` (real built
// artifacts or the SHARC-only rig, no firmware boot) or `e2e` (boots firmware in the emulator, or runs a scenario sweep over
// it). The table is data for the test ledger (tools/nx/test-ledger.mjs) and for the later renames of the targets into levels.
//
//   import { levelOfTarget, levelOfRust, TEST_LIKE } from './test-levels.mjs';
//
// `levelOfTarget(project, target)` gives `{ level, reason? }` or undefined for a target that is no test. A level of `unknown`
// carries a reason: a test-like target nobody has placed yet.
//
// The rule of the `test` level (`mise run test`): it runs on a clean runner with no firmware/, out/ data, dist/ artifact,
// emulator daemon or generated SHARC core. A test that needs one of them never sits in `test` behind a skip: it is in an
// `integration` target (a Rust crate: tools/nx/cargo.mjs `ARTIFACT_TESTS` and the crates left out of `HERMETIC`; Python:
// the pytest marker `integration`).

/** @typedef {'test'|'integration'|'e2e'|'unknown'} Level */

/** Exact target names (any project). */
export const TARGET_LEVELS = {
  // test: no device, no firmware
  'check-wasm': {
    level: 'test',
    note: 'cargo check of the crates the browser builds (tools/nx/wasm-crates.mjs, one call per group) for wasm32: a native-only use fails here, not in the integration build',
  },
  'test-host': { level: 'test', note: 'Vitest host projects (vitest.host/*.json)' },
  'test:host': { level: 'test', gate: 'script', note: 'workspace script: the host Vitest projects' },
  'python-tests': {
    level: 'test',
    note: 'pytest files selected by tools.devtools.py_select, `-m "not integration"`: no firmware, out/ data or dist/ artifact',
  },
  'python-tests-integration': {
    level: 'integration',
    note: 'pytest tests marked `integration` (firmware, out/ data, built artifacts, daemons)',
  },
  'python-tests-integration-selected': {
    level: 'integration',
    note: 'the diff-selected pytest tests marked `integration`, without the gate file (uncached: the selection is the git diff)',
  },
  // gate checks that need the patchkit build (dist/patchkit)
  'objects-check': { level: 'integration', note: 'committed objects against their sources: needs the patchkit build' },
  'catalog-check': { level: 'integration', note: 'catalog against the module sources: needs the patchkit build' },
  'repo-check': { level: 'integration', note: 'repository checks that run patchkit' },
  // integration: real built artifacts or the rig, no firmware boot
  'workbench-ts-check': {
    level: 'integration',
    note: 'type-checks the TypeScript patchkit generates from a module Workbench declaration (needs the patchkit build)',
  },
  'test-assembly': { level: 'integration', note: 'host assembly tests of the runtime (cargo nextest, assembly_tests)' },
  'test-host-integration': {
    level: 'integration',
    note: 'host Vitest projects that read the stock image, the built plusdrive or the system package',
  },
  'test-host-c': {
    level: 'test',
    note: 'host Vitest tests that compile a module or runtime C file with cc (vitest.host/module-host-c.json): cc builds the code under test; no pack, no firmware, no built artifact',
  },
  'test-wasm': { level: 'integration', note: 'loads the real public/*.wasm' },
  // Nothing runs test-compile automatically (not the merge gate, not test:full): run it by hand with `pnpm nx:pilot run @digi/web:test-compile`.
  'test-compile': {
    level: 'integration',
    gate: 'toolchain',
    note: 'web-compile project: compiles real module sources on the WebAssembly toolchain (dist/gcc-wasm, tens of minutes cold, needs the native m68k toolchain)',
  },
  'test-dsp': { level: 'integration', note: 'module DSP checks on the SHARC-only rig' },
  'test-dsp-conformance': { level: 'integration', note: 'machine and effect contract checks on the SHARC-only rig' },
  'test-dsp-conformance-all-modules': {
    level: 'integration',
    gate: 'full',
    note: 'all-modules variant of test-dsp-conformance',
  },
  'rust-tests-integration': {
    level: 'integration',
    note: 'patchkit bins and tests/*.rs (read firmware only when run, not listed)',
  },
  'rust-tests-stock': {
    level: 'integration',
    gate: 'part',
    note: 'the tests/stock_*.rs of a crate alone: what levels `all` and `integration` run of rust-tests-integration (patchkit affected) when CI ran the rest',
  },
  // e2e: firmware in the emulator
  'test-device': { level: 'e2e', note: 'parent of the per-file device runs' },
  'test-device-full': { level: 'e2e', gate: 'full', note: 'tier:full device tests' },
  'test-conformance': { level: 'e2e', note: 'module load and registration on both devices' },
  'test-conformance-all-modules': { level: 'e2e', gate: 'full', note: 'all-modules variant of test-conformance' },
  stock: { level: 'e2e', note: 'stock-firmware oracles (tests/regression/dt2)' },
  'stock-all-modules': { level: 'e2e', gate: 'full', note: 'all-modules variant of stock' },
  fx: { level: 'e2e', note: 'gate-fx-dn2 scenarios' },
  'fx-no-aot': { level: 'e2e', note: 'gate-fx-dn2 scenarios without AOT' },
  'fx-dt2': { level: 'e2e', note: 'gate-fx-dt2 scenarios' },
  pins: { level: 'e2e', note: 'PCM pin scenarios (tests/scenarios/*.json)' },
  smoke: { level: 'e2e', note: 'patchkit smoke matrix' },
  card: { level: 'e2e', note: 'card checks' },
  'fast-roots': { level: 'e2e', note: 'fast-roots check on both devices' },
  'dt2-tone': { level: 'e2e', note: 'DT2 sample tone check' },
  'test:fx': { level: 'e2e', gate: 'script', note: 'regression script: fx-dn2 project' },
  'test:fx:dt2': { level: 'e2e', gate: 'script', note: 'regression script: fx-dt2 project' },
  'test:stock': { level: 'e2e', gate: 'script', note: 'regression script: stock project' },
  'test:runtime': { level: 'e2e', gate: 'script', note: 'regression script: runtime project' },
  'test:conformance': { level: 'e2e', gate: 'script', note: 'regression script: conformance project' },
  // fx tier sweeps: the quick tiers are in the merge gate, the sweeps run only in the full tier
  'tier-quick': { level: 'e2e', note: 'fx tier sweep, quick tier (DN2)' },
  'dt2-tier-quick': { level: 'e2e', note: 'fx tier sweep, quick tier (DT2)' },
  'tier-sweep': { level: 'e2e', gate: 'full', note: 'fx tier sweep, full tier (DN2)' },
  'dt2-tier-sweep': { level: 'e2e', gate: 'full', note: 'fx tier sweep, full tier (DT2)' },
  // test-like targets that are no test (`gate` says why the merge gate does not run them as a test target)
  'test:update': {
    level: 'unknown',
    gate: 'script',
    reason: 'regression script that rewrites the stock goldens (UPDATE_GOLDENS), not a test run',
  },
  'test-source': {
    level: 'unknown',
    gate: 'check',
    reason: 'check of the test-source pattern file (a static check run through lint), not a test',
  },
  'ports-test': {
    level: 'unknown',
    gate: 'build',
    reason: 'builds the port files with test hooks for device tests (a dependency of them), not a test',
  },
};

/** The closed set of `gate` reasons: each keeps an entry out of the merge gate. An entry has a level of test/integration/e2e or one of these. */
export const GATE_REASONS = {
  full: 'a full-tier variant, run by test:full',
  script: 'a workspace or regression script, no gate target',
  toolchain: 'needs a toolchain built from source; nothing runs it automatically',
  check: 'a static check reached through lint',
  build: 'a build another target depends on',
  part: 'a part of another target, which the gate names where only that part is needed',
};

/** Target families by pattern, first match wins (after TARGET_LEVELS). */
export const TARGET_PATTERNS = [
  [
    /^test-device(-all-modules|-full)?--/,
    { level: 'e2e', note: 'one device test file, one device run (--dt2, --dn2, --st) or file target' },
  ],
  [/^(dt2-)?tier-/, { level: 'e2e', note: 'fx tier sweeps' }],
];

/** Targets of a gate project that are tests although the name is generic: `project:target`. */
export const PROJECT_TARGET_LEVELS = {
  'gate-device-check-basic:device': {
    level: 'e2e',
    note: 'fixed cross-service basic device check (gate-device-check-basic)',
  },
  'gate-device-check-basic:harness-device-check': {
    level: 'e2e',
    note: 'reduced basic device check of an edit of the harness group: 4 device runs of the primary device',
  },
  'gate-device-check-basic:fx-track-ui-device-check': {
    level: 'e2e',
    note: 'device check of an edit of the fx-track-ui harness group: 4 device runs of the primary device',
  },
  'gate-device-check-basic:fx-pages-ui-device-check': {
    level: 'e2e',
    note: 'device check of an edit of the fx-pages-ui harness group: 3 device runs of the primary device',
  },
  'gate-device-check-basic:project-menus-device-check': {
    level: 'e2e',
    note: 'device check of an edit of the project-menus harness group: 3 device runs of the primary device',
  },
  'gate-device-check-basic:transfer-cli-device-check': {
    level: 'e2e',
    note: 'device check of an edit of the transfer-cli harness group: 2 device runs of the primary device',
  },
  'gate-fast-roots:fixtures': { level: 'unknown', reason: 'prepares the fast-roots fixtures, not a test' },
};

/** A target that looks like a test and is none of the above is reported as `unknown`. */
export const TEST_LIKE = /test|stock|smoke|pins|^card$|fast-roots|dt2-tone|^fx|conform|tier-|^device$/;

/**
 * Rust crates marked hermetic or lib-tested by the cargo plugin carry the tag `rust-cached`: their `rust-tests` read no firmware,
 * generated core, out/ or dist/ data. core/runtime carries the tag by hand (runtime/core/project.json). The other crates' `rust-tests`
 * are `integration`.
 */
export const levelOfRust = (tags = [], target = 'rust-tests') => {
  if (target === 'rust-tests-integration') return { level: 'integration' };
  return tags.includes('rust-cached')
    ? { level: 'test' }
    : {
        level: 'integration',
        note: 'crate is not hermetic in tools/nx/cargo.mjs: its tests read firmware, the generated core or out/ data',
      };
};

/** The level of a target of a project, or undefined when it is no test target. `tags` are the project's tags. */
export const levelOfTarget = (project, target, tags = []) => {
  // The level targets themselves (tools/nx/levels.mjs) are no-op parents: their cases are listed under the targets they depend on.
  if (LEVEL_NAMES.includes(target)) return undefined;
  const exact = PROJECT_TARGET_LEVELS[`${project}:${target}`];
  if (exact) return exact;
  if (target === 'rust-tests' || target === 'rust-tests-integration') return levelOfRust(tags, target);
  if (TARGET_LEVELS[target]) return TARGET_LEVELS[target];
  for (const [pattern, value] of TARGET_PATTERNS) if (pattern.test(target)) return value;
  if (TEST_LIKE.test(target)) return { level: 'unknown', reason: `no level assigned to target ${target}` };
  return undefined;
};

/** Level of a Vitest project of vitest.host.config.ts or tests/regression/vitest.config.ts: the Nx target it runs and its level. */
export const VITEST_PROJECTS = {
  // host config
  'sharc-rig-kit-integration': 'test-host-integration',
  'dsp-test-integration': 'test-host-integration',
  'dkglyph-integration': 'test-host-integration',
  'workbench-core-integration': 'test-host-integration',
  'regression-host-integration': 'test-host-integration',
  'control-client-integration': 'test-host-integration',
  'web-wasm': 'test-wasm',
  'web-integration': 'test-host-integration',
  'web-compile': 'test-compile',
  'module-rig': 'test-dsp',
  'module-pack-tests': 'test-host-integration',
  'module-generator-integration': 'test-host-integration',
  'module-host-c': 'test-host-c',
  'sharc-rig-conformance': 'test-dsp-conformance',
  // regression config
  stock: 'stock',
  runtime: 'test-device',
  proofs: 'proofs',
  conformance: 'test-conformance',
  'fx-dn2': 'fx',
  'fx-dt2': 'fx-dt2',
};

/** The Nx target of a Vitest project; the host projects not named above run under test-host. */
export const targetOfVitestProject = (name) => VITEST_PROJECTS[name] ?? 'test-host';

/** `proofs` has no Nx target: named sampler and DSP proofs that boot firmware, run by hand. */
export const EXTRA_LEVELS = {
  proofs: { level: 'e2e', note: 'named proofs (tests/regression/runtime/*.test.ts), no Nx target' },
};

export const LEVEL_NAMES = ['test', 'integration', 'e2e'];

/**
 * The test targets of the merge gate: every table entry with a level and no `gate` reason, in table order.
 * An entry with neither a level nor a `gate` reason, or a `gate` outside GATE_REASONS, throws: a target is never left out silently.
 */
export const gateTestTargets = (table = TARGET_LEVELS) => {
  for (const [target, entry] of Object.entries(table)) {
    if (entry.gate !== undefined && !(entry.gate in GATE_REASONS))
      throw new Error(
        `test-levels: ${target} has gate '${entry.gate}', not one of ${Object.keys(GATE_REASONS).join(', ')}`,
      );
    if (!LEVEL_NAMES.includes(entry.level) && entry.gate === undefined)
      throw new Error(`test-levels: ${target} has no level (test, integration, e2e) and no gate reason`);
  }
  return Object.entries(table)
    .filter(([, entry]) => LEVEL_NAMES.includes(entry.level) && !entry.gate)
    .map(([target]) => target);
};

// All-modules variants and device runs are reached through their parent target; regression scripts (`test:fx`) are no Nx test of the project.
const REACHED_THROUGH_PARENT = /-all-modules$|-full$|--|^test:/;

/**
 * The level target (`test`, `integration` or `e2e`) a target belongs to, or undefined: the level of the parent target of a
 * project, not of its full-input all-modules variants (`-all-modules`, `-full`) or per-file device runs (`--`).
 * The level targets of tools/nx/levels.mjs and the levels of tools/nx/gate.mjs take their members from here.
 */
export const levelNameOf = (project, target, tags = []) => {
  if (LEVEL_NAMES.includes(target) || REACHED_THROUGH_PARENT.test(target)) return undefined;
  const level = levelOfTarget(project, target, tags)?.level;
  return LEVEL_NAMES.includes(level) ? level : undefined;
};

/** Levels whose runs boot firmware or build artifacts: a run of such a target takes a heavy-run slot (tools/nx/bench-lock.mjs). */
export const HEAVY_LEVELS = ['integration', 'e2e'];

/**
 * The level a run of `target` has, parents and variants included (a per-file device run, `-full`, `-all-modules`, the level
 * targets themselves), or undefined for no test. Unlike levelNameOf this keeps no parent exclusion: it answers what the run costs.
 * `tags` are the tags of the project run (`rust-cached`: a hermetic crate's rust-tests are unit level).
 */
export const levelOfRun = (target, tags = [], projects = ['']) => {
  if (LEVEL_NAMES.includes(target)) return target;
  const levels = projects.map((project) => levelOfTarget(project, target, tags)?.level);
  const level = levels.find((l) => HEAVY_LEVELS.includes(l)) ?? levels.find((l) => LEVEL_NAMES.includes(l));
  return LEVEL_NAMES.includes(level) ? level : undefined;
};

/** Integration-level gate checks (`objects-check`, `catalog-check`, `repo-check`) are no test suites: the iteration tier runs them, so they stay light. */
const GATE_CHECK = /^(objects|catalog|repo)-check$/;

/** Whether a run of `target` is heavy: a device (e2e) target or an integration-level test suite, not a `*-check` gate target. */
export const isHeavyTarget = (target, tags = [], projects = ['']) =>
  !GATE_CHECK.test(target) && HEAVY_LEVELS.includes(levelOfRun(target, tags, projects));

// The shell commands of an Nx target: its `command`, its `commands` and the script a package.json target runs.
const commandsOf = (config) =>
  [
    config.options?.command,
    ...(config.options?.commands ?? []).map((c) => (typeof c === 'string' ? c : c.command)),
    config.metadata?.scriptContent,
  ].filter((c) => typeof c === 'string');

/**
 * Whether a shell command runs a test runner: a segment (split at `&&`, `||`, `;`, `|`) holds the program `vitest`, `pytest` or `nextest` as a word of its own
 * (`pnpm exec vitest`, `python -m pytest`), or `cargo` followed by `test` or `nextest` (toolchain and flags skipped). Words inside a path or a file name
 * (`check-vitest-host.mjs`, `--target-dir x/test`) do not match. A wrapper script that spawns a runner is not seen.
 */
export const runsTests = (command) =>
  command.split(/&&|\|\||;|\|/).some((segment) => {
    const words = segment.trim().split(/\s+/);
    return words.some(
      (w, i) =>
        ['vitest', 'pytest', 'nextest', 'cargo-nextest'].includes(w) ||
        (w === 'cargo' && ['test', 'nextest'].includes(words.slice(i + 1).find((x) => !/^[+-]/.test(x)))),
    );
  });

/**
 * The targets that run tests and have no place in the levels: no level of `levelOfTarget` (or a level `unknown` that names no `gate` reason).
 * Such a target is in no level run, so a merged change can break it unseen. `projects`: `{ name, tags, config }` of the Nx graph (`config`: target -> its configuration).
 * Returns `project:target` ids.
 */
export const unplacedTestTargets = (projects) =>
  projects.flatMap((p) =>
    Object.entries(p.config ?? {})
      .filter(([target, config]) => {
        if (!commandsOf(config).some(runsTests)) return false;
        const placed = levelOfTarget(p.name, target, p.tags ?? []);
        return !placed || (placed.level === 'unknown' && !placed.gate);
      })
      .map(([target]) => `${p.name}:${target}`),
  );
