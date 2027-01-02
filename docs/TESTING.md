# Tests

Day-to-day testing: the levels, the checks to run, the rules for tests and the gate, device-test iteration, fixtures and cache keys. While iterating run `mise run test:changed`; before merging run `mise run test:all` once (the merge gate). `mise run test:plan` explains the same selection and runs nothing. Other docs link here. Results of runs belong in `docs/findings/`, not here.

Plans: [test architecture](plans/test-architecture.md), [test speed](plans/test-speed.md), [test/build workflow](plans/test-build-workflow.md), [fast module and SDK iteration](plans/module-sdk-iteration.md).

Testing guides that live with their tool: [SHARC-only rig](../packages/sharc-rig/README.md); [rig kit, machine and FX conformance, sound checks](../packages/sharc-rig-kit/README.md); [SHARC matrix and A/B counts](PERF-MATRIX.md); [boot scenarios, memory audit, DSP budget gate](PATCHING.md#digikit-boot-scenarios); [SDK-surface coverage](../sdk/README.md#sdk-surface-coverage); [render cache](../tests/scenarios/README.md#render-cache); [AOT equality](../tests/regression/scenarios/README.md#aot-versus-interpreter-equality); [coverage](DEVELOPMENT.md#coverage); [desktop UI preview](DEVELOPMENT.md#desktop-ui-preview); [byte manifests](../tools/nx/README.md#byte-manifests-for-repository-moves); [lane cleanup](LANES.md); [the boot window](INSTRUMENTATION.md#the-boot-window); [test directories](LAYOUT.md#test-directories-and-harness).

## Test levels

A level says what a test proves. Firmware inputs, device version, cost and exclusive resources are execution requirements, not levels. A successful boot proves only what the run asserts. The level of every Nx target is one table, `tools/nx/test-levels.mjs`; the ledger prints the level of every case. The merge gate (CI, then `mise run test:all`) runs the union of the three levels: every table entry with a level and no `gate` field, plus the builds and checks that have no level. An entry the merge gate does not run carries `gate` with its reason; the allowed reasons are `GATE_REASONS` in `tools/nx/test-levels.mjs`. A new test target gets a level in the table and is in the gate with no further edit.

| Level | Rule | Command |
| --- | --- | --- |
| `test` | Unit: hermetic, no built artifact beyond the code under test, no firmware, no emulator. Includes the static checks (lint, format, clippy, types, Python checks). `rust-clippy` of the crates that link the generated core and of the desktop crate (tag `rust-local`) runs on a developer machine and not in CI. | `mise run test` |
| `integration` | Real built artifacts across a seam (assembly tests, wasm tests, module DSP checks on the SHARC-only rig, Rust integration tests), no firmware. | `mise run test:integration` |
| `e2e` | Boots firmware on the emulator (device tests, conformance, stock, scenarios, smoke), or sweeps scenarios over it; `dsp: 'link'` by default, `sharc` only with a reason, `zero` for no-DSP behaviour. | `mise run test:e2e` |

Timeouts follow the level: a `test` project keeps Vitest's 5 s default (a unit test that needs more does too much), and an `integration` project sets a hang-guard `testTimeout` of a few minutes in its `vitest.host/NAME.json` (hooks get the same), because real work under machine load is not a speed assertion.

`mise run test:all` is the merge gate's local half: of the union of the three plus the builds and checks of no level (pack, check, UI build), what CI did not run. The commands are `node tools/nx/gate.mjs --level test|integration|e2e|all`; `--tier` keeps working. `mise run test:plan -- --level e2e` explains one level. Every level that lints (`test`, `all`) also runs `nx run workspace:lint` whatever is affected, because the repo-wide checks hang off it and the root project owns only the files no project owns; where CI ran them, level `all` does not repeat them ([What test:all leaves to CI](#what-testall-leaves-to-ci)). A Rust crate that `tools/nx/cargo.mjs` does not mark hermetic is level `test?` (counted as `test`); `mise run test` runs only the cached crates.

The `test` level runs on a clean Linux runner (with `cc`) with no `firmware/`, no `out/` data, no `dist/` artifact, no toolchain, no emulator daemon and no generated SHARC core: `.github/workflows/ci.yml` runs it on every pull request and push to main (`DIGI_GATE_BASE` is the base commit, which `tools/nx/ci-base.mjs` names for each event: on a pull request the first parent of the merge commit; `DIGI_NX_REMOTE=0` and `BENCHLOCK=0` there, since no cache server or other build exists; `CI=true` makes the gate skip the cache server by itself). A test that needs one of those inputs is never in `test` behind a skip: it moves to an `integration` target (a Rust crate that says `"cache": false`, or its `tests/artifact_*.rs` and `tests/stock_*.rs` into `rust-tests-integration`; a Python test with `pytest.mark.integration`, run by `tools:python-tests-integration`; a Vitest file in a `*-integration` project of `vitest.host/`, run by `test-host-integration`; a host test that packs or simulates is an `integration` target; a host test that compiles C with `cc` is a `*.hostc.test.ts` file in the `module-host-c` project (each module's `test-host-c` target, level `test`: `cc` builds the code under test, no pack), 300 s hang guard, never a longer unit timeout or a retry).

**CI shards.** CI's `test` job is four parallel jobs, `test-shard (1/4)` to `test-shard (4/4)` (`.github/workflows/ci.yml`), and the required check `test` is a small job that is green only when all four and the `integration` job ([below](#integration-tests-in-ci)) are. Each shard runs `mise run test -- --shard N/4` (or `DIGI_GATE_SHARD=N/4`): the gate selects exactly as without the flag, then `tools/nx/shard.mjs` (the one owner of the split) keeps the tasks of its share and `tools/nx/shard-plan.mjs` plans it from the task graph; `tools/nx/gate.mjs` turns each gate command (kept as data: verb, targets, flags) into a `run-many` of the shard's projects. The cached Rust unit tests and the other tasks are split independently. An unreadable or malformed `--durations` file is an error (exit 2), never a per-shard fallback. A project's tasks stay together, so the builds they share (patchkit, the dkprof wasm) are made once per shard that needs them; every task is in exactly one shard, and the same inputs give the same split in every shard. Shard 1 also runs `workspace:lint` and the other tasks of the `workspace` project (the repo-wide checks; the project is pinned to shard 1); the host C tests (`test-host-c`) are tasks of the `test` level and are split over the shards like the others. A shard with no tasks says so and passes. `--explain` with `--shard` prints the shard's tasks (`gate: shard task PROJECT:TARGET`) and runs nothing; `mise run test -- --shard 2/4` runs one shard on your machine.

How the projects are spread. With recorded durations, projects go heaviest first to the lightest shard; the weight of a project is the time of its tasks plus the time of every task they depend on (the build dependencies are counted for each project that needs them, so a heavy shared build makes its consumers heavy: this is the simple version, it does not try to co-locate consumers), and a project with no record counts as the mean. Durations are read from `--durations FILE` (or `DIGI_GATE_DURATIONS`), an `nx-profile.json` of a gate run (`out/runs/gate/STAMP/`) or a JSON object of seconds per `project:target`. Nothing is picked up by itself: every shard must read identical inputs or the shards would not partition the tasks (a gate run finishing between two shards would change the split), and the per-shard caches differ. Without a file the split is the hash of the project name, which is what CI does. To balance CI by time, pass the same file to all four shards (for example one committed or downloaded before the matrix starts).

Caches. The four shards restore the same way as the single job did and save under per-shard keys (`rust-OS-HASH-shardN-SHA`, `nx-OS-shardN-SHA`), restoring first from their own shard's newest entry, then any shard's, then any Rust cache. Only a `push` to main saves them: a pull request or merge group run only restores, because four Rust entries per push would fill the 10 GB repo cache in about seven pushes and evict main's entries (least recently used first). A Rust build entry is about 320 MiB and an Nx entry 20 to 25 MiB (`gh cache list`, 2026-12), so main's four shards save about 1.3 GB per push to main; the 10 GB per-repo limit evicts the oldest entries first, and the shards' entries age out together. Revisit if the entry size grows to about 2 GB.

A mocked UI test, a preview or a daemon scenario is not app E2E coverage.

## Integration tests in CI

The CI job `integration` runs the integration tests that need no firmware, in the toolchain image, in two parts side by side (`host` and `rust`), affected against the same base as the shards, with the gate's file list (`tools/nx/lock-touched.mjs`, "Lockfiles" below). It uses no cache (the repository's cache limit is full with the shards' builds). No firmware and nothing derived from it goes to GitHub: the runner has no stock image, and the job sets `DIGI_REQUIRE_INPUTS=1`, so a test that asks for a missing input fails. The required check `test` waits for both parts. The weekly run and a manual run on `main` compare with the root commit, so both parts run everything, and a part that is skipped there fails the check. A manual run on another branch cannot run them (no job builds the objects of that branch), so it fails the check.

A test says by its name what keeps it on a developer's machine:

| Name | Meaning |
| --- | --- |
| `*.stock.test.ts` | needs a stock image; Vitest leaves it out when `CI` is set |
| `tests/stock_*.rs` (patchkit) | a test in the file needs a stock image; never in CI |
| `tests/artifact_*.rs` (patchkit) | needs something we build (objects, the ColdFire toolchain, the wasm), no firmware |
| project tag `integration-local` | the project's integration tests cannot run on a runner: a browser, the SHARC generated core, or stock images that the tests skip without, or no value there; `description` says which (`control-client`, which builds the emulator daemon, is excluded by name in `ci.yml`: device tests hash every file of its folder) |
| project tag `test-local` | unlike `integration-local`, CI still runs what it runs for the project; `mise run test:all` runs all of the project's tests again here, because CI's pass does not cover them: they skip on a runner, or the code is for macOS |

CI runs these, when their project is affected:

| Part | Runs |
| --- | --- |
| `host` | `workbench-ts-check`, `repo-check`, `catalog-check`, `test-host-integration` |
| `rust` | every Rust crate with integration tests: `tests/*.rs` and the binaries' tests without `stock_*`, and the uncached `rust-tests` |

A new crate is in the `rust` part by default. A crate whose integration tests cannot run on a runner has the tag `integration-local` in its `project.json`, with the reason in `description`. The job summary says how many tests ran. All other integration targets run on the Mac with `mise run test:integration`. CI builds the `rust` part at opt-level 1.

## What test:all leaves to CI

`mise run test:all` needs green CI on HEAD and does not run again what CI ran. It refuses, whatever the number of device runs, unless the conditions of [A big device run](#a-big-device-run) hold and the checks `test`, `integration (host)` and `integration (rust)` each passed (a skipped one, as on a change of the toolchain image, is not a pass). `tools/nx/ci-coverage.mjs` is the one place that says which task CI runs; it uses the job, target and tag names of `ci.yml`, so change both together.

| Left to CI | Stays local |
| --- | --- |
| `workspace:lint`, lint, format, clippy, types, `python-checks`, `check-wasm` | the crates tagged `rust-local` (CI runs nothing of them) |
| `test-host`, `test-host-c`, `rust-tests` | `python-tests`; projects tagged `test-local`; uncached `rust-tests` of an `integration-local` crate or of a folder that is no workspace crate |
| `workbench-ts-check`, `repo-check`, `catalog-check`, `test-host-integration` | projects tagged `integration-local` or `test-local`, and `control-client` |
| `rust-tests-integration` | the same, and folders that are no workspace crate (`core/runtime`) |

Everything else runs here as before: the device runs, `objects-check`, `port-verify`, the builds and packs, assembly, wasm, DSP and Python integration tests. CI has no stock images, so a crate with `tests/stock_*.rs` has a target `rust-tests-stock` that runs only those; CI never runs it, so `test:all` runs it whenever Nx says the crate is affected. Where integration is not left to CI, `rust-tests-integration` runs both kinds and `rust-tests-stock` is not run.

`test:all` also refuses a tree with untracked files that git does not ignore: CI never saw them. One known limit: a PR that gets a new base without a push keeps its old checks; the merge queue tests it again.

`test:all` leaves nothing out when CI's run says nothing about this one: `DIGI_DEVICE_RUN_OK` is set (CI is not asked), `DIGI_GATE_BASE` or `DIGI_GATE_HEAD` is set, the PR's base is not `main`, or it runs on a CI runner. The first and last lines of a run say what was left out; `test:plan` shows at its end what a green CI would leave out.

A test that lacks an input fails; it does not skip. The old exceptions keep their project local through `test-local`: `tests/regression/host/card-kit.test.ts` and `card-disk.test.ts` (plusdrive binary), `apps/desktop/ui/tests/preview/titlebar-clicks.test.ts`, `packages/emulator/live/src/sharc_capture_tests.rs` (native core or live pack), and the firmware tests in `packages/emulator/engine` and `boot` (both `integration-local`). The Python tests that skip keep `python-tests` local. `test-local` is also the tag of a project with macOS code or tests that CI, on Linux only, cannot run (`apps/desktop`, `dkmidi`, `live-audio`, `patchkit-build`). Its reason is in the `description` of its `project.json`.

`mise run test:integration` leaves out the same integration tasks and runs `rust-tests-stock` likewise. It asks nobody (no PR, no green CI, no clean tree), since people run it before they push, and its first and last lines say what CI will run on the PR, not that CI passed. It leaves nothing out with `-- --with-ci`, on a CI runner, with `DIGI_GATE_BASE` or `DIGI_GATE_HEAD` set, or for a change of the recipe of the toolchain image (CI then skips the job `integration`).

## Which check for which change

`mise run test:changed` decides for you (next section); this table is the reference for running one project's target by hand. Run `mise run test:all` once before merging; iteration checks do not replace it. Use the owner's explicit Nx target while iterating; do not use `--skip-nx-cache` to rerun a failure (Nx does not cache failures, and the flag reruns every dependency).

| Change | While iterating |
| --- | --- |
| Any change | `mise run test:changed` (the static checks and the changed projects' quick tests, plus the printed device command, when under 10 runs) |
| TS package, app or host helper | `pnpm nx:pilot run <project>:test-host` and `<project>:typecheck` |
| Web tests | `pnpm nx:pilot run @digi/web:test-host` (Vitest, no wasm); `@digi/web:test-host-integration` (real `public/*.wasm` and the patchkit command line, no firmware: `tests/*.wasm.test.ts`; CI runs it); `@digi/web:test-wasm` (the same on the stock images: `tests/*.stock.test.ts`) |
| Desktop UI or app | `pnpm nx:pilot run @digi/desktop:test-host`, `@digi/desktop:typecheck` (source and test types). `@digi/desktop:test-host-integration` (level integration: the preview in headless Chromium; menus, shortcuts, screen focus, dock, close question). `wb:preview` and `ui_shots.mjs` for pages ([desktop UI preview](DEVELOPMENT.md#desktop-ui-preview)) |
| Rust crate | `pnpm nx:pilot run <project>:rust-tests` |
| Runtime Rust and seams | `core/runtime:rust-tests` (level `test`: host units with no pack, firmware, generated core or daemon, one process each, cached; a new file read at run time goes into `rustTestSources`); `core/runtime:rust-tests-integration` (the same tests in one process, to find shared state); `core/runtime:test-assembly` (the real packed fixtures, service files, port file, runtime object and image info table through the boot's package graph, admission, role checks and installs; seconds, cached; a device without firmware is skipped) |
| Module DSP | `pnpm nx:pilot run <module-id>:test-dsp`; contract checks `<module-id>:test-dsp-conformance`, or `run-many -t test-dsp-conformance` (cached, on the SHARC-only rig). Kit host tests `@digi/sharc-rig-kit:test-host`; the writer of `dsp_cost_*` is `patchkit-tools uses set` ([rig kit](../packages/sharc-rig-kit/README.md#the-vitest-kit-packagessharc-rig-kit)) |
| C code | `mise run fmt:c` applies the pinned clang-format (`.clang-format`; generated files are in `.clang-format-ignore`); `fmt-check` fails on a difference |
| Python under `tools/` or `tests/` | `test`, then the named pytest files under `tests/<owner>/` (never a directory) and `mise run lint:py`; typed files are listed in pyproject `[tool.mypy] files` |
| Patchkit, ports | `test`; `patch:test --cell ...` for one smoke cell |
| Leaf module | `mise run module:check ID` (conformance and own tests; may build or emulate; not an all-module load proof) |
| Device tests of one module | `pnpm nx:pilot run <module-id>:test-device` (packs, CLIs and daemons are `dependsOn` targets built on demand into `dist/`; a bare `test-device` name, here and below, counts as many: [A big device run](#a-big-device-run), so while the code changes name the file targets of the next row) |
| One device test file | `pnpm nx:pilot run <project>:test-device--<file>--dn2`; DT2 at the end. After a shared edit (SDK, profile, patchkit, another core module) run uncached with the full tier: `DIGIKIT_TIER=full pnpm nx:pilot run <project>:test-device--<file>--dn2 --skip-nx-cache` |
| Loading one module | `pnpm nx:pilot run <module-id>:test-conformance` |
| Stock DT2 UI goldens | `mise run test:stock` |
| DN2 or DT2 FX sources and oracles | `mise run test:fx`, `mise run test:fx:dt2` |
| Runtime loader fixtures | `machines-lifecycle-tests:test-device` and `fx-lifecycle-tests:test-device` run the shared module lifecycle (load, init, parameter write, process, unload, reload) of a fixture machine and effect on both coupled devices; `core/runtime-service-tests:test-device` covers a zero-DSP service |
| Empty-store menu fixture | `core/digikit-menu-zero-tests:test-device` checks common menu navigation on both devices with zero DSP; `core/digikit-menu:test-device` keeps the coupled capacity checks |
| SDK UI fixture | `ui-demo-tests:test-device` exercises the `test/ui-demo` SDK UI controls on both devices with zero DSP |
| Public SDK headers | `sdk:test-host` and `ui-demo-tests:test-device`; add the runtime loader fixtures when load or ABI behaviour is affected |
| Framework module, runtime | `core/runtime:rust-tests` and `core/runtime:test-assembly`, then an acceptance owner's `test-device`; `test:plan` lists the affected consumers. The merge gate runs the device tests of the changed areas, the basic device check and `test-conformance` of every affected module. Every device test belongs to the full tier, at milestone merges on request |
| SHARC core or transpiler | regenerate the cores, then `test` |
| Emulator crates | `test`; the crates' Rust tests |
| PCM pins (`tests/scenarios/*.json`, device-test `<case>.pcm.json` pins, rig pins) | from the signal report ([PCM pins](#pcm-pins)); a change in how a module sounds goes to Em |
| Debugging one device test | `mise run dk:dev -- --test FILE --device dn2` (kept daemon, no fresh boot per run; not a proof, [Debugging a device test](#debugging-a-device-test-dkdev---test)) |
| Module, UI or runtime by eye | `mise run dk:dev -- ID --device dn2 --keys 'tap:...,shot:NAME'` writes `out/runs/devreload/<dev>/NAME.png`; iterate on DN2, check DT2 at the end. Not a proof ([Fast iteration](#fast-iteration-dkdev-and-reload)) |

**Host-proven UI paths.** A change only inside `packages/dkcontrols/src/`, `sdk/include/dk/ui/components/` and `metrics/`, `sdk/stories/`, `runtime/apps/ui-components/src/`, `runtime/core/menu-list/src/`, or to a `*_screen.c` of the menu or of a module (`modules/<kind>/<author>/<name>/src/c`), picks no device test and no basic device check: these paths are in `hostProven` of `tools/nx/runtime-areas.json` and their contract is host-side (unit tests at the owner, host stories with pixel goldens for dt2, dn2 and st, key-script stories).

## test:changed

`mise run test:changed` (`tools/nx/changed-tests.mjs`) is the iteration command. Against the merge base with `DIGI_GATE_BASE` (default `origin/main`) it

1. runs `node tools/nx/gate.mjs --level changed`: the affected lint, format, type and Python-check tasks of the `test` level, and of its affected quick tests (host, host C, Python and cached Rust unit tests) those of the changed folders ([below](#which-quick-tests-run-here));
2. plans the device runs the merge gate's selection picks (`gate-selection.mjs`: primary device, the basic device check, conformance), runs the rig preflight on them and prints the primary-device runs as ONE `pnpm nx:pilot run-many -t ... -p ...` command (`device proof now`), without running it. With 10 or more runs it prints no command, only that they run once at the end with `mise run test:all`, when the PR is up to date and CI is green, and that single tests can be named meanwhile. What only the merge gate adds (device runs of other devices, the basic device check) is one `at merge, the gate also runs:` line, information and not part of the iteration command.

It also names the affected `integration` targets it did not run (`core/scenarios:rust-tests`, `test-assembly`, `test-wasm`, ...) with the one `run-many` command that runs exactly those, as information like the `at merge` line and not a failure (one plain `nx affected` query without the device selection's cut: it may name too many, never too few; a failed query says so); `workspace:test-levels` (in `lint`) fails a target that runs cargo test, nextest, Vitest or pytest and has no level in `tools/nx/test-levels.mjs`.

It also runs `pnpm exec commitlint --from BASE --to HEAD` over the branch's commits (skipped when none are ahead), the check of CI's commits job: agent commits skip the commit-msg hook, so a non-conventional type such as `style(...)` otherwise reaches the PR. A failure prints the rejected modules under test on one line and fails the command.

Run the printed command at a milestone; 10 or more runs print none ([A big device run](#a-big-device-run)). The unit and static tasks print one line on a pass and only the failure blocks on a failure (`mise run test` keeps the full run summary). The preflight line (`rig preflight: N device runs, 0 problems`) must show 0 problems; a problem names the file, the device run and the fix. `mise run test:plan` narrates the same selection. The exit status is the unit tasks' status, or 1 when the preflight finds a problem.

### Which quick tests run here

`tools/nx/local-tests.mjs` chooses per changed file, among the quick test tasks that `nx affected` selects:

| Changed file | Runs here |
| --- | --- |
| `*.contract.test.ts` | `workspace:test-host` |
| any other `*.test.ts` or `*.test.mjs` | the quick tests of its own project |
| any other file | the quick tests of its own project, and the contract suites whose own inputs name its folder concretely |
| `.py`, and `tools/sharc_dev/sharc_core/` and `sharc_transpile/` | also `tools:python-tests` (py_select picks the files) |
| `*.md`, `docs/` | nothing |

A contract suite is a project with the tag `contract-suite` in its `project.json`: `@digi/dkstories` and `dkrt-service-suite`. A concrete input is one that does not start at the repository root with a wildcard or a brace set (`{modules,runtime,services}/**/src/**`, `**/*.ts`) and does not take a whole top-level area (`sdk/**/*`); `sdk/include/**/*` and `devices/*.toml` are concrete. Inputs reached through `^` or `dependentTasksOutputFiles` do not count. Only a failed query runs every affected quick test.

The rest is left to CI, which runs `mise run test` for every PR, so a break outside a project shows there and not here. The pass line counts the tasks, and the changed files that have no test of their own by folder; `mise run test` runs everything CI runs here:

```sh
mise run test:changed   # test:changed: 3 test tasks passed, 61 left to CI (mise run test runs them here); 8 changed files have no test of their own: ports/bindings (3), sdk/decl (5)
mise run test
```

To have a folder's change run a test here, move the test into the folder's project.

### A big device run

A launch that starts 10 or more device tests (`test-device*` targets) is refused unless the branch is ready (`tools/nx/device-ready.mjs`):

1. no tracked file has uncommitted changes;
2. an open PR (a draft counts) has HEAD as its head;
3. no first-parent commit of `origin/main` older than 24 hours is missing (checked after a fetch);
4. the required checks passed on that head.

A commit already in `origin/main` needs only condition 1. Fewer than 10 always start, and a GitHub that cannot be reached refuses. `mise run test:all` asks these conditions for any number of runs ([What test:all leaves to CI](#what-testall-leaves-to-ci)).

So the order is: iterate with `mise run test:changed` and at most 9 named device tests; finish the code, merge main, push, wait for green CI; run the device gate once; after a failure rerun the failed tests, fix, then run one last gate.

The launcher (`tools/nx/nx.mjs`) counts from the invocation, without reading the task graph: a `test-device--<file>--<dev>` target is one run and a `test-device--<dev>` target one per project in `-p`. It counts as many whatever the names do not say: no `-p`, a project pattern, a bare `test-device` or a `*-device-check` group. Cached replays count too. `mise run test:all` checks its own selection before the host checks; the full tier is refused when Nx is about to start the command that holds the device tests. `dk:dev --test` runs one file through Vitest and is not counted.

The hook (`tools/devtools/hooks/agent-guard.mjs`) asks Em before a command that sets `DIGI_DEVICE_RUN_OK` or starts Nx itself (`pnpm exec nx`, `npx nx`, `node_modules/.bin/nx`) with a test-device target.

Only Em gives an exception: `DIGI_DEVICE_RUN_OK="<reason>"` lets the run start and writes the reason into the run's record (`device-run-ok.json` in its run or trace directory, else under `out/runs/nx/`).

### Device window

While a device run or an audit holds the machine, the file `out/device-window` exists (create it with `touch out/device-window`, remove it when done; a worktree also sees the one in the main checkout). Then run only `node tools/nx/gate.mjs --level test`: `tools/devtools/hooks/agent-guard.mjs` blocks `mise run test:all` and `gate.mjs --level all` until the file is gone. The guard also blocks `run-many` or `affected` with a `test-device` target and no `-p` projects, and pytest on a directory.

## Rules for tests and the gate

The rules behind the short Checks section of AGENTS.md. Selection and cache detail: "Nx gate", "Gate selection" and "Nx cache".

**Merge gate.** `mise run test:all` is complete affected verification and the merge gate. Its device tests are selected by folder ([Device test selection by ownership](#device-test-selection-by-ownership)). **A change to a service does not run the device tests of the modules that use it.** CI runs the integration tests that need no firmware ([Integration tests in CI](#integration-tests-in-ci)). What it does not run (`core/runtime:test-assembly`, `@digi/web:test-wasm`, the module generator, the service packs, the Python and DSP rig tests, `stock_*`) runs before a merge when the change can affect it: `mise run test:changed` prints the affected integration tests and their command.

`affected` sees git changes only: after a change to untracked inputs (firmware, ready snapshots, override binaries) or to what `tools/nx/device-inputs.mjs` or `coupled-inputs.mjs` hash, run the named targets. When selection is unclear, run `mise run test:plan` first. A stack of PRs shares one subset gate and merges together; the PR quotes the gate's selected line.

**Cache keys.** Every device test file keys its cache on what the test loads, so a change that reaches it only through shared inputs replays its last result ("What a device test's cache key contains"). A test that reads a source file at run time lists it in its record's `sources`. A test that runs patchkit-tools imports `tests/regression/runtime/patchkit.ts`, which puts the patchkit key of its device in the key and sets `DIGI_PATCHKIT_LIVE`. `pnpm-lock.yaml` is no key input: the named input `jsToolchain` lists the npm packages that targets run as `externalDependencies`, and no device key holds a whole general settings file ("JS tool inputs and the Vitest project list"). Each Vitest project is its own file `vitest.host/NAME.json` named in its target's inputs.

**Layers.** Unit tests per component own logic and edge cases. Assembly tests (`core/runtime:test-assembly`, host, seconds) own the seams between separately built real artifacts: per seam one case that fits and one typical refusal; a case that starts to test logic is a unit test. Device tests own only what the firmware or hardware shows, and the record names that reason. Rules:

- (a) The gate runs the levels in order (unit, integration, then device) and a failing host task does not stop the device part (see "Host and device work overlap" below); no device target `dependsOn` `test-assembly`, so a device run reruns only what it uses.
- (b) A new service or runtime mechanism adds an assembly case before any device test. A review asks whether each assertion sits at the lowest layer that can see it. Logic in a device test is split into a unit or assembly test, and a change that touches an area splits that area's mixed device tests.
- (c) A test's setup files live in its own project, never in inputs that every device test hashes.
- (d) Generated artifacts get a consistency check run by a gate command (a committed object, ABI word or table against its source), and a build rule rebuilds whatever a changed input feeds.
- (e) A lane is host-green only when its assembly tests pass ("Assembly tests").

A change local to one owner runs that owner's device tests; a change to an input every device test reads runs the device tests of the changed behaviour plus the basic device check.

**Device tests.** They are TypeScript (Vitest) and live with the owner of the behaviour ([Test names and locations](#test-names-and-locations)), registered in the owning project's `runtimeAcceptance` metadata, which `tools/nx/plugins/device-targets.mjs` reads. Only stock-firmware oracles (`tests/regression/dt2`, `tests/regression/scenarios`) and the shared harness stay in `tests/regression`; `tests/regression/runtime` holds only shared harness helpers. A device test runs with `dsp: 'link'` unless it says otherwise (`DEFAULT_DSP` in `packages/test-support/src/emulator/dsp-mode.ts`; `resolveDsp` in `packages/test-support/src/session.ts` decides): the link responder acknowledges the code channel and runs no DSP code, so DSP-part services load at about the cost of a ColdFire-only run. A test that needs audio, PCM, a word the DSP wrote or a machine or effect module's DSP path passes `dsp: 'sharc'` with the reason in a comment beside it (the session throws on `pcm.*`, `dsp.*` (`dsp.peek` and `dsp.peek_word` answer on `link`) and `audio.*` calls without it); a test whose module under test is the absence of a DSP (a refusal, a ColdFire-only boot, a zero-mode fact) passes `dsp: 'zero'` with its reason beside it. The record's `dsp` field only sets the emulator core budget (`DIGI_EMU_DSP`); nothing checks it against the source. Tests that cut or tear the store (`upload-faults.device.test.ts`) run only with `DIGIKIT_TIER=full`: `DIGIKIT_TIER=full pnpm nx:pilot run core/runtime-transfer-tests:test-device--upload-faults`.

**A run that skips every test fails.** A `full: true` rig is skipped outside `DIGIKIT_TIER=full`, so a file that has nothing else waited for an emulator, proved nothing and was green. The reporter of the device projects fails such a run and names the file (`packages/test-support/src/test-events/empty-run.ts`). A file whose device has nothing to run (a `nothingHere` test: `skipEmptyHalf`, `describeOn`, a conformance cell without a module for the device), a `*.manual.device.test.ts` file, a `-t` name filter and the setup-only read audit still pass. A file with no normal-tier test on a device it has device runs for belongs in a test-only project tagged `tier:full`, with its own `runtimeAcceptance` record (the `full/` folders, `runtime/core/tests/capacity/inferred`): the merge gate has no run of it, the full tier and `module:check` run it.

Set up state directly (a session setup call or a fixture); drive the UI only where the UI is the subject of the test. A track that must play a run-time machine gets it from `setTrackMachine` (tests/regression/runtime/panel-waits.ts: the firmware's own kit commit awaited on SETUP_DONE; needs digikit/debug) or from a fixture project, not from the machine chooser; the chooser's own test per device (voice-path) is the one place that drives it (`pickSine`).

The Rust service and runtime tests see device addresses through `DevAddr` and the address map of `FakeCore` (`runtime/core/test-support/src/address_map.rs`): the contract runner treats a snapshot word as owner-relative exactly when the map says it lies in the owner, and two fresh starts give equal addresses. A test that keeps a service state on the host places it with `FakeCore::place`; a static of the image is placed on first use in that map (`DevAddr::of_static`; the statics are numbered by the order the map meets them, so a test's addresses depend on its own order only); a pointer nobody placed panics with its address. The ast-grep rule `tools/lint/rules/no-raw-device-address.yml` fails a pointer or function cast to an integer in `services/`, `runtime/core` and `runtime/platform`.

Device tests share their steps through the harness helpers instead of local copies: `expectRuntimeReady`; `rt.ui` for panel inputs and the waits after them (`until: { event | state | drained | ms }`); `rt.listen()` and `events.until(kind, match, { withinMs })` for waits on the runtime log; `pollUntil` for polls; `captureNote`; `drainInputs`; `runtime/fixtures.ts`. Clocks, `poll` and the restart wait live once in `packages/dk-session/src/waits.ts`, `emu-clock.ts` and `DkSession.waitForBoot/waitForRestart` (a session built with `emulatedOptions` or `wb`'s `connectEmu` waits and probes in emulated time). A wait ends on a firmware event or an authoritative readback of the exact state; never on a settle (a frame or a read that stops changing, a first non-empty read), a proxy (inputs drained, a view-stack depth or any change of the stack instead of the view's identity) or a duration. A fixed emulated time stays only when it is the workload (play 2 s of audio). Wall time only guards against a hang ("Waiting on runtime events"). The ast-grep rule `tools/lint/rules/device-wait-ends-on-state.yml` fails the settle and proxy patterns that show in the syntax and `node tools/nx/fixed-waits.mjs` ratchets the fixed times; both lists only shrink, and [the ledger](plans/ledgers/device-test-waits.md) holds every wait that remains, with its replacement.

**What a test tests.** Our functionality only: never tooling, task wiring, file or folder layout, generated-file freshness, CLI text, exact command argv, constants or data compared against themselves, or third-party behaviour. Such checks are gate commands, not test files. Python tests test Python tools. The Python scenario `tests/digikit/scenarios/upload-rust.toml` remains; `equiv-dyn-pluck` (same folder) is no test, only the input of `tools/devtools/sharc_matrix.py`; the patchkit smoke matrix stays Python (`gate-smoke`, `tools/patchkit/pk_harness.py`). A Python scenario is deleted once its TypeScript port passes on both devices ([ledgers](plans/ledgers/)).

**A reference never copies the code it judges.** It states the expected result from the definition alone: a model of the loop reader that repeated its modes and wrap rule shared three of its bugs.

**Fixtures and fakes.** Fixtures (`tests/fixtures/modules`, [Fixture table](#fixture-table)) are DRY: each contract feature has one canonical fixture, shared parts live in one source, and a variant exists only where a test needs a distinct module identity (a thin wrapper or a temporary-root build). Every test layer uses the same fixtures, so a real module needs no device test of its own when fixtures cover its features. Device-level fakes (a fake that answers the bytes a device would send, such as the preview's simulated runtime) model the real device: one simulated runtime answers for every host test and every preview target that needs a device, it answers every capability it advertises the way the runtime does (formats from `sdk/decl`), and the desktop preview uses the same fakes as the tests. A unit test's stub of one dependency (a session object with fixed `info` or `caps`) is not a device-level fake.

Host tests of TypeScript code that takes a `Session` use the fakes of `packages/test-support/src/fakes/` (import `@digi/test-support/fakes/<file>`, never the package index: they import `vitest`): `fake-session.ts` (`fakeSession(parts)`, the one cast, with getters kept live), `fake-clock.ts` (`fakeClock`: the status and `client.step` of an emulated clock for the wait API) and `fake-menu.ts` (`fakeMenu(words)`: a session that only reads guest words with `memPeek`). `packages/dk-session/tests/` keeps its own `FakeClock` and `FakeDebug`, because `test-support` depends on `dk-session`. A fake of the runtime-side session that device tests load (`tests/regression/runtime/trace-replay.ts`) stays inline: that file is imported by every device test, so a new import there re-keys them all.

**Iterating and merging.** Do not repeat passed checks without a new change or an unresolved concern. Do not run test directories, full tier sweeps, or smoke `--update` across all cells while iterating; the default test owns smoke coverage. When the wrong device tests run, move the code or the test; never add a selection rule. Preserve SHARC golden hashes for refactors; explain intentional updates. A PCM pin is set from a numeric report, never from a hash alone ([PCM pins](#pcm-pins)). C code is formatted with the pinned clang-format (`mise run fmt:c`).

**Caching.** The local `.nx/` cache is per worktree; module `test-device` and `test-conformance` (and other cached targets) also use the clone's shared remote cache (`tools/nx/remote-cache.mjs`; "Remote cache"). Before enabling or changing `cache: true`, read "Nx cache": inspect `pnpm nx:pilot show target inputs PROJECT:TARGET --json` / `--check PATH`, review source, dependency, output, toolchain and environment coverage, and prove invalidation and output restoration with scoped checks. For Cargo targets retain `node tools/nx/cargo-depfiles.mjs`. Emulator tier settings live in `config/emulator.json`; `tools/emulator/emulator_config.py` and `packages/test-support/src/emulator-config.ts` resolve them.

Wait without polling. Run a long command with a long tool timeout, up to 2 hours for a Claude Code session (`BASH_MAX_TIMEOUT_MS`). Claude Code moves it to the background after about 3 minutes and notifies you when it finishes: wait for that notification. Do not wait with `sleep`, `tail` or repeated log reads, and never use `tail -f`. If you stop early, stop what you started.

## Commands

Nx owns task selection and prerequisites; mise supplies thin entry points. The local plugins `tools/nx/modules.mjs` (module build and pack targets and patch-set inputs), `tools/nx/plugins/device-targets.mjs` (the per-file device and conformance targets, inferred from the device test records; registered through `modules.mjs`, one entry in `nx.json`) and `tools/nx/cargo.mjs` (Rust targets and path dependencies) discover projects without running Cargo; `nx.json` owns the shared inputs and target defaults; each owner's `project.json` supplies its explicit targets and overrides. The Nx tooling has no tests of its own (tests test functionality, not task wiring or layout): the gate commands `workspace:device-keys` (`tools/nx/check-keys.mjs`), `workspace:runtime-areas` (`tools/nx/check-areas.mjs`), `workspace:test-source`, `workspace:project-flow-ports` (`tools/nx/project-flow-ports.mjs`: the current slot byte of `project-flow.toml` against the port file), `workspace:env-registry` (`tools/nx/env-registry.mjs`: every `SHARC_*` and `DIGI_*` name in the sources is in `config/env-registry.json`), `workspace:windows-paths` (`tools/nx/windows-paths.mjs`: every tracked path can be checked out on Windows), `workspace:layercheck` (`tools/nx/layercheck.mjs`: the layer rules, docs/ARCHITECTURE.md, among them that no content module defines a function the system package serves as an import; `mise run check:layers` runs it), `arch-rules` (`tools/lint/arch-rules.mjs`, also in the pre-commit hook: among its ast-grep rules, `no-fat-inline` fails a `static inline` function of more than one statement in a UI or sample header), `workspace:fixed-waits`, `workspace:key-slots` (`tools/nx/key-slots.mjs`: `SLOTS` of `runtime/platform/input/keys/src/subscribers.rs` against `[limits] key_subscribers`) and `patchkit:repo-check` check the declarations against the repository, and `nx show target inputs PROJECT:TARGET --check PATH` answers whether one file is an input.
Device targets may build their declared packs, CLIs and daemons on demand; direct Vitest invocations
require those artifacts to exist already (see "Inputs").

`DIGI_GATE_BASE` defaults to `origin/main` (the local `main` branch is stale in lanes) and is exported so Nx and the Python selector compare the same base; use it rather than forwarding `--base`. `DIGI_GATE_BASE=HEAD mise run test:plan` inspects only uncommitted work; `mise run test:all -- --explain=/tmp/test-plan.json` saves Nx's selection reasons; for a proposed file run `pnpm nx:pilot affected --files=path/to/file -t TARGET --explain` (Nx rejects `--files` together with `--base`). The default gate requests affected module `pack` targets directly, even for a module with no device-test target; a `module.toml` edit also selects `patchkit:catalog-check` once.

TypeScript edits select TypeScript targets. An edit in `packages/workbench-core/src` or `ui` selects its own `test-host` and `typecheck`, `@digi/web:test-host`, `check`, `test-host-integration`, `test-wasm` and `build`, and the desktop `test-host`, `typecheck` (which includes the UI type check) and `build:ui` (both apps import it); an edit in `packages/workbench-core/tests` selects only its own two targets; an edit in `apps/web/src` selects the web targets and an edit in `apps/desktop/ui/src` only the desktop targets (the apps do not import each other). Neither selects a cargo, wasm-build, device or conformance target: `patchkit:wasm` reads the Rust crates, `digiemu-desktop:rust-tests` reads the crate and its Rust dependencies, and the desktop `test-host` reads its own `ui/`, the workbench-core sources, `dk-session`, `dkbs`, `devices/*.toml`, `modules/*/*/module.toml` and `config/emulator.json`. `@digi/web:test-host` runs the Vitest project `web-transfer` and does not load wasm; `@digi/workbench-core:test-host` runs the project `workbench-core` (the tests of the shared code and of the NodeHost, with temp folders and stand-in bridge programs). Tests that load the real `public/*.wasm` or compare it with the patchkit command line are two targets, which depend on `patchkit:wasm` (replayed from the cache unless a Rust input changed): `@digi/web:test-host-integration` (`tests/*.wasm.test.ts`, Vitest project `web-integration`; CI runs it) and `@digi/web:test-wasm` (`tests/*.stock.test.ts`, project `web-wasm`: they also need a stock image). A new test that needs the wasm or the command line is named `*.wasm.test.ts`, or `*.stock.test.ts` if it reads a stock image. The fake devices of the web tests (`FakeDevice`, `FakeDrive`, `FakeUpgrade`), the fake modules and the command-line helpers are in `apps/web/tests/support/`; the site's screenshot tools import them from there. The logic of the desktop Samples mode is tested in `packages/workbench-core/tests/samples-core.test.ts`; the upload engine is tested in `packages/workbench-core/tests/sample-upload.test.ts`.

Control-client, test-support, dk-session, desktop-host and regression-host targets use local result
caching; web-transfer and the per-module `test-host` targets remain uncached. tools/nx/modules.mjs infers, for each shipped module, a `test-host` target (host tests under `tests/`); tools/nx/plugins/device-targets.mjs infers a `test-device` target (its `tests/**/*.device.test.ts`, run with Vitest directly after its packs) and, for each shipped dynamic, service or `host` module, a `test-conformance` target (the shared conformance suite for that module). A project with several device test files has one cached target per file, `test-device--<file>`, and `test-device` is their no-op parent; a project with one file has only `test-device`. Tasks and Vitest workers follow the CPU budget below. Other Nx targets: `pack` (patchkit pack for each device, building stale module objects on demand, into `dist/modules/<device>/<leaf>.dkm`; only for the modules the gate packs, not for patched-in core modules or static fixtures), `pack-aliases` (renamed copies named by `runtimeAcceptance` aliases, same directory), `patchkit:cli` (`dist/patchkit/patchkit` and `dist/bytes/patchkit-test-<device>.key`) and `plusdrive-format:cli` (`dist/plusdrive/plusdrive`). Outputs go to `dist/`, never under `out/`. Shipped content modules (not `core/*`) depend on `core/runtime`; machines also on `core/rows` and `core/dsp-voice`, effects on `core/dynfx`. Cache use assumes a frozen installation; new test helpers, environment reads or external inputs need input and output review before cached results are relied on ("Nx cache"). The standalone runtime unit target remains uncached; all test-only device targets, including `core/runtime-tests`, are cached like other module device targets.
Plugin sources are not inputs of module device targets. A `runtimeAcceptance` record may set `dksampleWasm: true`
(depends on `dksample:wasm`) or `dkprofWasm: true` (depends on `dkprof:wasm`). A record with `oldestCoreImage: true` boots the oldest core image (rig option `oldestCore`; depends on `workspace:oldest-core-image`, [DEVELOPMENT.md](DEVELOPMENT.md#the-oldest-core-image)). Python tools need no record flag: list the `.py` tools a test runs in the record's `sources`. `tools/nx/py-imports.mjs` follows their `tools.*` imports (including function-local imports and `-m tools.x` strings) and hashes those files. Relative imports are not followed.

A `runtimeAcceptance` record of a device test of the runtime loading and lifecycle sets `firmwareOnly`: one line that names what only the firmware or hardware shows in its files (the rest is a unit or assembly test). Nothing reads it: it is the reason the test exists, kept next to the record (RC2 split, [ledger](plans/ledgers/device-test-inventory.md)).

| Command | What runs |
| --- | --- |
| `mise run test` | Level `test` (`gate.mjs --level test`): `nx affected` against `DIGI_GATE_BASE` (default `origin/main`) over `lint`, `fmt-check`, `rust-fmt`, `typecheck`, `check` (`@digi/web`: the types of the site and `apps/web/tests`; `sdk/design`: the glyphs), `python-checks`, `test-host`, `test-host-c` and `python-tests`, then `check-wasm` (a `cargo check` for wasm32 of the crates the browser builds (listed in `tools/nx/wasm-crates.mjs`), one cargo call per group as in `tools/nx/wasm.mjs`: `patchkit-wasm`, `dkupload` and `dksample` on `patchkit`, `dkprof`, `digi-wasm-core` without its `sharc` features, and `dkcontrols`), then the cached Rust unit tests (`rust-tests` of the projects tagged `rust-cached`: the crates cached as a whole, patchkit's library tests and `core/runtime`; a replay unless an input changed). Runs no module build, no firmware, no emulator; `objects-check`, `catalog-check` and `repo-check` are level `integration`. |
| `mise run verify` | Before a pull request: git hooks, fork base, commit messages and pull request scope, then level `test` ([DEVELOPMENT](DEVELOPMENT.md#before-a-pull-request)). |
| `mise run test:integration` | Level `integration`: `nx affected` over `test-assembly`, `test-wasm`, `test-host-integration`, `test-dsp`, `test-dsp-conformance`, `rust-tests-integration`, `python-tests-integration`, `python-tests-integration-selected`, `workbench-ts-check` and the patchkit checks `objects-check`, `catalog-check` and `repo-check` (a stale committed `.dko.json` fails `objects-check`). It leaves out what CI runs on the PR ([What test:all leaves to CI](#what-testall-leaves-to-ci)); `-- --with-ci` runs all of it. |
| `mise run test:e2e` | Level `e2e`: the device tests of the changed folders plus `gate-device-check-basic` (which runs `smoke`), the [suites](#suites) for a change of the emulator or of their files; `-- --all` runs every e2e target on every project. |
| `pnpm test:host` | The Vitest projects of `vitest.host/*.json` except `web-wasm` and `web-integration` (the Nx `test-host` set): control-client, test-support, dk-session, web-transfer, desktop-host, regression-host, module-tests, sdk-host, dkbs, module-ui. One worker by default; `-- --maxWorkers N` changes it. |
| `pnpm verify:host` | oxlint, Prettier check, host Vitest, typecheck of control-client, dk-session, test-support, regression and desktop. Stops at the first failure. |
| `pnpm --filter @digi/web test-wasm` | The Vitest project `web-wasm` (`tests/*.stock.test.ts`, 300 s limit per test). Needs `public/*.wasm`, the binaries, the module data and the stock images (`@digi/web:test-wasm` builds what is built). A missing one fails the test with the command that makes it; nothing skips on it. |
| `mise run lint:py` | `ruff check` and `ruff format --check` over the pyproject include list. |
| `mise run lint` | `lint:py`, `lint:rust`, `workspace:lint` (oxlint, ast-grep, architecture and layer checks), `pnpm fmt:check`. `lint:rust` runs `workspace:rust-fmt` (`cargo fmt --check` on every workspace crate except `dkfw`) and `rust-clippy` on every crate. `rust-clippy` is a target of every workspace crate, generated by `tools/nx/cargo.mjs`, and runs `node tools/nx/clippy.mjs CRATE`: `cargo clippy --no-deps --all-targets` on the crate (every target, so it is also the compile proof of the crate, and an edit of `periph` selects it for `digi-coupled`, `digi-control`, `digiemu-desktop` and the engine through the Nx graph). It is in `changed`, so `mise run test:changed` runs it for the affected crates and `test:all` for the merge. It is cached unless the crate says `"cache": false` (tools/nx/cargo.mjs): the inputs are those of their cached tests plus `tools/nx/clippy.mjs` and the crate's own baseline entry (`clippy.mjs --limit CRATE`, so a count change of another crate does not re-key it), and the target ends with `tools/nx/cargo-depfiles.mjs`, which fails when cargo read a file or variable that is not an input. A run above the baseline fails and is never stored. The other crates are uncached (cargo keeps its own check cache there): they read firmware, the generated core or `out/` data, or only their library tests are cached, so a hit would need every file they read at run time as an input. `digiemu-desktop` checks without the UI build: `tools/nx/clippy.mjs` points tauri's `frontendDist` at an empty directory through `TAURI_CONFIG`. A ratchet holds the crates that are not yet clean: `tools/nx/clippy-baseline.json` has the diagnostic count of each (the firmware runtime `dkrt-*`, `patchkit`, `sharc-rt`, `sharc-native`, `elektron-native-boot` and `dsp-quality`: a lint fix there can change built images or sound, so they are cleaned with image or PCM proof). A crate fails when its count is above its baseline, and a crate that is not listed must be clean; the failure prints each diagnostic as `file:line: lint: message`. The count only goes down: `node tools/nx/clippy.mjs --write [CRATE...]` rewrites the baseline from a run and refuses to raise a count unless `--allow-increase CRATE` names the crate. It needs clippy in the pinned toolchain: `rustup component add --toolchain 1.98.1 clippy` (CI adds it). The crates tagged `rust-local` (`sharc-native` and `sharc-rig` link the generated core, the desktop needs the system GUI libraries) are excluded in CI by `tools/nx/gate.mjs`. A crate that is a workspace of its own below `runtime/`, `services/` or `packages/` (a `[workspace]` in its Cargo.toml and a Cargo.lock beside it: the runtime's crate, its object crates, every service file crate, the scenarios; the generated `packages/service-declarations` has no lock and is out) gets its `rust-clippy` from that fact alone, on the project that holds it: `node tools/nx/clippy.mjs --own DIR...`, uncached, no ratchet. It fails on clippy's `correctness` and `suspicious` groups and on `unused_must_use`, and shows no other warning; `node tools/nx/clippy.mjs --fetch` downloads its dependencies (CI). These runs see only the host test build with default features: code under `cfg(not(test))`, `package-image`, `target_arch = "m68k"` and the `dn2` and `st` features of a service is not linted. `dkfw` is left out because its crate root is generated. Other generated files carry `#[rustfmt::skip]` on their `mod` line. A format change of `dkrt-sdk`, `dkrt-fit` or `dkheader` changes `source_sha256` in the committed `build/*.dko.json` objects, so rebuild them with `core/runtime:build-objects`. |
| `mise run test:pypy` | The SHARC core tests under PyPy 3.11. Slow. |
| `mise run test:stock` | Vitest project `stock` (`tests/regression/dt2`): DT2 1.17 zero-DSP goldens. Filters pass through. |
| `mise run test:fx` | Project `fx-dn2`: 61 quick assertions; `DIGI_FX_SWEEP=1` runs 191 across 134 scenarios. `DIGI_JOBS` bounds rendering. |
| `mise run test:fx:dt2` | Project `fx-dt2`: 135 quick assertions; `DIGI_FX_SWEEP=1` runs 146 across 60 scenarios. `DIGI_DT2_CARD` selects a prepared card image. |
| `pnpm nx:pilot run <module-id>:test-device` | The module's `*.device.test.ts` files (Vitest project `runtime`) with narrow keys (a file replays its last result after a change that reaches it only through shared inputs), after its packs, aliases and the plusdrive CLI are built into `dist/`. |
| `pnpm nx:pilot run-many -t test-conformance` | Project `conformance`: `tests/conformance/load-{dt2,dn2}.device.test.ts` on DT2 1.17 and DN2 1.12, once per eligible module (`DIGI_CONFORMANCE_MODULES` is set per module). |
| Other Nx gate targets | `patchkit:port-verify` (`dist/patchkit/patchkit --root . port verify firmware/*.syx`) hashes the bytes at every anchor of each committed port in the stock image it belongs to and compares them with the port's sha256, the check `apply` makes for the anchors a patch uses; it lists every difference (`dn2-1.12: anchor cf.draw.fn.x at 0x40115074: bytes hash 7694... but the port expects 0694...`), skips an image with no port and fails when a committed port has no image; nothing is resolved or booted, but it needs the images, so it is in no level and not in `changed`: it runs in the merge gate (run it by hand while editing a port; `port_resolve.py` regenerates ports and is not part of the gate); `patchkit:objects-check` fails when a core object (`{runtime,services}/**/build/*.dko.json`, the store's build of its committed sidecar) does not match its sources or is not in the canonical form (each object holds a source hash and its ISA record; fix: `patchkit build PATH` for the stale module path; CI publishes the object when the sidecar merges); `patchkit:catalog-check` validates every manifest and `requires`, that generation from the explicit core manifests equals a full scan, that the source hash of each service object and of the runtime object reads the `dkrt-abi` boundary files, and that every record kind has an owner rule in `record_rules`; `patchkit:repo-check` runs `patchkit gen --check` (every generated file is current, the row layouts of `core/rows` equal the `.equ` offsets of `params.s` and the machine hooks), `patchkit-tools service-check` over `services/*/dks`, `owners` over the runtime object (every item has an owner in `runtime/core/owners.toml`); these were Rust tests before and are commands now; it ignores the content-module cache. CI (job `objects`) also runs `patchkit build --check-hash --tree runtime|services` on the merge ref: it compares the committed sidecar of every Rust and DSP core object with the hash of the sources now, with no compiler (stable Rust builds patchkit; the ColdFire C and assembly objects, whose hash reads the compiler, stay with `objects-check`), and names each stale module. The sidecars merge without text conflicts: `.gitattributes` gives them the merge driver `generated-object`, which keeps one side, and `objects-check` then fails until they are rebuilt. `tools/devtools/worktree-setup.sh` sets the driver; in a clone without a lane run `git config merge.generated-object.driver true` once. `digi-control:daemons` builds the daemons and writes `dist/daemons.json`; device helpers read it when `DIGI_EMUD_*` is unset. `digi-coupled:build` and `build-dt2` build the coupled emulator. `patchkit:wasm` builds the patchkit, dkupload and dksample Wasm into `apps/web/public/`; its inputs are the Rust crates of patchkit (and the build files), not TypeScript. `@digi/web:patchkit-wasm` is its no-op alias, and the web `test-wasm` and the workbench depend on it. `workspace:lint` and `workspace:fmt-check` run `pnpm lint` and `pnpm fmt:check`. Project `regression`: `test:stock` depends on `daemons`, `test:fx` and `test:fx:dt2` on the coupled builds; `test:fx-no-aot` runs `test:fx` in the no-AOT configuration. Project `digiemu-desktop`: `rust-tests` runs the app crate tests (inputs are the crate and its Rust dependencies). Owner projects `tools`, `devices`, `sdk` and `tests` own the paths no other project owns; `tools` carries `python-checks` and `python-tests`. The firmware suites live in `packages/emulator/tests/firmware/` and, for the rest, in `tools/gate/` (see "Nx gate"). |
| `mise run module:check ID` | Machine/effect conformance and own Python tests, then the module-owned Nx device runs (uncached, `DIGIKIT_TIER=full`; 10 or more are refused before anything runs unless the branch is ready, [A big device run](#a-big-device-run)). May build or emulate; size/fit follows both. Not an all-module load proof. |
| `mise run module:audit NAME` | ColdFire memory audit of one run-time module. |
| `mise run lfo:report -- <author/name> [--device dn2\|dt2]` | Output report of an LFO shape module: fit of the measured LFO output against each declared table, swing, verdict, SVG plots. Not a test, no gate (sdk/templates/lfo-shape/README.md "Output report"). |
| `mise run patch:test` | Smoke tour over `tests/patchkit/smoke/matrix.toml` (`-- --cell dt2-1.17:core/fx`, `-- --update`). |
| `mise run patch:proofs` | Every emulator proof on its quick tier. |
| `mise run dev:plusdrive-check` | The firmware's own view of an image built from a folder (about 1 min). |
| `mise run scenario NAME` | Replays one headless scenario. |
| `mise run scenario:all` | Every DN2 scenario; fails when a pinned PCM hash differs. |
| `mise run test:slow` | `test_outcomes run --check` over `tests` with `--slow` and a one-hour per-file timeout, then `uv run python -m tools.emulator.coupled gates`. |
| `mise run test:quick` | Launcher, PGO, target and coupled-tool tests, then `coupled test-quick`. |
| `mise run test:all` | Complete affected verification and merge gate (`gate.mjs --level all`): `nx affected` against `DIGI_GATE_BASE` (default `origin/main`), then the device tests of the changed folders. |
| `mise run test:plan` | The `affected` selection of all gate targets, device and conformance included, with native Nx `--explain`; no tasks execute. `-- --level test|integration|e2e|all` picks the level. |
| `mise run test:full` | Every gate target on every project, plus `tier-sweep` and `dt2-tier-sweep`; device tests run as `test-device`; it always runs uncached with `DIGIKIT_TIER=full`. It runs only when Em asks for it. A merge needs the merge gate in AGENTS.md "Checks": `mise run test:all` plus the static checks, or, when a change reaches most device tests through a shared input, a named device subset on DT2 and DN2 (one gate for a stack of PRs). |
| `mise run clean:runs` | Lists old `digi-*` run directories under the temp dir (older than 24 h, not used by a running `digi-emud` or node process) and orphan `digi-emud` processes; `-- --yes` deletes the directories, `-- --hours N` sets the age. It never kills a process. A Session refuses to start with less than 5 GB free (`DIGI_MIN_FREE_GB` overrides). |

`pnpm lint` runs oxlint with `--type-aware` (oxlint-tsgolint reads the nearest `tsconfig*.json`, which is why the cached `lint` target hashes them). Type-aware rules that are on: `no-floating-promises`, `no-misused-promises` (void-return checks off for arguments), `await-thenable`, `no-base-to-string` (a caught value becomes text with `errorText` from `@digi/error-text`; a field of a known type is narrowed or defaulted by type, never `String(...)` of an `unknown`), and with them `no-redundant-type-constituents` and `no-useless-default-assignment`. The rules come in three groups (`.oxlintrc.json` takes no comment, so the reasons are here). A file outside every project tsconfig is linted with a default program that has no ES2023 lib: `tsconfig.tools.json` covers `tools/**/*.ts` and `vitest*.config.ts`, and a new folder of TypeScript joins a project's `include` or that file.

**Errors, no hits left.** Bug-class rules that were fixed everywhere and now fail `pnpm lint`: `switch-exhaustiveness-check` (a `switch` over a union names every member; there is no silent `default`, a new member fails the switch), `no-explicit-any` (use `unknown` and narrow, or the real type; a boundary that is untyped by nature, such as parsed JSON or a wasm export, gets one named type), `eslint/preserve-caught-error` (a rethrow inside `catch` passes `{ cause }`; the message still embeds `errorText(e)`), `eqeqeq` (`== null` is allowed, nothing else), `typescript/no-unnecessary-type-assertion` (a cast or `!` the compiler no longer needs goes; a generic call takes its type argument, `call<T>(...)`, `import.meta.glob<string>(...)`, instead of a cast on the result; where the rule is wrong because a literal must widen, `satisfies` or `as const` names the type, and where it widens a typed value, declare the type on the variable), `import/no-duplicates`, `import/no-cycle` (no run-time import cycle; a type-only import is not counted. A file inside a package imports the file that owns a name, never the package's `index.ts`, which is for consumers; two files that need each other move the shared value or type to a file named after it. A recursive Astro component imports itself and carries an `oxlint-disable-next-line` with the reason), `typescript/prefer-optional-chain`, `typescript/prefer-includes`, `eslint/no-useless-concat` (a split hex vector is one string, or `[...].join('')` when the split is the point), `unicorn/no-array-sort` (`toSorted()`; a statement that sorts in place stays `sort()`, which the rule does not report; before changing a `sort()` whose receiver is read afterwards, check that nothing relies on the mutation), vitest `no-focused-tests` and `no-disabled-tests` (a placeholder that vitest needs, such as the manual files without their env var, carries an `oxlint-disable-next-line` with the reason), and these jsx-a11y rules on `.tsx`: `click-events-have-key-events`, `control-has-associated-label`, `label-has-associated-control`, `interactive-supports-focus`, `role-has-required-aria-props`, `media-has-caption`, `no-noninteractive-element-to-interactive-role`. A click on a row that has a button inside, or a key handler on a container of focusable children (tablist, menu, radio group), is the pattern these rules cannot see: the line before it carries `oxlint-disable-next-line` with the reason. Prefer a real `button`, a label or an `aria-label`; they also give the role-based selectors (see "Selectors") a name to find.

**Warnings under a ratchet.** `no-unsafe-assignment`, `no-unsafe-member-access`, `no-unsafe-call`, `no-unsafe-return` and `no-unsafe-argument` (off in `.mjs`, `.js` and `.cjs`, which have no types to be unsafe about), `no-unnecessary-condition`, `prefer-nullish-coalescing`, `eslint/no-shadow`, vitest `no-conditional-expect`, and the `solid/*` warnings. They are `"warn"`, so editors show them. `pnpm lint` runs `node tools/lint/lint.mjs`: one oxlint run with JSON output, errors printed as `file:line:col: rule: message`, warnings not printed but counted per `file: rule` against `config/lint-warnings-baseline.json` (the shared ratchet, `tools/lint/ratchet.mjs`, which compares the baseline with its version at the merge-base). Reading a failure: `FILE: RULE: 3 warnings, the baseline allows 2 (lines 12, 40, 77)` means your change added a warning to that file; fix it (look at the lines for the new one), do not raise the baseline, which cannot grow. `FILE: RULE: 1 warnings, the baseline holds 2: fixed, so shrink it` means you fixed one: run `node tools/lint/lint.mjs --write` and commit the smaller baseline. `--write` refuses an entry that the merge-base baseline does not have. To see the warnings of a file in a terminal, run `node_modules/.bin/oxlint --type-aware FILE`. Baseline at the time (warnings): `no-unnecessary-condition` 432, `no-unsafe-member-access` 340, vitest `no-conditional-expect` 330, `no-shadow` 236, `no-unsafe-assignment` 223, `prefer-nullish-coalescing` 212, `solid/reactivity` 108, `no-unsafe-return` 101, `no-unsafe-argument` 78, `no-unsafe-call` 71.

**Not adopted.** The rest of the type-aware set is `"off"` because it is not adopted yet; the hits of each at the time: `no-meaningless-void-operator` 43, `no-misused-spread` 21, `no-unsafe-unary-minus` 1 (`tools/nx/gate.mjs`), `require-array-sort-compare` 88, `restrict-template-expressions` 162, `unbound-method` 321. Of the vitest rules (on in tests only): `require-mock-type-parameters` 503, `no-standalone-expect` 387, `valid-expect` 177, `expect-expect` 60, `require-to-throw-message` 42, `no-conditional-tests` 24, `valid-title` 23, `valid-describe-callback` 2. Of jsx-a11y: `prefer-tag-over-role` 118, `no-noninteractive-element-interactions` 13, `no-noninteractive-tabindex` 6 (a scrollable region needs `tabindex` for keyboard scrolling, which the rule forbids). Turn one on by fixing its hits at the cause, not by an override. The root `tsconfig.json` is a solution file (`"files": []` plus `references` to each project tsconfig) so oxlint-tsgolint finds the program that owns the device tests under `{modules,runtime,services}/**/tests/` (`tests/regression/tsconfig.json` includes them); add a new project tsconfig to its `references`. Every test file under `{modules,runtime,services}/**/tests/` belongs to a program: device, host and integration tests to `tests/regression/tsconfig.json`, rig tests (and the helpers that import `@digi/sharc-rig-kit`) to `sdk/tests/dsp/tsconfig.json`, panel page tests to `tests/module-pages/tsconfig.json`, which extends `modules/tsconfig.workbench-panels.json`, the project of every panel source under `modules/**/workbench/` (tests or not; `pnpm -r typecheck` runs the first, the last and the panels, `nx run sdk:typecheck` the second). `noUncheckedIndexedAccess` is on everywhere: `tsconfig.base.json` sets it and every program, the desktop UI's included, extends the base. A test that reads a list it has just built uses `at(list, index)` from `@digi/workbench-core/tests/at.ts` (it fails the test with the position); app code handles the missing item where its owner decides. A new test file under those folders is covered by the glob; one that needs another resolution (rig kit, Solid, a bundler-built panel) is added to the program with that resolution and excluded from `tests/regression`.

### Nx gate

- `mise run test:all` runs the gate targets that [CI did not run](#what-testall-leaves-to-ci) against `DIGI_GATE_BASE` (default `origin/main`) through `node tools/nx/gate.mjs --level all`; the Nx launcher runs at nice 10 and holds no benchlock slot (the tasks that need one take it, see "Benchlock slots"). `nx affected` selects every target but the e2e ones (lint, types, host and Rust tests, packs, ...); the device tests, conformance and the [emulator suites](#suites) are selected by folder (below).
**Primary device.** A device test that a folder or an area picks runs on its primary device only (`primaryDevice` in `config/gate.json`, today DN2). It runs on every device it has when the test file itself changed, when the test does not run on the primary device, or when its record sets `everyDevice: true` (it asserts behaviour that differs between devices). A gate runs the [basic device check](#basic-device-check) by the same rule, except when a file of one device changed (`deviceData`). `--all-devices` (`mise run test:all -- --all-devices`) restores every device run; `test:full` and the full-input targets keep every device.

The gate selects by the diff, so it refuses an argument it would not honour (a verb such as `run-many` without a level, or `-p`/`--projects` outside a `run-many` tier) and prints the command that runs the named tasks: `node tools/nx/nx.mjs run-many -t lint -p patchkit`.

- The gate runs top to bottom in `tools/nx/gate.mjs`: it picks the device tests (`gate-selection.mjs`), refuses a run that is too wide or a branch that is not ready, then runs `workspace:lint` and the `nx affected` targets. With device tests, one step first builds what they depend on; then the quick part and the device part (rig preflight, then the picked tasks) run at the same time, so emulators fill the machine while host tasks wind down (the emulator slots admit one only when its cores fit the core budget). A failure in one part does not stop the other, so finished device tasks are cached for the next gate. A failed dependency build keeps the device part from starting. The quick part stops after its first failed command; the exit status is the dependency or quick failure, then the device failure. A SIGINT or SIGTERM to the gate stops all children (SIGKILL after 20 s) and exits 130 or 143. Output lines carry `[host]` and `[device]` prefixes and each part has its own trace dir (`out/runs/gate/<stamp>-host`, `-device`).
- Fan-out guard: when the selection holds more than `FAN_OUT_LIMIT` (25, `fanOutLimit` in `config/gate.json`) device test files, the gate stops before running and names the changed files that select the most. `mise run test:all -- --wide` runs the wide selection on purpose; in a Claude session it asks Em for a click first (`tools/devtools/hooks/agent-guard.mjs`); `test:plan` prints the message without stopping. Toolchain pins reach builds through `tools/nx/toolchain-pins.mjs` (a runtime input holding `tools.rust` of `mise.toml`), so pinning another dev tool in `mise.toml` selects no build or device test.
- A change to a build recipe or its inputs that must not change outputs (cache keys, input lists, toolchain pins) is proven by a sample byte comparison of representative outputs, one per toolchain kind (a SHARC module pack, a ColdFire service pack, a peer-image object), built on the base and on the branch, plus the selection (`mise run test:plan`) and key checks (edit-and-revert task hashes). It does not need the full merge gate.
- Every device test file has a narrow `test-device` cache key (the rule under "Three keys exist"). A selected run whose key did not move replays its last result. Loaded packs include the alias packs of the file's records. The `full` tier runs `test-device` itself (no all-modules variant): it exports `DIGIKIT_TIER=full` and runs uncached, so `mise run test:full` runs the `full: true` tests of the card rig and the other harnesses.
- Test sources have one definition, `config/test-source-patterns.json`: a directory named `tests` at any depth (any language) and the Rust file names `tests.rs`, `tests_*.rs`, `*_tests.rs`, `fake_*.rs`. They hold unit tests, not product: an edit selects the crate's `rust-tests`, format and clippy, not the device and gate suites, and changes no committed `.dko.json` object. Readers: `tools/nx/test-source.mjs` (`isTestSource` for the device selection, `testSourceGlobs` for the negative globs of `digi-control:daemons` in `tools/nx/cargo.mjs` and of `moduleUnderTestFiles`, and the `patchkit-test-<device>.key` file list in `tools/nx/patchkit-key.mjs`), `tools/nx/emud-key.mjs` (daemon test key) and `packages/patchkit/src/build/test_source.rs` (`source_sha256`; compiled in, so a change rebuilds patchkit, and an input of `patchkit:cli` and `objects-check`). The `production` input of `nx.json` is static JSON: `tools/nx/check-keys.mjs` (the `workspace:device-keys` target) checks that it holds exactly the derived exclusions. The release build still lists `#[cfg(test)]` module files in its dependency file (rustc reads them), so the keys leave them out by name. One guard keeps that honest: `unguardedTestSources` in `tools/nx/test-source.mjs`, run over the Rust files git tracks (the set the target's `**/*.rs` input sees) by the `workspace:test-source` target (a dependency of `workspace:lint`; inputs: every `.rs` file, the rule file and the script; it is a command and has no tests of its own), fails when a Rust file that matches the rule is not declared as `mod x;` behind `#[cfg(test)]` (or `cfg(all(test, ...))`, or has an inner `#![cfg(test)]`). Known over-selection: `#[cfg(test)]` modules with other names (`test_lock.rs`, `host_io.rs`) still count as product.
- For a shipped dynamic machine or effect, the merge gate selects its individual emulator load when its manifest, production files or explicitly borrowed build inputs change. For shared loader changes, the machines and fx contract suites (`machines-lifecycle-tests:test-device`, `fx-lifecycle-tests:test-device`) drive Sine, `test/dyn-dn2` and `test/dyn-fx-gain` through the lifecycle in both device runs, each keyed on that device's patched image. Their load phase shares the shipped load assertions for USB upload, restart, registration, DSP allocation and faults, including machine row publication; under `dsp: 'link'` the process phase shows only that the firmware stays healthy after a note (audio is the SHARC rig's). FX route behavior is covered by the `test/dyn-fx-gain-both` track route tests and the FX send tests. Capacity and SHOT sample-pool coverage have their own device tests. Service loads keep their existing merge selection. Run `test-conformance` to load any eligible module directly: each module has its own cell, keyed like a narrow device test (below). The full gate uses `test-conformance-all-modules`.
- Gate projects (`tools/gate/` and `packages/emulator/tests/firmware/`) carry their cache inputs as `{workspaceRoot}` globs: the run-time subject of the suite, nothing wider. For the [emulator suites](#suites) these inputs are the cache key; the merge gate picks those suites by folder. The emulator-versus-firmware suites (`stock`, `fx`, `fx-no-aot`, `tier-quick`, `tier-sweep`, `fx-dt2`, `dt2-tier-quick`, `pins`, `dt2-tone`) list the emulator crates they run (the crate list of their own project), the device and port files of their device, `config/emulator.json`, their goldens and test files and the driver files they import. They name the emulator build project they run (`digi-coupled` or `digi-control`) in `implicitDependencies`, and the key holds only the one built file they run (`dependentTasksOutputFiles` narrowed to `dist/coupled-<device>.json` or `dist/bytes/daemon-test-dt2.key`, `transitive: false`) with the matching `dependsOn` build (and `digi-control:daemons`, which stores the SHARC core library; the fx suites pass `DIGI_SHARC_CORE_LIB_<DEV>` from `dist/daemons.json`, so the run builds no library): Nx hashes such a task after the build ran, so the key is the fresh binary (a runtime input would be read at planning time, from the previous build). `card` runs the stock firmware in the daemon and patches nothing: it names `digi-control` in `implicitDependencies` and keys on `dist/bytes/daemon-test-{dn2,dt2}.key` only. `fast-roots` boots a patched runtime (the patcher is linked into the daemon): it names `digi-coupled` and `patchkit` in `implicitDependencies`, keys on `dist/bytes/images-{dn2,dt2}.sha256` (from `patchkit:device-images`) and `dist/coupled-{dn2,dt2}.json`, and its fixture store key (`fast_roots.py`) holds the `emulator` lines of that image file, not the patchkit sources, so a patchkit edit with byte-identical images reuses the cached fixtures and the cached result. `smoke` runs patchkit itself at test time (`pk_harness.patched_image` calls `tools.patchkit.patchkit patch` for each cell's module set), so it keeps the patchkit CLI output and the core objects as inputs; it would need a build step that writes the cell images (and their plans) to `dist/` to drop them. A `project.json` of a crate is no build input (`tools/nx/not-build-inputs.mjs`, and `emud-key.mjs` for the daemon key). Put a new subject file into the folder of the suite or of its owner (`parts` is only for files that cannot move), and into the suite's inputs for its key; a build output is never an input of an oracle. Targets: `gate-smoke` (target `smoke`), `gate-card` (`card`), `gate-stock` (`stock`, cached), `gate-fx-dn2` (`fx`, `fx-no-aot`, `tier-quick`, `tier-sweep`), `gate-fx-dt2` (`fx-dt2`, `dt2-tier-quick`, `dt2-tier-sweep`), `gate-pins` (`pins`), `gate-dt2-tone` (`dt2-tone`) and `gate-rust-modules` (`rust-tests`). The Vitest suites behind `stock`, `fx` and `fx-dt2` are the `test:stock`, `test:fx` and `test:fx:dt2` scripts of `tests/regression`. `smoke` and `card` run through `tools/nx/daemon-env.mjs`, which sets `DIGI_EMUD_<DEV>` from `dist/daemons.json`, so they use the same content-keyed daemon as the Vitest device tests. Module projects with device tests depend on `regression` (harness), `digi-control` (daemons), `patchkit` (packs) and `devices`; shared SDK contract/compiler surfaces are explicit target inputs. Only modules with `test-conformance` also depend on `conformance`. `python-checks` and `python-tests` run on any change outside `docs/`.
- The number of concurrent Nx tasks and Vitest workers comes from the machine budget; see "CPU budget of the gate".
- A device or conformance file that fails only with a load symptom (boot timeout, lifecycle deadline, closed connection, remote release timeout) is rerun once by `tools/devtools/emu-slot.mjs`; the retry is printed in the task output. Assertion failures and second failures fail the task.
- Compact output: every `pnpm nx:pilot` task run (and so `mise run test:all`, `test` and the gate) prints no line for a passed task and `✖ project:target  at 72 s` for a failed one, where `at N s` is the time since the run started (Nx prints no task duration there). CI, and a gate that counts its children's tasks (`DIGI_NX_TICKS=1`, kept off the gate's own stdout), also print `✔ project:target  at 72 s` for each passed task. A failed task adds the path of the run log with the line where its section starts and the first failure block of its output (the first failing vitest test, cargo test panic, rustc or tsc error or pytest case, at most 30 lines). The run ends with `nx: N ok (C cached), M failed, T s; full output PATH`; The whole output of the run goes to `out/runs/nx/<stamp>-<pid>.log`. Exit codes and caching do not change. `--verbose` or `DIGI_NX_VERBOSE=1` keeps Nx's own streaming output; so does any other `--output-style` or `NX_DEFAULT_OUTPUT_STYLE`.
- A gate (`test`, `test:integration`, `test:e2e`, `test:all`) prints results only, passing or failing: failure blocks with their rerun line, the totals of each command (`nx: N ok ...` or `nx: nothing to run, T s`), warnings and, for a device selection, `gate: selected ...` (with the path of `selection.json`). A failed gate ends with `gate: failed: <task>` and its rerun command for each failed task, then `gate: failed; details in out/runs/gate-log/<stamp>.txt`; a passing one ends with `gate: passed; details in ...`. That file holds the commands, trace dirs and budget lines, each line written as it comes. Slow tasks, retries and the task history are on request: `node tools/nx/gate-history.mjs`. `DIGI_NX_TICKS=1`, `CI` and `--explain` print everything on screen.
- Rerun hint: under the failure block of a task whose output names failing tests, the summary prints `rerun only these: <command>`. Nextest failures (`FAIL [..] binary test`) give name filters, Vitest failures give the test files and `-t REGEX`, pytest failures give node ids. A target that forwards extra arguments (`nx:run-commands`, the default) reruns as `pnpm nx:pilot run P:T --skip-nx-cache -- FILTERS`; a target with `forwardAllArgs: false` (the Vitest `test-host` targets) gets its own command with the files and `-t` appended, because Nx would drop the arguments; the command carries the target's `cd <cwd> &&` and `VAR=value` env, and is not printed for a target it cannot reproduce exactly (an env file, extra args). At most 8 names; code in `tools/nx/rerun.mjs`, also printed by `failures.mjs`.
- Reading a log: `node tools/nx/failures.mjs <file | project:target> [--lines N]` prints the same failure block of a run log, an Nx terminal output (`.nx/cache/terminalOutputs/<hash>`) or any tool output; with `project:target` it uses the newest run log in which that task failed. Do not `cat` or page whole logs: the agent hook (`tools/devtools/hooks/agent-guard.mjs`) blocks `cat`, `less`, `more` and `head`/`tail` of over 200 lines of those files; use `failures.mjs`, `grep` or a bounded `tail -n`.
- Nx's `summary` output reports counts and paths to full failure logs; `--output-style=static-failures-only` prints failing task output inline. No custom status router is involved.

Nx detects agents (`isAiAgent`, which reads `CLAUDECODE` among others; `AI_AGENT` alone does not trigger it) and then prints the `summary` style, so task output appears only in the log paths it names. A person who wants a live log sets `NX_DEFAULT_OUTPUT_STYLE=stream` (or passes `--output-style=stream`). The gate (`tools/nx/gate.mjs`, tiers `merge` and `full`) therefore passes `--output-style=static-failures-only` unless the style is already chosen: no line for a passed task, and for a failed one its line and first failure block, as above. CI also prints a line for each passed task. Nx prints no duration in that style. When the run ends, the gate prints the slowest tasks, failures and slowdowns of that run. `mise run test:history` (`tools/nx/gate-history.mjs`, `-- --days N --top N`) prints them for the last 14 days of this worktree; it reads Nx's own task history database (the newest `-v<N>.db` in `.nx/workspace-data/`), which Nx writes when a command ends, so a killed gate leaves no record and a new worktree starts empty. A gate tier run also writes `out/runs/gate/<stamp>/` (`nx-profile.json` from Nx, `slots-trace.json`, and `trace.json`, the two merged for ui.perfetto.dev) and prints wall time, task-minutes, slot wait against run minutes and the ten longest tasks by run time; `node tools/nx/gate-history.mjs --trace <dir>` redoes this for a finished run. Nx runs twice as many tasks as the emulator ceiling (`DIGI_NX_PARALLEL` overrides), because device tasks hold an Nx slot while they wait for an emulator slot, and the outermost launcher runs alive on the machine share that count ("CPU budget of the gate").

`uv run python -m tools.devtools.test_outcomes BEFORE.xml AFTER.xml --renames-from REF` compares
outcomes and skip reasons test by test after moving tests.

### Device test selection by ownership

A changed file picks the device tests of its own folder. One pure function decides it (`tools/nx/device-selection.mjs`); the gate, `test:plan` and `test:changed` call it. It predicts nothing about bytes: a device run's cache key holds the image, the daemon and the packs it uses, so a change that leaves them the same replays from the cache.

The owner of a device test is its path up to the last folder named `tests` (`<owner>/tests/...`). The rules:

1. Documentation (`docs/`, Markdown) picks nothing.
2. A changed `*.device.test.ts` picks itself, on every device it has.
3. Another changed file in `<owner>/tests/<dir>/` picks the device tests directly in that folder. A file directly in `<owner>/tests/` picks none.
4. A changed product file below `<owner>/` (nested crates too) picks every device test of that owner. An object's `*.dko.prov.json` counts: the object was rebuilt from other sources, and a run with the same bytes replays.
5. A product file below `runtime/core/` picks by [area](#runtime-areas) instead.
6. A change to shared product code (`shared` in `config/gate.json`) adds the [basic device check](#basic-device-check). Test code and host-proven files do not.
7. A changed module picks its own `test-conformance`. Nothing else picks conformance.
8. A changed file below the folder of a [suite](#suites) project picks that project's suites, test code included. A change that rule 4 takes for an owner also picks the suites of the owner.

`parts` in `config/gate.json` names product code of a folder that lies outside it; the rules take such a file as product of that folder, even a golden or a scenario. `packages/emulator` has the SHARC generator, its launchers and checks, `config/emulator.json`, the files that decide how the daemon and core are built, and the scenarios, Vitest files and goldens of its suites. `tests/patchkit/smoke` has patchkit's Python, the control client and the `tests/smoke.toml` files.

`--why` and `selection.json` give the rule and the changed file of each pick. Nothing follows imports, port users or Nx edges. A missed test is fixed by where the test or the code sits.

Some changes pick less than you can expect. A changed fixture module with no tests of its own picks nothing, and the `sources` of a record select nothing. Code in the `dsp` area does not pick `reload-fx`. The Cargo files and `module.toml` of the core add only the basic device check.

### Device test timings

`node tools/nx/device-timings.mjs [LOG] [--md] [--top N] [--audit audit.md]` prints the measured run time of each device run of one gate run: device run, minutes, coupled or zero-DSP, project, file, and whether it ran or was cached; then the summed run time (coupled and zero-DSP) next to the wall of the run. LOG is a launcher run log (`out/runs/nx/*.log`; default: the newest); run it from the checkout whose `.nx/workspace-data` holds the project graph. The seconds are the ones `tools/devtools/emu-slot.mjs` records when a passed task leaves its emulator slot (`<git common dir>/emu-slots/durations/`, slot wait excluded): Nx's own task spans include the slot wait and cannot rank tests. A file is overwritten by the next passed run, so a row marked `*` was written outside the log's run window; a cached or failed device run has no seconds of this run. `--md` prints every device run; `--audit` adds the files whose minutes differ from a suite audit table by more than 2x.

### Machine status

`mise run status` shows where machine time goes while Nx test runs are active (`tools/nx/status.mjs`, read-only: it kills and deletes nothing). It works from a clean checkout and reads the process table, `<git common dir>/emu-slots/`, `out/.benchlock.d/` of the main checkout and the worktrees' `out/runs/nx/*.log`. `-- --watch` redraws every 2 s; `-- --json` prints the snapshot object.

```text
digikit status 09:14:02  16 cores (12 P + 4 E)  load 3.1  busy 22% (P 27%, E 8%)
emulator budget 4/12 cores in use

RUNS        lane / command / age / tasks ok fail cached
  desktop-seam  tools/nx/nx.mjs run-many -t test-device  12m04s  31 ok 0 fail 9 cached
EMULATORS   slot lane target mode cores cpu age last-pass
  #0  desktop-seam  core/fx:test-device--dn2  sharc  2  212%  8m10s  4m02s ⚠ over by 4m08s
WAITING     lane target mode cores waited reason
  desktop-seam  core/lfo:test-device--dn2  sharc  2  1m52s  cores 11 in use + 2 > budget 12
WHY IDLE    budget full, 1 waiting on the core budget: 11 of 12 cores budgeted, 6.2 in use by the emulators
```

The sections are the runs (launcher and gate processes with the task counts of their log), the emulator slot holders (lane, target, mode, cores, CPU of the `digi-emud` below the holder, age, the last passing duration and an over-by flag past 1.5 times it), the waiters with their last admission decision, benchlock holders and waiters, cargo/rustc and other processes above 50% CPU, and leftovers: idle `digi-emud` with no parent (the patchkit dev-reload run dirs, kept on purpose, apart from orphans) and Nx daemons. `emu-slot.mjs` writes the identity and the decision: `holder-<pid>.json` beside the slot lock, and `target`, `lane`, `mode` and `decision` in the waiter ticket.

How to read WHY IDLE: `tail: <target>` means nothing waits and the named emulators are the last of the run (a long tail: split or start that target earlier); `budget full, N waiting on the core budget` gives the cores budgeted against the emulators' actual use; another reason is the last decision the waiter wrote (`behind a higher-priority waiter`, `cores 10 in use + 3 > budget 12`, `all N slots in use`); `the runs are on tasks that need no slot` means lint, build or unit tasks are what is running.

`node tools/nx/gate-history.mjs --all-lanes [--days N] [--top N]` reads the newest task-history database of every worktree and prints the targets with the highest median passing duration (runs and max beside it), and per run cluster (tasks of one worktree grouped by overlapping time) the wall time, summed task time, effective parallelism (summed over wall) and the tail, the last stretch where one task ran alone. Clusters over 2 hours are ignored as abandoned and counted in the first line; worktrees without a database are skipped.

#### Live dashboard (`--serve`)

`mise run status -- --serve [--port N]` starts a read-only page on `127.0.0.1` (the first free port of 4700 to 4799 unless `--port` is given; the URL is printed). It samples the same snapshot every 2 s, keeps the last four hours in memory and appends compact samples to `out/status/samples.jsonl` of the main checkout (rotated at about 50 MB; a restart reloads the last four hours). Routes: `/` the page, `/api/snapshot`, `/api/history?minutes=N` (samples, tasks, run spans, lanes with sessions, gate runs) and `/api/stream` (one server-sent event per sample). Plain `node:http`, no dependencies; the page is `tools/nx/status/web/`, no build step.

Panels: an alerts strip with the WHY IDLE line; a timeline with one swimlane per worktree (labelled with its `claude` sessions; a bar per Nx task coloured by kind, hatched for the emulator slot wait, red outline for a failure); stacked CPU per worktree against the work budget and the cores kept free; the emulator slots (target, mode, budgeted cores against actual CPU, age against the last passing run, `over by` past 1.5 times it) and the queue; recent gate runs.

Alerts: waiters while 4 or more cores are idle; budget full while the emulators use under 60% of it; one task alone for over 3 minutes at the tail of a run; the same project:target running in two lanes; an orphan `digi-emud` (PPID 1) above 20% CPU (stop only your own); a slot holder using 1.5 times its budgeted cores or more; a slot held for over a minute with under 5% CPU outside a build below it.

#### Per-test records and live task bars

A reporter registered in `tests/regression/vitest.config.ts` (`packages/test-support/src/test-events/`) is observe-only: it appends JSON lines, one `appendFileSync` per record, to `$DIGI_RUN_DIR/tests-<pid>.jsonl` (one log per writer process, so writers never share a file) (the Nx launcher sets the run dir to `out/runs/nx/<stamp>-<pid>/`) or, without one, `out/test-events/<pid>.jsonl`; at about 50 MB the file moves to `.1`. It is neither a cache input nor an output. Records: `plan` (tests of a file, the `n`), `start` (a test began), `test` (run, lane, commit, tree, Nx task, file, name, start, end, duration, state, declared device and DSP mode, `dsp: {used, calls}`; a failed test also has `error`, the first error message cut to 600 characters) and `suite-error` (a `beforeAll`/`afterAll` or collection failure, written when the run ends: Vitest marks the tests of such a suite skipped without an error, so a boot failure's text is only in this record). The reporter is registered once at the top of the config, so every project of it (`runtime`, `conformance`, `stock`, `proofs`, `fx-*`) writes records; since it went in (2026-12-02) the records cover all device run minutes of the shared `out/`, and an earlier window shows no coverage because nothing wrote records then. `dsp.used` is true when the test made a DSP-only RPC (`DSP_ONLY_RPC` in `session-policy.ts`; the rig's own `capture_stop` after each case does not count); the session puts it on the running test's `meta`, the declaration on the file's. A DSP use with no single running test (beforeAll/afterAll, a session started or reloaded in a hook, a runtime reused across files, or `test.concurrent`, where the current test is a guess) goes to the file's `meta` and the reporter writes one `unattributed` record per file at the end of the run. The history view never lists such a file as a zero-DSP candidate; it lists it as "DSP used only outside a test". Limits: a hook's use is not pinned to a test, and a run killed before its end loses the file record.

The dashboard finds running tasks from the process table: each task process has `NX_TASK_TARGET_PROJECT` and `NX_TASK_TARGET_TARGET` in its environment (`ps eww`, only those two names are kept), so a task is the processes of one lane with the same `project:target`, started when the oldest began; processes reparented to init are ignored. A new task appears at the next 10 s environment read. Each test process also rewrites a small `progress-<pid>.json` (plan total, finished count, running test) in its run dir; a running device task reads "test k of n: name, elapsed" from those files in every run dir of its lane from the last day, summed over the task's processes; click a finished bar to draw its tests (`/api/segments`).

`node tools/nx/gate-history.mjs --tests [--days N] [--top N] [--runs N]` reads every worktree's records and lists the slowest tests (median over runs), flaky tests (passed and failed on the same commit and the same tree: records carry `tree`, `clean` or `dirty:<hash of git status and diff sizes>`) and files that ran the real DSP in each of their last N runs with no recorded DSP call. Reports only.

For each such file, drop its `dsp` option (`link` is the default), or, when the use cannot be seen in the calls (a word that DSP code writes and the ColdFire reads, a fault, the timing of DSP code), say so once at the top of the file: `usesRealDspFor('the line follows the playhead word of the peer program')` (`@digi/test-support/device`).

#### Selection record

A gate that runs device tests writes `selection.json` into the trace dir of its device part (`out/runs/gate/<stamp>-device/`): `changed`, the changed files, and `deviceRuns`, `[{ id: project:target, why: [{ rule, file }] }]` with the basic device check expanded. `mise run tia:explain` reads it.

### Benchlock slots

`tools/devtools/benchlock.py` caps heavy work machine-wide (all lanes share `out/.benchlock`). Builds take one of N shared slots: N is 4, or `DIGI_BENCH_SLOTS`. Only SHARC-mode emulator tasks (`DIGI_EMU_DSP=sharc`, read by `taskMode` in `emu-slot.mjs`) take part: they take no counted slot (the emulator slots bound them), register in mode `emulator`, wait while an exclusive holder or waiter exists, and an exclusive acquirer waits for them to finish, so a timed run sees no SHARC load. Zero and link tasks run no SHARC (about one core each) and take no bench lock: they go straight to the emulator core admission. The tasks that need the lock take it themselves when they start: every SHARC emulator task (device tests, scenario suites, conformance tiers: `tools/devtools/emu-slot.mjs` takes the lock before it asks for an emulator slot, so a task that waits for the lock holds no emulator slot), cargo builds (`cargo build` only; `check`, `clippy`, `sharc-gen`, clang pack, wasm and the `patchkit`/`plusdrive` CLI builds hold no slot) through `tools/nx/rust-env.mjs`, and the Python builders and runners (`coupled`, `core_store`, `verify_build`, `pk_modcheck`, the scenario runner). The Nx launcher holds none, so an exclusive holder (`coupled_ab`, PGO, `sharc_regionbench`) blocks SHARC emulator tasks and builds but never lint, types or unit tests (`rust-tests` and Vitest host runs take no slot). `tools/nx/bench-lock.mjs` is the one place that decides and builds the command (mode `build` or `emulator`); a task that runs inside a holder (`DIGI_BENCH_SLOT=held`) takes no second slot. Cargo builds started directly from a project target's command (the `patchkit` and `plusdrive` CLI builds) hold no slot: their command text is an input of every device key. Exclusive holders (`coupled_ab`, PGO, `sharc_regionbench`) wait until no slot is held, and new shared holders queue behind them. Waiters queue first in, first out across processes; a held slot is never taken back.

```bash
uv run python -m tools.devtools.benchlock status                        # slots held, holders (lane, label, pid, age), the queue
uv run python -m tools.devtools.benchlock run --shared --label build -- cargo build
DIGI_BENCH_SLOTS=2 uv run python -m tools.devtools.benchlock run --shared --label nx -- sleep 20
```

**Heavy-run slots.** The build slots bound builds, not whole runs: after a "resume" every lane starts its device run at once and the machine (16 cores) sat at load 120 with no idle. A device or integration run therefore holds one of N machine-wide heavy-run slots for its whole duration (`DIGI_HEAVY_SLOTS`, default 3), and the rest queue. The Nx launcher (`tools/nx/nx.mjs`) takes the slot when a run names a target of the `integration` or `e2e` level (`isHeavyRun` in `tools/nx/bench-lock.mjs`); unit, lint, type and format runs take none (`test-host-c` is level `test`, so the everyday `test:changed` run takes none). A run that is heavy by those names then asks Nx for its own task graph (`nx <the run's arguments> --graph=stdout`, 20 to 40 s) and takes the slot only when the graph holds a heavy task that is not emulator-bounded (`needsHeavySlot` in `tools/nx/nx.mjs`, `hasUnboundedHeavyTask` in `tools/nx/heavy-tasks.mjs`): a task whose command is emulator-bounded (`emu-slot.mjs --` is its last command, and only `rm`, `export`, `cd` or `mkdir` come before it) is bounded by the emulator slots, `device-images` is a build (no test level) and so takes no heavy slot of its own: its work is limited by the fixed heavy job share like the rest of the run, an `nx:noop` task counts through its dependencies, and a run with no task takes none. A failed call or unreadable output takes the slot and prints one `nx:` line on stderr. The launcher's own call is not a guarded agent call (`tools/devtools/hooks/agent-guard.mjs` reads only the Bash command an agent types, not child processes), and it names the run's own `-p`/targets anyway. A gate queues once: its host part, the dependency build included, takes one slot before its first call that needs one (the same rule, `tools/nx/heavy-place.mjs`), runs its later calls under it (`DIGI_HEAVY_HOLDER`) and frees it after the last one; lint before that does not wait. The device part takes its own slots, and no gate blocks itself: a device call takes its slot before its Nx starts, so while it waits it holds nothing the host part needs. While the gate waits it prints the waiting lines; after a wait of a minute or more its closing lines say how long, and the details file has benchlock's `acquired` line. SIGINT, SIGTERM and an error free the slot and the queue place. A gate killed with SIGKILL while it waits keeps its queue ticket until its turn, then gives the slot back at once; killed while it runs, the Nx calls left behind finish without a slot. It is the `heavy` mode of the same lock (`tools/devtools/heavy_admission.py` holds the decisions): a class apart from the build slots, so the builds a heavy run starts take build slots as before and never wait on a heavy waiter. The queue order is first in, first out; a crashed holder (dead pid) frees its slot at the next acquire or `status`. A waiter prints `waiting for a heavy-run slot (N ahead)` and reprints when N changes. See the queue with `benchlock status` (holders: lane, label, age; then the waiters); `BENCHLOCK=0` disables the lock.

A heavy run divides its build jobs (`CARGO_BUILD_JOBS`, the nextest threads) by the heavy-run slots, not by the holders now: up to that many heavy runs are active at once, and a run computes its share before it queues (`heavyJobShare` in `tools/nx/resources.mjs`; B=12 with 3 slots gives 4). An explicit `CARGO_BUILD_JOBS` wins, and runs that take no heavy slot (or `BENCHLOCK=0`) use the holder-based share in "CPU budget of the gate".

```bash
DIGI_HEAVY_SLOTS=2 uv run python -m tools.devtools.benchlock run --heavy --label demo -- sleep 20   # a third concurrent run waits
```

**Waits file.** When a hold that took the lock itself ends (a nested hold and `BENCHLOCK=0` write none; an emulator registration that did not wait does write one), benchlock appends one JSON line to `<lock path>.waits.jsonl` (`out/.benchlock.waits.jsonl`): `at` (epoch seconds when acquired), `mode`, `label`, `lane`, `waited_s`, `held_s`, rounded to 0.1 s. The line is written also when the work fails. Over 5 MB the file is renamed to `.waits.jsonl.1`, replacing the older one. Median wait per mode:

```bash
jq -s 'group_by(.mode) | map({mode: .[0].mode, n: length, median_wait_s: (map(.waited_s) | sort | .[length / 2 | floor])})' out/.benchlock.waits.jsonl
```

A waiter prints once, to stderr, whom it waits behind and its place, then a line when admitted:

```text
benchlock: waiting for shared (2 of 2 held, place 1 in queue; holders: shared 'nx' pid 4121 lane digitakt2 3s, shared 'nx' pid 4130 lane test-ledger 2s)
benchlock: acquired shared 'nx' after 17.9s
```

A holder exports `DIGI_BENCH_SLOT=held` and `DIGI_BENCH_HOLDER=PID:START` to its children: a nested shared acquire (the scenario runner under the launcher) takes no second slot, so wrapping a task again is harmless but gains nothing. An exclusive acquire inside a held slot (for example `sharc_matrix` timing under the launcher) can never be granted, because it would wait for its own caller: it fails at once with `NestedExclusive`, naming the outer holder; run it outside that holder. `tools/nx/gate.mjs` and `nx.mjs` hold no slot: each emulator task and cargo build of a gate takes its own, and a task waits for a slot while holding no emulator slot, so no holder waits on another. `benchlock run` forwards SIGTERM, SIGINT and SIGHUP to the command's process group, so the hold lasts as long as the work. A holder or waiter whose process died (or whose pid now belongs to a process with another start time) is dropped by the next acquirer or by `status`: a killed run never leaks a slot. `BENCHLOCK=0` disables the lock.

Compatibility with sessions still running the earlier readers-writer code: a shared holder also holds a shared flock on `out/.benchlock`, an exclusive holder an exclusive one, so old and new holders exclude each other as before. The gate file is polled without blocking: an older exclusive waiter keeps it for its whole wait, and a new acquirer then prints whom it waits for and honours its timeout.

### Service contract suite

`dkrt_test_support::provider_contract::<Recipe>(&Fixture)` (`runtime/core/test-support/src/contract.rs`) proves for a service (an owner object behind the part tables of its row) that a module can be loaded, unloaded and loaded again (docs/plans/extension-model.md 3.5). Each service crate runs it in `tests/contract.rs` for the DT2 and the DN2 profile; it is part of the crate's `rust-tests` (about a second): `pnpm nx:pilot run dkrt-svc-lfo:rust-tests` (and `-fx`, `-machines`, `-samples`).

After editing the shared contract suite or rebasing such an edit, run the affected Rust targets against the gate base. `mise run test` runs only the cached `rust-tests`. The merge gate includes all of them.

```sh
pnpm nx:pilot affected -t rust-tests --base "${DIGI_GATE_BASE:-origin/main}"
```

`Lifecycle` runs a module as the loader does over a `FakeCore`: `settle` of the selection, the DSP reservation (`dsp_admit`, `dsp_claim`), `scratch_bytes` and `module_begin` with the load scratch block (`dkrt_test_support::load_scratch`), the module's `init`, the `PREPARE` and `WRITE` passes of `module_commit`, the registry walker's check (the layout by `dkrt_abi::regcheck::check_layout`, which the runtime's walker calls too, then the service's check steps), `DECLARE`, `apply` and `apply_record`, and the publication of the DSP rows. A refusal at any step gives the service `remove`, `dsp_clear` and `dsp_release`; an unload runs `dsp_clear`, `remove`, `dsp_release`. The state it compares is the non-zero words of the fake firmware memory, every byte of the DSP state, the last non-zero word on each link slot, the link queue (live values and queued requests), the last word at each row's enable word (`Fixture::enable`: the pc of an effect row, the type of a voice row), the settings, the `cap` counts and the service's own view (`Fixture::state`).

The cases: (1) `declare` gives the kinds of `[[service.record]]`; (2) `check` writes nothing and makes no core call, in the state where the loader checks (it accepts the section there); (3) the state after `A` is the state after `A`, unload `A`, `A`, and `B`'s own words are the same after `A`, unload `A`, `B`; (4) unloading `A` leaves `B`'s words, DSP state and ids as they were; (5) a refused commit and the loader's `remove` leave the state as it was; (6) ten reloads do not grow a table or move a sticky value; (7) an unload leaves nothing, by two comparisons. First, the whole state after "load `A`, unload `A`" equals the state after "load `a2`, unload `a2`" (`a2` has the keys of `A` and other content in every table the service fills, and DSP rows with other field values: `Dsp::salt`); loaded `A` and loaded `a2` must differ in each of memory, DSP state, settings and the service's view, or the fixture lists the area in `salt_same` with its reason. Second, the state after the unload equals the state before the load, word by word: every memory word, DSP state byte, byte of the service's row tables and the settings that differ fail unless `Fixture::kept` (address, value), `kept_dsp` (byte offset in the loader's `DspState`) or `rows.kept` (byte offset in the service's row tables: the voice rows of `Voices`, `DKRT_FROWS`) names the word with the value it may hold (a free value of the service, never the value the module wrote). So an unload that writes the module's own value back, or leaves an owner or active byte, fails. Besides: nothing is queued on the link after the unload (`Fixture::live` queues live values for the loaded module's rows, as a knob turn does), and every row's enable word is 0 or its off value; (8) a commit refused during apply (`bad_late`, after the rows of earlier records were written) and the loader's undo leave what the unload of a module with the same rows (`same_but_ok`) leaves. The last words sent for a row's content stay in the DSP memory until the next row overwrites them; they are not compared. (13) `Fixture::parked_knobs` (`ParkedKnobs`: the live kit, the stored value of the first row, a kit load): the value the user turned survives a reload of the same module, and is the default when another kit is live at the load, when a kit load ran while the module was gone, when another module takes the row, and when a module of another name has the same keys. A service that parks no values sets `None`.

A service gives the suite a `Fixture`: the profile, its `[[service.record]]` kinds, the image tables of the profile, its modules (`a`, `b` with other keys, `a2`, `bad` that the commit refuses, `bad_late` or none when its `check` covers every limit of its `apply`), the enable words, the kept words (memory and DSP), the areas where `a2` may equal `A`, an optional live-value hook, an optional knob-value hook and its state view. A module is a call list: the same builder calls (`build::*`) as the `module.c` of the shared fixture it is named after (`tests/fixtures/modules`), or `Init::record` for `dk_record_add`; no hand-built record bytes where a builder call exists. The call lists are in the service's `tests/contract.rs`, because they name the service's `build::*` and `dkrt-test-support` sits below the services; a call list mirrors its fixture's `module.c` exactly. The fixtures' `module.toml`, `module_ids.h` and sources are inputs of the crate's `rust-tests` (`FIXTURE_SOURCE` in `tools/nx/cargo.mjs`): when a fixture changes, read its call list against it. The samples service has no kind and no builder call; its modules are a track-table record in the DSP section (`Dsp::bank`) and no shared fixture has one.

A service passes by writing its rows through `FwMem` (`core.rd`, `core.wr`, `rd8`, `wr8`, `rd16`, `wr16`, `wr_half`), not at raw firmware addresses, so the fake memory sees them. A failure names the case, the profile and the words that differ.

To prove the suite sees a leftover, change the service's `remove`, `dsp_clear` or `dsp_release` to leave one item behind (not committed) and run the crate's `cargo test -p dkrt-svc-<name> --test contract`: it fails.

### Assembly tests

The assembly layer sits between the unit tests of a component and the device tests (docs/plans/test-architecture.md T2 step 4). A unit test owns the logic and the edge cases of one component against fakes. An assembly test owns a seam between separately built real artifacts: per seam one case that fits and one typical refusal, never a repeat of a unit edge case. A device test owns only what the firmware or hardware shows. An assertion belongs at the lowest layer that can see it.

`pnpm nx:pilot run core/runtime:test-assembly` runs `runtime/core/src/rs/src/package/loader/tests/assembly_tests.rs` (`cargo test --lib assembly_tests`, host build, seconds, cached). Its `dependsOn` build what it reads: `<id>:pack` of the fixtures (`test/sine`, `test/dyn-dn2`, `test/dyn-fx-gain`, `test/lfo-shape`, `test/svc-test`, `test/svc-test-user`) and of the services (`core/services/fx`, `machines`, `lfo`), `patchkit:ports-test` (`dist/ports-test/<device>-<version>.dkport`, the port file of the test image) and `patchkit:cli` (the test runs `patchkit port stock` to put the stock bytes of every hook site in the fake firmware), and `patchkit:device-images`, which also writes `dist/bytes/images/<device>/set-<set>.info`, the info table of the patched image: `name hash kind address words...` per entry, taken from the `info` list of the plan that `patchkit apply` writes. The committed `runtime.dko.json` and the service objects are read from the repository. A device without its firmware file is skipped with a `SKIP` line, as its device tests are.

The Workbench settings case uses `test/settings-a:pack` on both profiles. It replays descriptor registration during init over `FakePlatform` and checks discovery for the loaded instance and refusal after unload. It also puts one typed value that fits (gain 75), refuses two (gain 101, choice index 3) and reads a stored value outside its choices as `E_SET_VALUE`. A module with a `workbench.toml` has the cached target `<module-id>:workbench-ts-check` (`patchkit-tools workbench-ts MODDIR --check`: the generated `workbench/gen/settings.ts` is current); its `lint` target depends on it, so the merge gate's static checks run it. Fix: `patchkit-tools workbench-ts MODDIR --write`. It can run without the stock firmware images.

No device target `dependsOn` `core/runtime:test-assembly`: the gate orders it (tools/nx/gate.mjs: a failed host task does not cancel the device part), so a device run after a runtime change does not rerun the assembly suite. Its inputs are the runtime sources and the packed artifacts above (`pnpm nx:pilot show target inputs core/runtime:test-assembly`). `rust-tests` skips `assembly_tests`.

A new service or runtime mechanism adds an assembly case before its first device test. A failure of this target is a wiring defect (a stale object or ABI word, an unmet need, a limit that is not in the image), not a flaky test.

### Suites

A suite is an e2e target of a project in a `tests` folder that holds no device tests; it runs whole. The suites that compare the emulator with stock firmware or a golden are in `packages/emulator/tests/firmware/`: `stock`, `fx-dn2` (`fx`, `fx-no-aot`, `tier-quick`), `fx-dt2` (`fx-dt2`, `dt2-tier-quick`), `pins`, `card` and `dt2-tone`. `fast-roots` is there too: it measures how much DSP code the emulator interprets for the patched runtime, so its subject is the speed of the emulator. A product change below `packages/emulator/` or in its `parts` picks all of them. A change below a suite's own folder picks that suite only. The general Vitest setup files of `tests/regression` pick no suite. Runtime, module, port and device-file changes pick none. The smoke matrix (`tests/patchkit/smoke`, the patched image of each module set) is a suite of its own files and part of the basic device check. Put a new subject file into the folder of the suite or of its owner; `parts` is only for files that cannot move. Not covered on purpose: `Cargo.lock` and the crates outside `packages/emulator` that the daemon links (`dkports`, `dkheader`, `dkpatchrecord`, `dksample`) add only the basic device check and smoke, or their own tests. The full tier and `test:e2e -- --all` run every suite.

`rust-modules` (module builds and `ports/`) has another subject: `nx affected` picks it by its inputs.

### Basic device check

`gate-device-check-basic:device` runs a fixed set of 8 device tests, each on DT2 and DN2 (16 device runs), plus `boot-restart` and the `card-guard` boot on ST (18 device runs) and the patchkit smoke matrix (`gate-smoke:smoke`). It proves: boot and selection (record, restart, boot loads the module), a reload of a machine while a note is held, a ColdFire service hook installed and called, the SHARC audio path through a run-time machine, persistence on the card (settings), safe mode and its boot counter, transfer and store, and the DIGIKIT menu.

| Test | Project |
|---|---|
| `boot-restart` | `core/runtime-boot-tests` |
| `reload` | `core/runtime-reload-tests` |
| `providers` | `core/runtime-provider-tests` |
| machines `machine-pcm` | `core/services/machines-voice-tests` |
| `settings/settings-api` | `core/runtime-settings-tests` |
| `safe-mode` | `core/runtime-boot-tests` |
| `transfer-live` | `workbench-core-transfer-tests` |
| digikit-menu `zero/menu` | `core/digikit-menu-zero-tests` |

```text
pnpm nx:pilot run gate-device-check-basic:device
```

That command and the full runs of every e2e target run every device. A gate that adds the check for a change runs each test on the primary device only; `card-guard`, which does not run there, stays. The gate keeps every device when a changed file holds data of one device (`deviceData` in `config/gate.json`: `ports/`, `devices/` and the per-device sources of `runtime/` and `services/`), or with `--all-devices`. The unload, the entries back to stock and the missing-machine checks are in `reload-bookkeeping`, which is not in the set.

The target (`tools/gate/device-check-basic/project.json`) only depends on the existing `test-device--<file>--<device>` targets, so it reuses their cached results and adds no test code. Best runs take about 7 min on DT2 and 12 min on DN2. `mise run test:all` adds it for a change to shared product code (rule 6); run it by hand with the command above. Nx skips a `dependsOn` target that does not exist, so a renamed device test leaves the set silently smaller: check `pnpm nx:pilot show project gate-device-check-basic --json` lists 18 device runs and `smoke` after renaming one. [device-test-inventory.md](plans/ledgers/device-test-inventory.md) maps the remaining device tests to the plan items that split them.

### Runtime areas

`runtime/core` is laid out by kind, not by feature, so its folders cannot select. `tools/nx/runtime-areas.json` puts every file under `runtime/core/` (not `runtime/core/tests/`) in one or more **areas**, or in `hostProven`. A product file picks the `tests` entries of its areas (`project:file` or `project:*`, projects below `runtime/core/tests/`). An area with no entry picks no core test; the basic device check still runs. A `hostProven` file picks nothing, also outside `runtime/core/`. An area match wins over `hostProven`, and unit-test sources are host-proven. `node tools/nx/runtime-areas.mjs --check` (and `workspace:runtime-areas`, a part of `lint`) fails for a file in neither and for an entry that names no test.

### Foundations

A **foundation** is a TypeScript file that more than `FAN_OUT_LIMIT` (25) device test files import. It is no input of a device test's cache key, except in the device runs of the basic device check and the harness check, which hold every foundation (`tools/nx/foundations.mjs`; `harnessGroups` in `config/gate.json`). Foundations and harness groups select nothing: a change to a shared test helper or library is proved by its own unit and contract tests. A change that alters behaviour that specific tests rely on needs those tests named by hand, or a fresh proof.

**Fresh proof.** A foundation change that alters behaviour specific tests rely on (a wait that fires at another moment, a rig default, a card builder output) names the tests it affects and proves them with the fresh-proof command, which replays no cached pass:

```sh
mise run test:fresh -- core/runtime-boot-tests:test-device--boot-restart--dt2 core/runtime-reload-tests:test-device--reload--dt2
```

Each argument is a device run target (`PROJECT:test-device--FILE--DEVICE`, from `mise run test:plan`). The targets run in one batched `nx run-many` (the gate's `invocations`: one call for per-file targets, which have unique names; a generic name such as `test-device--dn2` that another unselected project defines gets its own call, so the cross product never adds a task) with `--parallel` at the gate's device ceiling. The builds run once and the device runs overlap within the emulator slots, so the time is about the longest run plus one build, not the sum (34 targets one by one projected at about 15 hours). The task sets `DIGI_FRESH_PROOF` to a new value for that run (`tools/nx/fresh-proof.mjs`); the variable is an input of every device key, so the named targets get a key no cache holds, and nothing else is touched. Use it instead of `--skip-nx-cache` (which reruns every dependency too) and for a flake investigation. A change that alters no behaviour tests rely on needs no fresh proof: the provers rerun by themselves.

**Shared device data.** A change to shared device data (`devices/*.toml`: a view class, a fact table) is proven on every device that data covers, not on the primary device alone. The gate does this for the [basic device check](#basic-device-check) only (`deviceData`); the tests that a folder or an area picks stay on the primary device, so name their targets on the other devices with `mise run test:fresh`. The view classes of one file differ per device, and a wrong class on a device that was not run passes the gate until that device's test runs (the Syntakt `sound_menu` class of #1272). That holds for a module's own tests on that device too: leaving the boot animation out of `devices/syntakt.toml` (#1631) broke the Syntakt page tests of SHOT, and no gate had picked them (#1691).

### Named device runs

`mise run test:plan` prints what the change selects, with the rule and the changed file of each pick, the rig preflight and the `pnpm nx:pilot run-many` calls; it runs nothing. It leaves untracked files out of the selection and prints how many: a change to untracked inputs needs named targets. To run the tests of one area, name their targets: `pnpm nx:pilot run-many -t test-device--<file>--<dev> -p <project>`.

The device runs do not replace the static checks (`lint,fmt-check,rust-fmt,typecheck,python-checks`). The selection is checked against the repository by `workspace:runtime-areas` and `workspace:device-keys`, and by the graph build, which fails for a device test no record lists.


### Port entries and their users

A change under `ports/` picks no device test by its users: it is shared product code, so it adds the basic device check. `users` in `ports/fw` is hand-kept (`patchkit gen` reads it as the service-membership input). `workspace:port-users` (`tools/nx/check-port-users.mjs`, a part of `lint`) fails when a service names an entry in `[object.externs]` and is not in its `users`: the device would refuse the service at load.

The size of the C `dk_focus` state is one number, `DK_FOCUS_WORDS` in `[focus]` of `sdk/decl/ui.toml`; `mise run gen:modules` writes it to C and Rust. A `const` assert in `packages/dkcontrols/src/focus.rs` compares it with the real size of `Focus` on a 32-bit target, which a 64-bit host build cannot see. The `dkcontrols:check-wasm` task (level `test`) builds that target: `pnpm nx:pilot run dkcontrols:check-wasm` fails when the number does not follow `Focus`.

## Fast iteration: dk:dev and Reload

For module code and the UI layer (`core/ui`, the menu of the system package, `test/ui-demo`) one edit and one look should take seconds, not a
boot. `mise run dk:dev -- digikit/pluck --device dn2[,dt2] --keys 'tap:NO,tap:SETTINGS,wait:400,tap:DOWN*9,tap:YES,wait:600,shot:menu'`
(`tools/devtools/dk-dev.mjs`, which runs `packages/test-support/src/dev/`, the code the tests and the workbench use) builds the objects whose sources changed
(`patchkit build`), brings a daemon it keeps per device and request to them, runs the key script and writes `out/runs/devreload/<device>/NAME.png` (4x OLED) for each
`shot:NAME`. The target is a patch set of `devices/*.toml` (`emulator`) or module ids: a core module of the emulator set means "this runtime", any other module goes on the card
and is selected at boot. `--keys` is a JSON list of steps or inline text (`tap:KEY`, `wait:MS`, `wait:EVENT`, `turn:ENC A:BY`, `shot:NAME`, `*N` repeats, `#` comments); an input waits for the firmware to take it
(the inputs are drained) and `shot` takes the frame as it is: end the wait before it with `wait:EVENT` (a view that opens or a value that changes is an event of the runtime, as in a test), so `wait:MS` is only the explicit fixed wait. `--json` prints the report: how the screen was reached (`path`: `modules`, `swap`, `boot`, `dsp`
or `none`, with the reason of a boot), the DSP mode, the modules rebuilt, the seconds of each phase, `arena` (`total`, `free` and `largest` free block in bytes of the module and service arena, read through `dk.capacity()` after the boot or load; absent when the runtime reports no pools) and, after each step, the firmware's view stack and a hash of the frame. `--boot` stops the kept daemon and boots clean; `--require-fresh` refuses, before building anything, when a daemon already answers in the run directory (for a caller that must own the daemon it starts); `--watch` stays in
the foreground, runs once and again on each save (the sources of the modules it loads), and Ctrl-C ends the loop and the daemon; `--stop` ends every kept daemon of this checkout for the device and request.

A module that no module root holds but Nx knows (a fixture service such as `test/local-count`, under `tests/fixtures/services/NAME/dks`) works as a target too: `module-manifests.ts` asks Nx for its project (`nx show project ID`, which has the `pack` target) and `packCard` packs it with `patchkit pack ID --manifest PATH`, the command of that Nx `pack` target, so the roots stay as they are and how such a module is built has one owner, the Nx target. A fixture service goes on the card as it is packed.

How a kept daemon is brought to the new objects, by what changed (`reload.ts`): a content module (machine, fx, tool) is packed, its `.dkm` goes on the card through dk-session and the runtime reloads the
whole module with `RELOAD`, with no boot (the reload below; a refusal, for example the DSP loader that cannot release the old module, falls back to a boot and the report says so);
the runtime image, `core/ui` and the digikit menu, which are the runtime and not modules it loads, go through the emulator's byte swap `dev.reload` (docs/CONTROL.md; the table below), as the workbench's Reload modules
button (⇧⌘R, `build: true`) does; a service, a module added or removed, the boot selection, the port file or a store file is a boot. A boot starts from the shared snapshot store (`DIGI_SNAPSHOT_DIR`), so an unchanged card restores.
The kept daemon ends itself after 20 minutes with no request (`digi-emud --idle-exit 1200`; a running job counts as a request). A daemon a test or a tool owns is started with `--exit-with-stdin` instead and quits when its parent closes the pipe, so a killed parent leaves no daemon; a daemon started with neither flag (by hand, `emu:serve`, `Emu.spawn`) ends after 30 minutes with no request (free running alone is not activity; to keep a free-running daemon with no client, pass `--idle-exit never` or a number of seconds); the run directory name ends in a key of the `digi-emud` binary and the SHARC core library, so a daemon of another binary or core is never reloaded: that run starts its own.
Each device test run target (`test-device`, `test-device-full`, per file or single-file) is split into two cached tasks, `<target>--dt2` and `<target>--dn2`. The harness runs a file for one device when `DIGI_DEVICE` is `dt2` or `dn2`; the device runs set it and list it as an input, so they run in parallel and a file's floor is its DN2 device run. The target without the suffix is a no-op parent with the same inputs that runs the device runs that exist. A file has only the device runs of the devices it runs on: they come from `devices` (`["dt2"]` or `["dn2"]`) on its `metadata.runtimeAcceptance` record, else from the `ports` of its module, else both (`fileDevices` in `tools/nx/device-tests.mjs`). A file that pins one device in its source (`devices: ['dt2']`, `describeOn('dn2', ...)`, `dn2Tests`) must declare it; `workspace:device-keys` checks this. While iterating, run one device with the device run, e.g. `pnpm nx:pilot run <project>:test-device--<file>--dn2`, or with a Vitest name filter on a per-file or single-file target: `pnpm nx:pilot run <project>:test-device--<file> -- -t 'DN2 1.12'` (or `'DT2 1.17'`). The filter is part of the cache key, so a filtered result never stands in for a full one. It does not reach the files through the no-op `test-device` parent, and the ui-demo, ui-preview and conformance titles use lowercase device names.

A record's `devices` is a list of device ids or a capability selector, `{ "where": "capabilities.dsp", "is": "sharc" }` (a value equal to `is`) or `{ "where": "patch_sets.emulator", "contains": "core/health" }` (a list holding the element), which `recordDevices` (`tools/nx/device-tests.mjs`) resolves through `devices/*.toml` to the matching ids before device runs are made; use it for a test of a capability so the record names no device.

A device that boots cold and has no ready snapshot (the Syntakt, `st`) is named by the file: `devices: ["st"]` in its `runtimeAcceptance` record gives `<target>--st` and nothing else (a file without `devices` still runs on `dt2` and `dn2` only). A capability selector (`devices: { "where": "capabilities.dsp", "is": "sharc" }`) can bring in the Syntakt too. That device run is not cached, because `dist/bytes` holds no daemon key, image hashes or patchkit key for it. The Syntakt's DSP is its peer CPU (`[capabilities] dsp = "peer"`), and the modes mean what they mean elsewhere ([finding 209](findings/209-syntakt-link-mode.md)): the default `link` and `zero` run the audio frame clock without the peer program (the boot is cached per mode like any ColdFire-only boot), `link` also answers the peer's mailbox as its receiver does; only a test that reads the peer's own work (its PCM, a word it wrote, the program itself) declares `dsp: 'cold'`, which runs the peer program, boots cold with no snapshot and costs about 3 times the host CPU. `dsp: 'sharc'` on the Syntakt is that same peer program. Its daemon is the no-core build `digi-control:daemon-nodsp` (`daemonBinary` in `packages/test-support/src/emulator/devices.ts`; `DIGI_EMUD_ST` names a binary). The test runs its own `patchkit apply` for the plan (it imports `runtime/patchkit.ts`) because `dist/bytes/images.sha256` covers the acceptance devices only.
`--store ID,ID*,synth:NAME:BSS,file:SRC=DEST` boots the daemon on a card whose module store holds those modules (`*`: also in the saved selection; `synth:` needs BSS bytes of arena, so it never fits; `file:` puts a host file or folder at `DEST` of the store), which the MODULES list of `core/digikit-menu` needs; each list has its own kept daemon.

For a no-argument DN2 preview, `mise run dk:menu` (`dk:dev --menu`) opens the real DIGIKIT menu in a visible browser faceplate;
`mise run dk:ui-demo` (`dk:dev --module test/ui-demo`) opens the separate [`test/ui-demo` fixture](../tests/fixtures/modules/ui-demo/README.md), a content module with its own SETTINGS row (the tenth, after the system package's DIGIKIT row). See [visible previews](DEVELOPMENT.md#visible-preview) for the quick start. Both start or reload their kept daemon with the same DSP mode as
`dk:dev` (`link`), navigate to the menu, then open `/panel.html` through the live Vite proxy on an available localhost port against that exact daemon.
The command prints the exact panel URL. `dk:dev` without a preset writes screenshots without opening a browser (`--no-panel` does the same for a preset).
Keep the command running while using the panel. Ctrl-C stops its browser server and keeps the emulator for the next reload;
`mise run dk:dev -- emulator --stop` or `mise run dk:dev -- emulator --store 'test/ui-demo*' --stop` stops the respective emulator.
The commands also write `out/runs/devreload/dn2/digikit-menu.png` or `module.png`. Use `dk:dev` directly to choose DT2, load a particular module or card store, or provide another key script.

For a content module, `mise run dk:module ID [--device dn2|dt2]` (`dk:dev --module ID`) packs its card `.dkm`, selects it for boot and opens the MODULES list in the live faceplate (a machine: its source row; a tool: its DIGIKIT menu row; a fixture of type `raw` with its own SETTINGS row such as `test/ui-demo` or `test/design-stories`: that row, the last of SETTINGS). `--keys` after a preset runs after the keys that open the view, e.g. `dk:dev -- --module test/design-stories --keys 'shot:first'` writes `out/runs/devreload/dn2/first.png` (a story). It uses the `emulator` patch set. The module is packed in full and runs on `link`, a machine or effect included: its DSP code does not run, so there is no sound (see the DSP mode below). `dk:module` is a preset of the generic `dk:dev` path: the same module file keeps the daemon, and a changed module is reloaded by the runtime without a boot (other changes boot). `mise run dk:module ID --stop` stops it. See [visible previews](DEVELOPMENT.md#visible-preview) for aliases and selection behavior. This interactive preview does not replace the module's acceptance checks.

`dk:dev` runs the emulator in DSP mode `link` on every target of a device with a DSP, a peer CPU included (`DEFAULT_DSP`, `packages/test-support/src/emulator/dsp-mode.ts`). The patched stack loads and the DSP link is
acknowledged, but no DSP code runs: the cost is that of a ColdFire-only run, and a DSP crash, sound and DSP timing are not checked. Every call prints the mode on its first line (with the reason when given). The real SHARC
(about three cores) runs only on `--dsp sharc --why "TEXT"`, for audio or PCM, a word the DSP writes, or a crash or timing of DSP code; `--dsp zero` boots without a DSP. `--dsp sharc` without `--why` is refused before
anything is built, and `--dsp` does not combine with `--test` (the test file declares its own mode). The workbench and the desktop app keep the SHARC for audio; to listen to a module, use them. On the Syntakt, whose DSP is a peer CPU, no flag runs `link` (the audio frame clock and the answered mailbox), `--dsp zero` leaves the mailbox unanswered, and `--dsp sharc --why "TEXT"` runs its real DSP, the peer program (reported as `cold`: no snapshot, about three times the host CPU); the single mapping is `dspOnDevice` (`packages/test-support/src/session-policy.ts`). A device with no DSP of any kind boots cold and refuses an explicit `--dsp`.
Each DSP mode has its own kept daemon directory (its name carries the mode); a daemon of another mode is never reused, it ends by its idle exit (20 minutes) or by `--stop`, which stops the kept daemons of the target in every mode. The mode and audio status are checked after connecting and reloading.

Services of the card come with the store. A service id in `--store` (a module with `role = "service"`, for example `core/services/machines`) is packed to a `.dks` (`patchkit services --pack-dir`) and put at `services/<name>.dks` with the port file of the device's firmware at `ports/<device>-<version>.dkport`. A stored module that needs a service gets that service without being listed: `patchkit services` ([PATCHING.md](PATCHING.md#which-services-a-module-needs)) reads the NEEDS items of the packed `.dkm` files and maps them to the service modules of the manifests; the device tests read its answer, which the pack target writes as `<leaf>.services.json` (`neededServices` in `packages/test-support/src/rig/service-files.ts`). So `mise run dk:dev -- emulator --device dn2 --store 'test/dyn-dn2*' --keys 'tap:SYN,shot:syn'` brings `machines.dks` along. The packed services are written to `<run dir>/pack/services/` on each run and the port file comes from `dist/ports` (packed without firmware; nothing is bound).

The daemon method is `dev.reload` (docs/CONTROL.md). It applies the modules again and compares the result with the running image:

| Path | When | What runs | Measured (PGO daemon, warm) |
| --- | --- | --- | --- |
| `swap` | only UI layer modules differ | restore the cached main-screen state, write the module bytes | DN2 1.4 s, DT2 1.7 s (apply 1.2 s, restore 0.3 and 0.4 s, write under 1 ms) |
| `boot` | the runtime, any other module, or a non-MAIN section differs | load the new image | cold boot DN2 5.3 s, DT2 10.2 s; image booted before: 0.3 s and 0.5 s |
| `none` | nothing differs | nothing | apply only, 1.2 s |

`dk:dev` reports these paths as they are, and `modules` for a content module that the runtime reloaded (the next section).

A `dk:dev` round for a UI change is about 3.6 s per device, with a two-key-step script of 1.8 s included. Build costs: Rust runtime 2.3 s,
C object about 0.3 to 1 s. The first run of a module set starts the daemon and boots the patched image (DN2 9 s, DT2 10 s with warm caches).
The harness stays the final proof: a swap shows what a change looks like and is not a substitute for `module:check`, the runtime suites or a
boot of the real image. `tools/emulator/boot_phases.py` measures where a boot of the workbench's patched image spends its time (cold and
warm `firmware.load`, `state.load`, first run of our runtime).

### The log check of a command

Every `dk:dev` call and every `wb` command that talks to a runtime reads the runtime's log, so an error is never missed. The one rule is `packages/dk-session/src/log-check.ts` (host
tests: `packages/dk-session/tests/log-check.test.ts`); the tools only call it, over the `LogCursor` of `runtime-events.ts` (anchor, new boot, lost events).

- At the start the command takes the position of the log and, from the position the last command left, reads what happened since. At the end it reads on, prints one line for each
  warning, error, crash record, refused or failed module load (`MOD_LOAD`, `MOD_DSP` below 0) and safe or core-only boot, and keeps the position for the next command.
  Lines are `error   #12 3.402s MOD_LOAD  debug  result=-48 (debug not loaded: ...)`; a quiet log prints nothing.
- Events since the last command are marked `[since the last command]`. A restart in between and events the ring dropped before they were read have their own line (`warning since the last command: the runtime restarted`).
  They are reported and never fail the command that did not cause them.
- Errors are: an event with the error flag or level, a crash or fault record, a refused or failed module load, a safe or core-only boot (INFO says it when there is no log), and a debug module that was loaded when the command started and is gone at its end
  (`DEBUG_MODULE`; a restart that refuses the old debug module). Warnings are events at the warn level. The command exits 1 when its own log has an error it did not expect.
  `--expect-log KIND[,KIND]` names an expected kind (`MOD_LOAD`, `SAFE`, `UPLOAD`, ... or `DEBUG_MODULE`); the line is shown with `(expected)`. A name that is no log kind is refused.
- Without the debug module there is no log: the command prints one line with the reason INFO knows (a core-only boot, a module refused at boot with its load status). `wb` does not fail for that alone.
  `dk:dev` put the module on the card, so there its absence is an error (`DEBUG_MODULE`, expectable like any kind): a card that refuses `digikit/debug` exits 1.
- A start that could not take the position (INFO failed, no log yet) cannot tell the command's events from older ones: the log is then read at the end, reported as "since the last command" with one note line,
  and never fails the command. When `dk:dev` stops a kept daemon for a boot, the log of the old daemon is read and printed first (the crash that made the reload fall back), and its errors count for the exit code.
- One rule for reading: a failure to read the log (INFO or a page that fails, a position that cannot be saved) is a note line (`log: could not read the log: ...`) and never a failed command, in `dk:dev` and `wb` alike.
- The events of the command are saved: `dk:dev` writes `<out>/<device>/log.txt` (`out/runs/devreload/<device>/log.txt`), `wb` writes `out/runs/device-log/<port>/<time>-<command>.log`. The position is kept per daemon
  (`<run directory>/log-position.json`, shared by `dk:dev` and `wb --emu`, not locked: two overlapping commands report the same span twice, a harmless duplicate) and per device port (`out/runs/device-log/<port>/position.json`).
- `dk:dev --json` carries the report in the field `log` (`debugModule`, `since`, `during`, `failing`); `wb --format json` prints it as one line `{"event":"log", ...}` on stdout (the text lines go to stderr).
- `dk:dev --test FILE` prints the same lines for the kept test daemon at its end (the log of the run, or of the whole boot when the run started the daemon); the test's own result is the exit code.
- Every `dk:dev` card has `digikit/debug` (the log, PEEK and this check need it) unless the target or `--store` names it. It adds one module file of the card and its arena; see the measured cost in the PR.
- The check adds INFO and about three log pages at the start of a command and the same at its end (a few milliseconds on the emulator).

### Debugging a device test: `dk:dev --test`

Debugging a device test through Nx boots a fresh emulator on every run. `mise run dk:dev -- --test FILE [--device dn2]` (FILE: the path of a `*.device.test.ts` from the
repository root; the device defaults to `dn2`) runs that one file's vitest against a daemon kept per device and mode (`out/runs/patchkit/run-test-<device>-<mode>-b<key>`), which the
first run starts and later runs attach to (`Session.attach`; the daemon ends itself after 20 idle minutes, or by `dk:dev --test FILE --stop`). First it runs Nx for the file's half
target with its command replaced by `true`, so exactly the tasks the half depends on run (builds and packs of the changed modules; cached tasks cost seconds), then the vitest with the
environment the gate gives the half. Each case still reloads its baseline into the kept daemon, so the changed modules are what the case runs.

It is a debugging path, never proof: gates always start fresh daemons, and the write watch of the rig is off (it needs the daemon's environment at start). A rig that needs a fresh daemon by
its nature (`lifecycle: 'fresh'`, an empty start) refuses with a message: run it through Nx. It goes through the host-process supervisor and the session watchdog, and sets no timer.
`DIGI_KEPT_TEST=1` (set by the command) is what makes a reusable rig attach.

The prelude of `dk:dev` itself (the `patchkit`, port files, `plusdrive`, system package and the daemons, the Syntakt's no-DSP one included) is one `nx run-many` instead of six Nx runs, and it is skipped when no file it
builds from changed since it last finished (`dist/dk-dev-prelude.json`; edits under `modules/`, `tests/`, `docs/`, `apps/` and the TypeScript packages do not run it; `DK_DEV_PRELUDE=full` forces it).
The module's own objects are built by `dk:dev`'s `patchkit build`, as before.

### RELOAD of a content module

A content module (a machine, an effect, an LFO shape, a code-only module) is reloaded without a boot: the new `.dkm` is uploaded to the path of the old one and the runtime's
`RELOAD` command (0x06, capability bit `RELOAD`) swaps it (docs/plans/extension-model.md E5). The reply only says the job is queued; `RELOAD_STATE` (0x07) gives `phase` (1 running, 2
finished), `result` (0 is ok), `step` and `unloaded` (1: the old module was torn down, so a result other than 0 means it is not loaded; 0: a refusal or an abort left it running). The command itself answers `E_NOT_FOUND` for a path no loaded content module came from and `E_FORMAT` for a service file. Clients: `DkSession.reloadAndWait(path)` (TypeScript, `{ result, unloaded }`), `Uploader.reload_and_wait(path, step)` (`tools/device/dkupload.py`, `(result, unloaded)`),
`wb transfer reload PATH...` and `wb transfer install ID... --reload` (the install, then a reload of each loaded module; a module that is not loaded or whose reload is refused goes
through the select and restart as before), and `dk:dev` (a content module that is loaded already is put on the card and reloaded; a refusal or a failed reload falls back to a boot).

The runtime refuses a reload, with the old module untouched, in this order: `E_SAFE_MODE`, the transport playing or paused or unreadable (`E_RELOAD_PLAYING`), an open upload (`E_STATE`), `E_CARD_BUSY`, a module
whose SETTINGS page is open in the DIGIKIT menu (`E_RELOAD_MENUS`; menus a module built itself are detached by core/ui at the unload), a module whose service refuses (`E_RELOAD_ROUTED`; no service refuses today: the fx service tears an effect down on any route),
then the file itself (any load check; another module name is `E_FORMAT`; a dropped key is `E_RELOAD_KEYS`; a plan failure over the live set is the plan's code, `E_MISSING` for a service
that is not loaded). While it runs the module's commands answer `E_BUSY`. A drain or teardown that does not end in about 4 s (or 1800 UI passes) gives the old module its tick and commands back (a teardown answers busy only before `fini`); a DSP loader that holds rows it could not clear is retained until the next boot, and every reload is then refused at once with `E_RELOAD_RETAINED`: restart the device. A DSP part that stalls (no image or row goes out for the budget) is cancelled and the job ends with `E_DSP_XFER`. A reload that fails after the old module was torn down leaves it not loaded, as a plain unload does. A service reload (`services/<name>.dks`) takes its consumers down with it: when it is torn (a busy restore that times out mid-closure, or a new file that fails after the take-down) the closure stays down until a restart, and the boot record says so (each consumer that was ACTIVE is FAILED with the reload's code, the service's code is in the log, `unloaded` is 1). Every job that got past the checks, whatever its result, rebuilds the machine list, writes gap rows for the machines that did not come back and frees the placeholder rows. A silent window (the machine's voice row is a
placeholder, the machine row reads MISSING) lasts from the teardown to the new row.

### LOAD and UNLOAD of a content module

The same job loads and unloads a content module without a boot (docs/plans/extension-model.md E5c; capability bit `LIVE`). `LOAD` (0x08) takes the store path of a `.dkm` that is on the card and that
no loaded module came from; `UNLOAD` (0x09) takes the path of a loaded module and leaves its file on the card. Both take the body and give the reply of `RELOAD`, and `RELOAD_STATE` (0x07) is the
progress of whichever job runs (its last byte `op`: 1 load, 2 unload, 3 reload) (steps: load check, load, DSP part, done; unload check, quiesce, unload, done). A load answers `E_LOADED` for a path that is loaded, a service file is `E_FORMAT`, and a
module needs a free selection index (`E_SEL_COUNT` at 8). A finished unload has `result` 0 and `unloaded` 1; after a load `unloaded` is 0. Clients: `DkSession.loadAndWait(path)` and `unloadAndWait(path)`,
`Uploader.load_and_wait(path, step)` and `unload_and_wait(path, step)` (`tools/device/dkupload.py`), `wb transfer load PATH...` and `wb transfer unload PATH...` (exit 1 when a path was refused or failed), and, from
the DIGIKIT menu, `dkrt_live(op, path)` with `dkrt_live_state(out)`.

Refusals, in the order of the reload list above, with the old state untouched: safe mode, the DSP retained, the transport, an open upload and card operations apply to all three; the module's menus
(`E_RELOAD_MENUS`, the open settings page) and the services' refusals (`E_RELOAD_ROUTED`; none today) to an unload and a reload; the file checks and the plan over the live set (`E_MISSING` for a service that is not loaded:
the service loads at the next boot) to a load and a reload. The `E_RELOAD_*` codes keep their names and also answer an unload and a load. An unload of a module that a track uses leaves a gap row, which plays the first
stock machine's sound, as after "untick and restart". The boot record then says `UNLOADED` (state 8) for that selection index; a later load of the same file takes the index its path had at the boot (else a free one that no boot path owns, else a new one) and
the numbers it had.

Host tests: the job over a scripted system and the loader's live load and unload (`pnpm nx:pilot run core/runtime:rust-tests`), the selection index rule (`boot::pick_index`), a real packed module loaded, unloaded and loaded
again (`core/runtime:test-assembly`), `packages/dk-session/tests/live.test.ts`, `packages/workbench-core/tests/reload-modules.test.ts`. Device tests: `runtime/core/tests/reload/reload-bookkeeping.device.test.ts`
(a code-only module loaded and unloaded outside the boot selection, `test/sine` unloaded and loaded again through `wb transfer`, the placeholder row of the absent machine, machine type, voice row, LOADS state and capacity after the load; the host side of the index, state and file bookkeeping is the assembly test; the refusals, counters and soak of the job are unit tests and the service contract suite; a sample-pool module loaded, bound, unloaded and loaded again: `modules/machine/digikit/shot/tests/shot-pool-unload.device.test.ts`, DT2).

Device tests: `runtime/core/tests/reload/reload.device.test.ts` is what is heard, on the real DSP: one capture of a held note over the reload to a build of `test/sine` an octave up (made by `packModuleVariant` in `tests/regression/runtime/module-variant.ts` from a temporary copy of the module directory): the old pitch, silence, the new pitch. `reload-bookkeeping.device.test.ts` is the rest, on `link`: the reload of a code-only module, the one real refusal while the transport plays, five more reloads (20 with `DIGIKIT_TIER=full`) with the capacity as it was, an absent machine, and (DT2) a project that finds a reloaded machine again. `reload-fx.device.test.ts` reads the sound of an effect on the master route and a send effect over a reload (level, knob value reaching the DSP row, swap windows, page open, send bus: the service's counts, residue and soak are the contract suite's cases 3, 6, 7, 11, 12 and 13), `reload-menus.device.test.ts` (the real core/ui reports the menu object of `test/entry-demo`, then the reload is refused; the counting itself is unit tests in `core/runtime`). Host tests: `pnpm nx:pilot run core/runtime:rust-tests` (the job over a scripted system, the loader's reload steps, the placeholder rows)
and `core/runtime:test-assembly` (a real packed module reloaded twice), the service contract cases 9 to 12b (a reload takes over the parked row and a failed one leaves the gap row; `cargo test -p dkrt-svc-machines --test contract`; the fx service has its own reload case in `services/fx/tests/contract.rs`).

## Inputs

Tests that lack an input skip with a reason; `pytest -rs` lists them.

| Input | How to provide |
| --- | --- |
| Stock images in `firmware/` (DT2 1.17, DN2 1.12) | README "Firmware files". `DIGI_FIRMWARE_DIR` replaces the folder for every tool and test. `DIGI_EMU_SYX` and `DIGI_EMU_SYX_DT2` override the coupled tools' paths. |
| Native SHARC library, shared core | `mise run gen:native-lib` (firmware-free); `SHARC_NATIVE_LIB` overrides. `mise run gen:core` builds the generated core. |
| Module toolchains in `out/tools` | `mise run patch:toolchains` (about 15 min); `uv run python -m tools.patchkit.pk_toolchains status`. Selache builds `selas`, `seld` and `seldump` only: `selcc` does not compile at the pinned revision, and only two tests use it (they skip without it). On Apple silicon with an Intel Homebrew in `/usr/local`, the m68k build compiles for x86_64 (`CC`/`CXX` with `-arch x86_64`) so it links the Homebrew libraries; set `CC` and `CXX` yourself to override. |
| Objects of content modules and fixtures in `out/cache/dko/v<N>` (`N` is the object format's `GENERATION` in `packages/dksharc/src/dko.rs`, which every object key takes too: raise it when the bytes of an object or of its `.prov.json` or `.names.json` sidecar change and no source did; worktrees share `out/`, and entries of other generations are ignored, never deleted) | Not committed. The Rust tests that scan the repository (`Library::scan_repo`), `module:pack`, the workbench app's library read (it packs the run-time modules of a device in-process), `dk:run`, `dk:dev` and the web gallery build the stale ones on demand (`patchkit build` does it by hand). Without the m68k-elf toolchain the Rust tests that need them print `SKIP` and return, except under `DIGI_REQUIRE_TOOLCHAINS=1` (set by the patchkit `rust-tests` Nx target), where they panic with the install command (`uv run python -m tools.patchkit.pk_toolchains m68k`). A checkout with an empty `out/` passes after the first build. |
| Ready inputs | `mise run emu:ready -- dt2` or `-- dn2` (about 2 min). Its helpers build against the shared core (`mise run gen:core` first; `SHARC_GEN_DIR` overrides). It writes to the `[acceptance] ready_dir` directories of the device files; the patchkit harness and the device tests read the same key. `DIGI_PK_READY_<DEV>_<VER>` overrides the directory for the harness and the tests. |
| Device generated cores `out/native/{dn2,dt2}-audio/gen` (AOT blocks) | `mise run perf:aot -- dn2` (about 4 min, then about 6 min for the first coupled build against it) or `-- dt2 --card-image IMG`; from the ready inputs, the SHARC database is built when missing. A DN2 core made otherwise (`sharc_dn2_aot`, from a capture) is kept: the tool refuses to overwrite it. Regenerate after a `CORE_FINGERPRINT` change. |
| Captures `out/captures/*.dt2cap` | Not reproducible from the repository; those tests stay skipped. |
| Opt-in switches | `LIVE_AUDIO_DEVICE_TESTS=1` opens a real audio device; `--slow` runs long firmware runs. |

On a fresh clone, README "Setup" covers `patch:toolchains`, `gen:core` and `emu:ready`. For the device tests add the device generated core and the daemons (DN2 shown; DT2 is the same with `dt2` and its `.syx`):

```sh
mise run perf:aot -- dn2                 # device generated core (about 4 min)
pnpm nx:pilot run digi-control:daemons   # daemons for the device tests
```

Sections, the SHARC database and the ColdFire dump (analysis inputs): [TOOLS.md](TOOLS.md#analysis-inputs).

A contributor with one device's firmware only can run `mise run module:check ID --device dn2` (or `dt2`): it resolves the
daemon of that device and runs only its device runs of the device tests.

Device suites (`test:stock`, `test:fx*`, the Nx `test-device` and `test-conformance` targets) also need:

- Pinned daemons: `DIGI_EMUD_DT2` and `DIGI_EMUD_DN2` point to built `digi-emud` binaries
  (`mise run emu:serve -- --build-only`). `test:stock` takes `DIGI_EMUD`. The gate sets these from
  `build-daemons`.
- Complete ready inputs for each device, including the validated DSP files.
- Module artifacts for the device targets: `dist/modules/<device>/<leaf>.dkm`, built by the Nx `pack` and `pack-aliases` targets.
  `DIGI_RUNTIME_MODULES` (optional) overrides the directory. The gate packs the fixtures of the selected records and the modules named in `DIGI_CONFORMANCE_MODULES` with one `nx run-many`.
- `DIGI_PATCHKIT` (optional) names the patchkit binary. The Nx targets and the gate use `dist/patchkit/patchkit`; without it the tests build patchkit once through `patchkit.py bin`.
- DT2 card samples at `out/runs/patchkit/samples` ("Card folders" below).
- plusdrive: `test-device` builds it through `plusdrive-format:cli` (`dist/plusdrive/plusdrive`, also `DIGI_PLUSDRIVE`). The gate builds it before samples-live.

FX route and track SEND acceptance runs in the device tests of the owning modules
with `pnpm nx:pilot run <module-id>:test-device`. `tests/regression/runtime` keeps the shared helpers only. The legacy Python `fxroute` and `fxroutes` scenarios are retired;
their offline data and comparison helpers remain.

Details of the runtime and module fixtures: [tests/regression/README.md](../tests/regression/README.md).
FX coverage: [tests/regression/scenarios/README.md](../tests/regression/scenarios/README.md).
All device suites share `tests/regression/vitest.config.ts` with the projects `stock`,
`runtime`, `conformance`, `fx-dn2` and `fx-dt2`. A device project runs one file at a time. Moved tests
import helpers as `@digi/regression/<path under tests/regression>` and packages as `@digi/test-support`,
`@digi/dk-session` and `@digi/control-client`; the config and `tsconfig.json` resolve them for files
under `modules/` and `tests/conformance/`.

### Card folders

`out/` is one folder that all lanes share. Two folders of `out/runs/patchkit` matter for cards:

- `samples/` holds the three DT2 test sounds (`card_check.make_samples`). It writes a file only when the file is missing or
  wrong, and it puts the whole file in place with one rename. The TypeScript card builder and the device test keys read this
  folder. A `digikit/` folder in it comes from an older lane: nothing new writes it.
- `card-content/` holds the folders that patchkit cells and `dkprobe` mount (`cell_card_folder`): the sounds of the device, if
  it has a sample card, and the system package of this checkout. The name of a folder is a hash of its contents. A folder is
  built beside its place, moved there with one rename, and never changed. So two lanes with equal content use one folder, and
  two lanes with different software never use the same one. The owner is `CardFolders` in `tools/emulator/card_check.py`.

`clean_runs --runs-days N` removes an entry of `card-content/` that no run has used for N days ([lanes](LANES.md)).

## Layout

The test directories and the device-test harness folders (`packages/test-support/src`) are in [docs/LAYOUT.md](LAYOUT.md#test-directories-and-harness).

## Test files

The kind of a test is its file suffix; where a test lives says what it covers. Tooling derives both, and `node tools/lint/test-contract.mjs` (Nx target `workspace:test-contract`, a `lint` dependency) enforces what follows from them.

| Suffix | Level | Runs | May import |
| --- | --- | --- | --- |
| `x.test.ts` | `test` | `mise run test`: the host Vitest projects (`vitest.host/*.json`) | no emulator, daemon, firmware or boot helper |
| `x.page.test.ts` | `test` | the same: a unit test on a DOM | the same |
| `x.contract.test.ts` | `test` | the same, from the one `contract` project (`vitest.host/contract.json`: every `*.contract.test.ts` in the repository, wherever it sits, runs once there): beside the shared helper it proves, over a fake (`FakeDaemon`, `panelRig`) | the same |
| `x.integration.test.ts`, `x.wasm.test.ts`, `x.hostc.test.ts` | `integration` | `mise run test:integration`: a built pack, the wasm build, a C compile | built artifacts, no firmware |
| `x.stock.test.ts` | `integration` | `mise run test:integration`, not CI | built artifacts and a stock image |
| `x.rig.test.ts` | `integration` | `mise run test:integration`: the SHARC-only rig (`module-rig`) | the rig |
| `x.device.test.ts` | `e2e` | `mise run test:e2e` and the merge gate: boots firmware on the emulator, one file per device run; selection by `test:changed` | emulator, daemon, boot helpers |
| `x.manual.device.test.ts` | `e2e` | on request through its mise task (`module:audit`, ...); the gate never selects it | the same |

The convention, in order of weight:

- **Suffix is the kind.** The level of a case in the ledger and the gate comes from the project that runs the file; the suffix is how a reader and the lint see it. the ast-grep rule `test-name-level` fails on a suffix outside this table.
- **Only a device test boots firmware.** Everything that can start a daemon or boot firmware is exported by one entry point per package: `@digi/test-support/device` (the folder `packages/test-support/src/device/`, with the sub-paths `device/*`), `@digi/control-client/daemon` (the folder `src/daemon/`) and the folder `tests/regression/device/`; the main barrels (`@digi/test-support`, `@digi/control-client`) do not export them. Only a `*.device.test.ts`, a `*.rig.test.ts` or a `*.integration.test.ts` imports an entry; any other `*.test.ts`, a `*.contract.test.ts` included, fails the ast-grep rule `tools/lint/rules/unit-tests-import-no-boot.yml`, by import path: a static import, `import()`, `export ... from` and `vi.mock`. A type-only import loads nothing and is fine; the owners' own `tests/` (`packages/test-support/tests`, `packages/control-client/tests`) test the helpers over fakes and are exempt, and a test named for one helper (`start-emulator.test.ts`) may import it. The files that still break the rule are `bootImports` in `config/test-contract-baseline.json` (host tests of the rig over a fake daemon, and stock and proof tests that boot firmware under a unit name). **The baseline only shrinks:** the check compares it with its version at the merge-base with `origin/main` (`tools/lint/ratchet.mjs`, shared with `config/inline-tests-baseline.json`), so a new offender fails, and `--write` refuses to record one. New code that boots goes behind the entry; a new helper that boots is added to `device/` and its `index.ts`.
- **"Contract" names contract tests.** A folder or a Vitest file with "contract" in its name holds `*.contract.test.ts` files only; a device test about a lifecycle, a daemon or a chain is named for that.
- **A type check is `typecheck`.** The `changed` tier runs the target `typecheck` and no other name, so a package.json script that runs `tsc` under another name fails the lint (`tools/lint/rules/tsc-script-is-typecheck.yml`). One project, one `typecheck`: the desktop's runs the UI source and its tests.
- **No level folders.** Folders are by feature (see "Test names and locations").
- **The refusal table names real tests.** `runtime/core/tests/refusal/refusal-table.ts` names the test that proves each load status. `workspace:test-contract` reads those test files (`tools/lint/refusal-proofs.mjs`). It fails when a test is renamed or removed; then change the row. The other checks of the table are in `tests/regression/host/refusal-table.test.ts`.

### Seam contracts (pilot: `canvas`)

A seam is a header with more than one implementation (`sdk/include/dk/platform/canvas.h` and `sub_canvas.h`: the C canvas of core/ui and the page canvas of the machines service). Its contract is one shared set of cases that every provider runs, so a consumer's device test needs to prove only what the firmware shows.

- **Name.** The cases are `sdk/tests/canvas/canvas.contract.test.txt` (`<seam>.contract.test.*`, the suffix of "Test files"); the C driver (`sub_driver.c`) and the reader (`cases.rs`) sit beside them, and each provider's runner (`canvas_conformance.rs`, `canvas/conformance.rs`) compiles the reader by path. The implementation files start with the seam name (`canvas_map.c`, `canvas_fw.c`, `canvas.rs`, `canvas_c.rs`).
- **Check.** `tools/lint/test-contract.mjs` takes the seams of its `SEAMS` list (just `canvas`): the header exists, a `<seam>.contract.test.*` exists, and a file under the listed implementation directories that mentions the seam starts with it.
- **Nx structure.** `sdk/tests/canvas/project.json` is the project `canvas-contract`. Its `test-host-c` target runs the two runners (cargo nextest over `dkui-host` and `dkrt-svc-machines`, filtered to the conformance tests); the project depends on the providers (`core/ui`, `dkui-host`, `dkrt-svc-machines`) and the consumers' device-test projects (`ui-views-tests`, `ui-native-page-tests`) on it, so `nx affected` sees the relation. A target is the whole rule: the CI `test` level runs the affected `test-host-c` tasks on every push, and no gate rule names the seam. The `platform-ui-views` area in `tools/nx/runtime-areas.json` stays: it is what narrows the device selection to the two consumers (the edges only add, since both already depend on `core/ui`), and a change of `canvas_map.c` selects the same 123 tasks (105 device runs) before and after the project.
- **Coverage is the trust metric.** Line coverage of the implementation files by the contract alone (no gate yet): `cargo llvm-cov nextest --no-report --include-ffi -p dkui-host -p dkrt-svc-machines -E 'binary(canvas_conformance) | (package(dkrt-svc-machines) & test(canvas::conformance))'`, then `cargo llvm-cov report --lcov` (the recipe of `mise run coverage`, "Coverage" in [DEVELOPMENT.md](DEVELOPMENT.md#coverage), narrowed to the contract; run it under `tools/nx/rust-env.mjs`). A line the contract misses is a case to write, or a line that only a device test can prove. Pilot numbers: `canvas_map.c` 178/186, `sub_canvas.h` 161/178, `canvas.rs` 142/204, `canvas_c.rs` 89/127; `canvas_fw.c` is firmware-only and not built on the host.
- **Not done: narrowing a consumer's recheck.** Skipping a consumer's device tests when the contract passes would need a selection rule (a change inside a seam's implementation, proven by its contract, selects no consumer). That is not implemented and not wanted until the pilot's coverage numbers and the test-impact-analysis measurement say how much it saves and how far the contract can be trusted.

## Test names and locations

**Location: the owner of the behaviour.** A test lives in `<owner>/tests/`. The owner is the code whose change should run the test: a service (`services/<name>`), a platform module (`runtime/platform/<name>`), a content module (`modules/<kind>/<author>/<name>`) or the runtime core. `runtime/core/tests/` keeps only runtime-core behaviour (boot, selection, diagnostics, capacity, providers). A service's or platform module's tests live with it: `runtime/core/tests/lfo` (tests `services/lfo`) and `runtime/core/tests/machines` (tests `services/machines`) are in the wrong place. The exceptions: the shared harness, stock-firmware oracles (`tests/regression`), fixtures (`tests/fixtures/modules`) and conformance (`tests/conformance`).

A `*.device.test.ts` is held tighter: it sits beside the code it proves, and of the exceptions above only the test fixtures are still allowed. The `ignores` of the ast-grep rule `tools/lint/arch/rules/device-test-beside-its-code.yml` name the allowed places; a new one elsewhere fails, `runtime/core/tests`, `tests/conformance` and `tests/regression` included. The older cases only shrink, but only the rule's total is compared: a PR that moves one listed test out and adds a new misplaced one passes CI with the baseline untouched, because only rule totals are compared; only the pre-commit hook objects.

**Folders: by feature, not by level.** `<owner>/tests/<feature>/` is one Nx project per feature; an owner with about five test files or fewer keeps a single `tests/` folder. No level folders (`tests/device/`): the level is in the file suffix. Rust unit tests stay beside their code.

**Host tests of a module.** The DIGIKIT menu's Rust host tests are the crate `runtime/apps/digikit-menu/tests/host` (`dkmenu-host`, tagged `test-only`), over the fake `<dk/platform/ui.h>` of `runtime/platform/ui/host`. A new test crate is cached, so of level `test`, unless its `project.json` says `"cache": false` ("Rust crates").

**Quick tests read one owner.** A quick test reads only its own owner's folder, the SDK, shared data and the shared test helpers; a test that joins two other real parts is an integration test. The layer check holds this (rule `test-reach`, `tools/nx/layercheck/test-reach.mjs`: the allowed folders are its one list `ALLOWED`; today's cases are `config/test-reach-baseline.json`, which only shrinks). It does not see everything: only literal relative paths, so a path built from a repository-root helper or a variable, a join split over functions or `push`, a package or Cargo dependency, an include found through `-I`, a Rust `extern` subject and a `#[cfg(test)]` block inside a source file pass unseen.

**File names: the behaviour, seen from outside.** `<behaviour>.<level>.test.ts`, the level one of: none (unit), `contract`, `integration`, `wasm`, `hostc`, `rig`, `device`, `manual.device`, and `page` (a unit test on a DOM; it fits the set as a unit test and is allowed as is). An integration test that needs a built pack (`peer-voice-host.integration.test.ts`) is selected by the `.integration` suffix under `modules/`. A device id is not in the name: a one-device fact says so in its record (`capabilities`, `devices`). No mechanism words (hook, cut), bug, phase or PR names, or vague nouns (`equiv`, `entry`, `misc`).

| Good | Not |
| --- | --- |
| `lfo-shape-output.device.test.ts` (behaviour) | `equiv.device.test.ts`, `entry.device.test.ts` (vague nouns) |
| `safe-mode.device.test.ts` | `frametype-hook.device.test.ts` (mechanism word) |
| `sample-pool-dsp.rig.test.ts` | `sample-pool-dsp-dn2.rig.test.ts`, `machine-rows-dt2.device.test.ts` (device id) |

**Case names.** `describe('<feature>')` and `it('<present-tense claim>')`, so a failure reads as a broken claim: "boot selection > picks the newest runtime on the card". Nx target names follow the file names.

**Enforcement.** No baseline. The names are ast-grep rules in `tools/lint/arch/rules`, run by `node tools/lint/arch-rules.mjs` (the `arch-rules` target and pre-commit): `test-name-level` (a suffix outside the set) and `test-name-no-device` (a device id or name in a test file path; its `ignores` are the folders that are one device's). `node tools/nx/test-names.mjs` checks the owner (a test project under `runtime/core/tests`, `services/<x>/tests` or `runtime/platform/<x>/tests` whose `implicitDependencies` name a service or platform module other than its tree and not the tree's own project). Both run through `lint`.

**Move and rename PRs.** A PR that moves or renames tests changes no assertion, and an assertion (content) PR moves nothing: never mix the two in one commit. Procedure of a move PR:

1. `mise run test:ledger` (before), on the base.
2. Apply the moves and renames; write the map file.
3. `mise run test:ledger -- --after`.
4. `mise run test:ledger -- --diff --map FILE`: no error, and the printed counts match the PR. Commit the map in the PR; delete it after the merge.
5. `node tools/nx/moved-lines.mjs --strict`.
6. `node tools/lint/arch-rules.mjs` and `node tools/nx/test-names.mjs` pass (the name and owner rules have no baseline).

**Pins and renames.** A pin is keyed by its own name, not by the test file's name:

- Rig pins (`<owner>/tests/dsp/pins/<module>.<device>.<case>.json`): keyed by the slug of the case's name. Renaming the file or the folder of a test orphans nothing when the `pins/` folder moves with it. A changed case name needs the pin file renamed to the new slug in the same commit; a case with no pin fails.
- Device PCM pins (`<test dir>/pins/<name>.pcm.json`, `pcmPinFile(import.meta.dirname, name)`): the name is a string in the test and the folder is next to the test. A move PR moves `pins/` with the test; an `it` title does not matter.
- Scenario pins (`tests/scenarios/*.json`, run by `gate-pins`): keyed by scenario id, independent of any test file.

A move PR therefore moves the pin folders with the tests, keeps the case names that key a rig pin (or renames the pin files), and re-runs the rig tests to see no pin fail.

## Selectors

A preview test (`apps/desktop/ui/tests/preview/`, the page driven in headless Chromium) names an element the way a user or a screen reader finds it, so a restyle or a reshuffle of markup does not break it.

- **A control is found by role and accessible name:** buttons, menus, menu items, fields, tabs, dialogs. `byRole(role, name)` takes the ARIA role (the `role` attribute, or the tag's implicit role) and the name (`aria-labelledby`, `aria-label`, the label, the text, then `title`). A string is the whole name; a RegExp is a pattern of it. `within` limits the search to an element. Only what is shown counts, so a closed menu has no items.
  `await p.click(byRole('menuitem', /^New Workspace/))`
- **A region, row or state with no accessible name gets a `data-testid` in the component**, named after the concept, and the test uses `byTestId(id)`: the dock and its panes, the notice strip, list rows, a loading state. Add one only where a test needs it.
  `<section data-testid="instrument-dock">` and `byTestId('instrument-dock')`
- **Never a CSS class, a position or a partial attribute match** in a test: no `.menu-row`, no `:nth-child` or index into `querySelectorAll`, no `[title^="Split"]`, `[aria-label$="x"]` or `[href*="y"]`. A class belongs to the style; a prefix match picks the first of several names (`$="Copy"` found Copy before Remove). Visible text is not a selector either: a relabel breaks it, so match the accessible name.

A `Locator` is also the JavaScript expression of its element (or null): interpolate it into `eval` and `until` code, `await p.until(`${byRole('dialog', 'New Workspace')}`)`, and `.all` is the array of every match. `click`, `pointerClick` and `rect` take a locator and throw, naming it and the count, when it matches nothing or more than one element: narrow it with `within` or a more exact name, never take an index (`.all` is for a deliberate multi-match). The ast-grep rule `tools/lint/rules/preview-selectors.yml` finds the strings used as a selector (the argument of `click`, `pointerClick` and `rect`; `querySelector`, `querySelectorAll`, `closest` and `matches` inside a script), and `tools/lint/preview-selectors.mjs` fails a class, a position or a partial attribute match among them. A selector kept in a constant is not seen. The offenders not yet migrated are listed in `config/preview-selectors-baseline.json` with the shared ratchet (`tools/lint/ratchet.mjs`); the check (`node tools/lint/test-contract.mjs`) fails on any difference, so the list only shrinks, and `--write` regenerates it after a migration.

## Writing a test

- Put the test in the directory of the code it tests.
- Import repo paths from `support.paths`. Never count parent directories.
- Import tools as `from tools.<owner> import <module>`. pytest puts the repository root and `tests/`
  on `sys.path` (`pythonpath` in `pyproject.toml`). Never change `sys.path`. A subprocess runs
  `[sys.executable, "-m", "tools.<owner>.<module>", ...]` with `env=python_env()` (`from tools import python_env`).
- Share helpers through `tests/support`. Never import another test module.
- Test file basenames are unique across `tests/`. There is no `__init__.py`.
- Mark long firmware runs `@pytest.mark.slow`. They are skipped unless `--slow` is given.
- A test that needs firmware or generated artifacts skips with a reason when they are absent.
- Lint and types come from `pyproject.toml`: new Python files are covered by `[tool.ruff] include`;
  add new typed files to `[tool.mypy] files`. Both run as commands in the gate target `python-checks`.

The session, boot-snapshot and card caches of the device-test harness (run dirs under `dist/session-cache/`, the shared `snap-cache`, content-named cards, live cards) are described in [packages/test-support/README.md](../packages/test-support/README.md#session-snapshot-and-card-caches-of-device-tests).

### Host C harnesses

A test of C that runs on the host compiler is a Vitest file beside the C it tests (`*.test.ts` in the owner's `tests/`; the harness
program is a `tests/*-host.c` file). `buildCHarness` from `@digi/test-support/c-harness` compiles it with the owner's sources, include
paths and defines into `$TMPDIR/digikit-c-harness/<hash>` (the hash covers the flags and every file the compiler reads, so an unchanged
program is not built again) and `run({ args, input })` returns `{ status, stdout, lines }`. The helper builds with AddressSanitizer and UndefinedBehaviorSanitizer (`C_SANITIZE_FLAGS`): a memory error or undefined behaviour stops the program, and the test output shows the report. A test that calls `cc` itself adds these flags. Linux also reports memory that is never freed; macOS does not, so such a leak shows in CI only. Have the program print one line per fact
(`name key=value ...`; `keyValues` parses a line) and assert on the values; a program that only asserts in C needs no parsing and fails on
its exit status. Examples: `runtime/platform/sample-pool/tests/pool-transport.test.ts`, `modules/tool/digikit/debug/tests/debug.test.ts`,
`sdk/tests/host-c.test.ts`. The sdk test and a module's `*.hostc.test.ts` (`test-host-c`) both sit at level `test`: the compiler builds the code under test, with no built artifact, no firmware and no pack (the CI runner and every lane have `cc`). Not all are small: `canvas-contract:test-host-c` is a cargo release build of three crates, and a core module's `test-host-c` depends on `fetch-objects` (`patchkit objects fetch`: the local object cache first, the objects branch by one `git fetch` only for an object the cache lacks). `mise run test` runs the affected `test-host-c` tasks (the module's C, its tests and the sdk, runtime core and port headers are its inputs) and `test:changed` those of the changed projects ([Which quick tests run here](#which-quick-tests-run-here)), and a run of them takes no heavy-run slot.

## Module-owned tests

A module keeps its tests in its own `tests/` folder. Content modules use `modules/<kind>/<author>/<name>/tests/`. Host test discovery scans the module roots.

- `test_*.py`, also in subfolders: pytest files. The basename is unique across the repository (prefix it with the module name). A helper
  next to the test is imported by name. Use `Path(__file__).parents[1]` for the module folder.
- `*.test.ts`: Vitest project `module-tests` (`vitest.host/module-tests.json`) (`pnpm test:host`), found recursively under the module roots.
- `*.device.test.ts`: device tests, registered in the owner's `project.json` (`metadata.runtimeAcceptance`, files relative to that
  project root) and run by Vitest's `runtime` project. Runtime acceptance is split by concern: `core/runtime-reload-tests` (reload, live, missing; `runtime/core/tests/reload/project.json`),
  `core/runtime-boot-tests`, `core/runtime-transfer-tests`, `core/runtime-diag-tests`, `workbench-core-transfer-tests` (`packages/workbench-core/tests/transfer/project.json`: `wb transfer`, beside the host code it proves),
  `core/runtime-storage-tests` and `core/services/samples-tests` (each in the folder of that name), the emulator checks in
  `emulator-checkpoint-tests`, `emulator-reply-tests` and `emulator-sharc-tests` (`packages/emulator/tests/<concern>/project.json`), with CF-only service commands and settings in nested
  `core/runtime-service-tests` and `core/runtime-settings-tests` (`service-commands/project.json` and
  `settings/project.json`). Each owner's `test-device` runs its files;
  `mise run module:check core/runtime` discovers and runs all owners serially.
  `pnpm nx:pilot run <module-id>:test-device` runs one module's files; `pnpm nx:pilot run <module-id>:test-conformance`
  loads the module through the shared conformance suite. Uploadable modules without a DSP image run
  with the zero SSI peer and no SHARC audio session; modules and services with a DSP part (a `.dks` with a DSP section, such as the DT2 `machines.dks`) retain coupled execution
  (`dsp: 'sharc'`) and the DSP registration wait; the zero peer never acknowledges a DSP transfer, so the card rig and `installModules` refuse a service with a DSP part in a session that is not coupled (`requireCoupledForServices`). A test that loads DSP parts but asserts no audio, PCM or DSP state runs with `dsp: 'link'` (the default): the link responder acknowledges the transfers and runs no DSP code ([CONTROL.md](CONTROL.md)); its cycle word and diagnostic block are fixed idle patterns (a test asserts no DSP load, health or fault from them, and `mem.read` of a DSP record reads constants), and a module's DSP code never runs, so a crash or hang in it passes. The mode is asked for or refused: a blank `small` first card or a device without a DSP throws instead of running another mode; a test that asks for it by name gets the refusal, and a `pcm.*`, `dsp.*`, `audio.*` or `sharc.*` call fails naming the mode, except `dsp.peek` and `dsp.peek_word`: the link responder keeps the words the ColdFire wrote through the code channel (`periph::dsp_shadow`) and answers those, and every other byte (never written, or written by the DSP: effect row words 12, 14 and 17, the call counter a row's state word names) is unknown, so `dspBytes` fails and `rows()` gives NaN for it. A test that asserts such a word, audio or frames keeps `dsp: 'sharc'`; `tools/devtools/link_memory_equiv.mjs` is the proof that the known words equal the SHARC's (`node tools/devtools/link_memory_equiv.mjs -- pnpm nx:pilot run <test-device target> --skip-nx-cache` runs the test in both modes with `DIGI_DSP_FORCE` and compares every `dsp.peek` answer; it prints mismatches and the unknown ranges). Both paths retain upload/restart, persisted bytes/hash, SDK contract,
  registration, UI and fault acceptance, including the same forbidden runtime log kinds. Task and
  cache ownership remain per module.
- `scenarios/*.toml`: digikit scenarios. `pk_digikit_scen list|run NAME` and the tiers find them in `tests/digikit/scenarios/` and `modules/*/*/tests/scenarios/`.
- `module:check ID`, `gate` and `test` select them. A change in the module selects its tests and those of the modules that depend
  on it; a change only in `tests/` runs python-tests (and `host` for `.ts`), no Rust or web step.
- A scenario that pins the PCM of a module lives with that module. A shared test needs "a module" only: it uses a fixture of
  `tests/fixtures/modules` (`test/sine`, a dynamic machine on both devices; `test/dyn-fx-gain`, an effect; the table is
  [Fixture table](#fixture-table) below), or a made-up id such as `acme/demo` when nothing is built. A list of all shipped modules is a scan of
  `modules/{machines,fx,tools}/*/module.toml`, never a literal list.
- `mise run check:layers` (rule `self-contained`): no tracked file outside a module's folder names its id or path. Docs, `*.md`, `.agents/`
  and the fixtures may. `host = true` in `[module]` exempts a module the workbench speaks to (the remote control service).

### Fixture table

`tests/fixtures/modules/<id>` holds the test modules (author `test`). Each is the one canonical subject of the cases in the second column; a new test
reuses a fixture before it adds one. Layers: **host** (Vitest or pytest, no device), **assembly** (runtime assembly tests and patchkit Rust tests), **rig**
(SHARC-only rig), **device** (emulator). A fixture marked *patch-time* is applied to the firmware by patchkit (`[[prim]]` or core patches), not loaded from the card.

| Fixture | Canonical subject for | Layers |
| --- | --- | --- |
| `sine` | The small dynamic machine of the SDK contract (pitched sine, one LEVEL parameter, both devices); the DSP source other fixtures share; pitch checks | host, assembly, rig, device |
| `sine-hold` | The sustained probe of target scenarios with a `[stimulus]`: the DSP of `sine` with its 2 s end moved out (`SN_LIMIT`), a thin wrapper; the fixture card carries it instead of `sine` | device (workbench fixture) |
| `dyn-dn2` | A machine with four parameters of different ranges on the DSP of `sine`, on both devices (Digitone II: its own SYN page of four knobs): registry rows, needs inference, capacity, project round trip | host, assembly, device |
| `dyn-fx-gain` | The effect contract: insert effect, GAIN knob, upload, persistence, kit save; the trace marks (`DK_TRACE_LOG`, `DK_STEP`) that exist only in a `--trace` build (zero-cost proof `trace.rs`); owns the gain DSP the wrappers share | host, assembly, device |
| `dyn-fx-gain-b` | A second effect with the same gain under another module id (another effect id) and other defaults (0.25, MIX 64): two effects in one kit; wrapper of the DSP of `dyn-fx-gain` | host, device |
| `dyn-fx-gain-bipolar` | A signed knob (BIAS, -64 to +63) and the routes master and send | device |
| `dyn-fx-gain-both` | Routes: master and send allowed, default master (`dk_fx_set_routes`); wrapper of the DSP of `dyn-fx-gain` | device |
| `dyn-fx-gain-send` | Routes: master and send allowed, default send; the FX ROUTING popup; wrapper of the DSP of `dyn-fx-gain` | assembly, device |
| `dyn-fx-gain-sendonly` | Routes: send only; wrapper of the DSP of `dyn-fx-gain` | assembly, device |
| `commit-demo` | A multi-feature commit: a machine with three parameters (latched, click action) and an effect with routes; the golden lowered records; refusals | device, rig |
| `local-ping` | The provider fixture: a `.dks` of the service `local-ping` (export `local_ping_value`, resident query `dk_service_query_v1`) over an owner object with the lifecycle, tick and query parts; it counts the consumers that attach and detach, the ticks, and answers the counters | host (`provider_contract`), assembly, device |
| `local-step`, `local-step-user` | The owner's two-phase call (`Owner::step`) on the device: the boot's first step makes one nested call inside the owner (refused, counted) and its act re-enters the service; the user is the client that imports its export so the provider loads; a thin wrapper of the source of `local-ping-user` with the export renamed | device |
| `local-ping-user`, `local-ping-user-b`, `local-ping-old-user` | Consumers of `local-ping` (the NEED path; the old user has a minimum version the service does not meet) | assembly, device |
| `local-payload`, `local-payload-user` | The payload fixture: a `.dks` of the service `local-payload` (lifecycle, query and the `Payloads` part; its install answers `Pending` a number of times the body says, kind 1 slow and kind 2 fast; `check` refuses a body that starts with 0xfe) and the module that carries a slow and a fast body for it (`[[object]] payload =`). Separate from `local-ping` so that the device tests of `local-ping` do not move | assembly |
| `local-patch` | A `.dks` of the service `local-patch` that takes one `[[patch]]` of the firmware: two bytes (the dead size bound `cf.filter.site.test_bound`, a code site that changes no behaviour), written at load with a value its start computed and restored at unload; the refusals of the patch entries (stock check, declared length, value that does not fit) | host (`svc-rt`), assembly, device |
| `local-patch-user` | The consumer of `local-patch` (a hard need that loads it); a thin wrapper of the source of `local-ping-user` with the export renamed, a module of its own because it imports another service | assembly, device |
| `svc-test` | The service fixture: a `.dks` of the test-only service `svc-test` with exports `dk_svctest_ping` and `dk_svctest_hits` and one hook | host, assembly, device |
| `svc-test-user` | A module with a hard NEED on `svc-test` (the provider and NEED path of the loader) | host, assembly, device |
| `lfo-shape` | A service-type module that emits one `lfo_shape` record (key from `DK_KEY_SHAPE`); a test makes a second file with the same key by renaming a copy | assembly, device |
| `lfo-shape-b` | A second shape (name STEP) under another module id, so another shape key: two shapes in one boot (numbers 7 and 8), a gap below the highest number; wrapper of the code of `lfo-shape` | device |
| `shortcut-demo` | A module with a hard NEED on the `shortcuts` service: the action `hint` and its default keys (hold [TRK], press [YES]) as the const tables `dk_module_actions` and `dk_module_bindings` (the exports of the module, the callbacks in the module's entry, the card without the service) | host, assembly |
| `action-tables` | The const tables `dk_module_actions` and `dk_module_bindings` as the ColdFire compiler lays them out (a trigger with `off`, a value, a binding of a key group): the proof that `patchkit pack` reads the structs at the offsets of `[limits.module_shortcuts]`; no behaviour | assembly (`packages/patchkit/tests/artifact_module_shortcuts.rs`) |
| `menu-row` | A DIGIKIT menu row that opens a full-screen view: what every module's row does (opens, NO closes, opens again, UNLOAD takes it away), so that no module proves it again | device (`runtime/apps/digikit-menu/tests/zero/`) |
| `declared-tables` | A parameter table (`dk_module_parameters`) as the ColdFire compiler lays it out: the layout checks of `<dk/platform/declaration.h>` compile, and `patchkit pack` reads, checks and exports it; no behaviour | assembly (`packages/patchkit/tests/artifact_module_declaration.rs`) |
| `entry-demo` | The module entry point: `dk_module` with `init`, `tick`, `fini`, `menu`, settings, log, time, an absent optional service; the module that owns a menu object (its `menu` function builds a submenu with `dk_ui_menu_new`, a reload detaches it) | host, device |
| `ui-views` | The module screens of core/ui: a content module that adds two SETTINGS rows (`dk_ui_settings_row`), opens a full-screen view (frame, text, key handling), the stock text input (`dk_ui_text_input`) and an overlay; an unload closes its view and rows | device (`runtime/platform/ui/tests/ui-views/`) |
| `dyn-demo` | A raw module loaded from the card store with a counter in its `tick`: load, unload, store format, names | host, assembly, device |
| `dyn-demo-stray` | The ColdFire memory audit: `dyn-demo` that writes one word outside its block | device |
| `files-proof` | The public read-only listing boundary of the files API (deferred notifications, no tick) | host, device |
| `file-write` | Store file writes from an I/O job (create, write, close, abort, delete, hash) started by service commands; cut and PlusDrive cases | host, device |
| `file-write-b` | A second copy of `file-write` under another name and command range (two modules writing) | device |
| `settings-a` | The module settings API: put, get and remove through service commands, read in `init`. Also the public Workbench settings descriptor. | assembly, device |
| `settings-b` | The same code as `settings-a` under another module name and command range (two modules, one key) | device |
| `dyn-crash` | The one fault injector, set by the store file `cfg/crash-after.bin` (delay, mode, place): a CPU exception, a reset or a hang a number of blocks into the UI loop (crash capture, safe mode), a reset in `init`, a fault in the boot animation callback (`bootscreen`); no file, no fault, so each test asserts the fault happened | assembly, device |
| `dyn-dsp-hang` | A machine whose DSP routine never returns after a few blocks (fault trace) | device, rig |
| `dyn-fx-hang` | A send effect whose process routine never returns (fault trace, log follow) | host, device, rig |
| `dyn-fx-nan` | A send effect that outputs NaN: the fault count and the row switch-off after eight faults | device, rig |
| `dyn-guard-nan` | A machine that outputs NaN while a voice is active: the voice guard of `core/dsp-voice` | host, device, rig |
| `stock-pool` | Calls to the stock DT2 sample loader, reload and purge from the command task and the loader worker | host, device |
| `track-select` | Adds a sample to the pool of another module's table through SysEx commands | host, device |
| `cal-kernels` | Five machines of synthetic SHARC+ kernels with known instruction counts (alu, dm, mem, branch, mix) for the calibration profile `kernels`; its machine rig runs `module#id` specs and is not in the conformance suite (the kernels run about 20,000 instructions a block, over the voice budget) | host, rig |
| `dsp-facts` | Probe: cycle counts, instruction semantics and core register values on the SHARC+ core, one framed word per block | host, device |
| `sharc-probe` | Probe: RECIPS and RSQRTS over a fixed sequence, one framed word per block | host, device |
| `step-beacon` | Probe: stores a call counter in the module step word on every call | device |
| `ui-demo` | A content module: its SETTINGS row opens a menu with one row of each kind, text page, list, side panel, confirm, choice and toast (`dk_ui_settings_row`) | device |
| `native-page` | Native callback page cycling, parameter edits, local zoom and clipped drawing | host |
| `usb-echo` | The bulk interface of `core/usb-bulk`: echo of every buffer on EP2 IN from an I/O job | host, device |
| `input-probe` | The input adapter: SysEx commands press keys and turn encoders through `core/input` | device |
| `svc-echo` | Service commands: `dk_host_register` and an echo of the request body | host, device |
| `intro-ticks` | The boot animation takes: the tick hash (the faults in the frame function are `dyn-crash`, place 2) | device |
| `card-info` | Read-only eMMC and eSDHC register diagnostic of the card tool | host |
| `c-demo` | A C module that needs 64-bit division, remainder, multiplication and shifts (libgcc helpers); inferred needs | host, assembly, device |
| `synth-decl` | The code of the synthetic capacity modules (`packages/patchkit/src/dkmsynth.rs`) | assembly |
| `cf-demo` | *Patch-time.* Code, data and bss placed in `cf.expansion` | assembly, host |
| `rust-demo` | *Patch-time.* A Rust crate in `cf.expansion` | assembly |
| `registry-demo` | *Patch-time.* The generic primitives: a registry, a section copied from the image with appended rows, a counting hook | assembly, host |

## Moved lines

`node tools/nx/moved-lines.mjs [--strict] [BASE] [HEAD]` (defaults `origin/main`, `HEAD`; diff from the merge-base) is the static proof of a code move or split: it matches removed against added lines (trimmed, blanks dropped) as multisets across all files and reports the counts, then the `new` and `gone` lines per file with line numbers. `use`/`import`/`mod` lines and visibility-only changes (`fn` to `pub(crate) fn`) are listed apart as noise. Exit 0 always, or 1 with `--strict` when a line is new or gone. `--help` prints usage.

## Test ledger

The ledger lists every test case of the repository with its runner, Nx project, target and level, so a refactor of targets, helpers or
test files can show that no case was lost. It changes no test, target or gate behaviour and runs no test.

```sh
mise run test:ledger                                          # writes dist/test-ledger/before.json of this worktree (seconds from sources)
mise run test:ledger -- --after                               # writes dist/test-ledger/after.json
mise run test:ledger -- --diff [--allow FILE]                 # before.json against after.json
mise run test:ledger -- --compiled                            # the exact listing: about 5 to 15 minutes; one cargo list at a time
```

Levels come from `tools/nx/test-levels.mjs` (one table of the current target names): `test` (no firmware, no emulator),
`integration` (real built artifacts or the SHARC-only rig), `e2e` (firmware in the emulator or a scenario sweep), `test?` (a Rust crate
whose project.json sets `cache: false`: its tests may read firmware, the generated core or `out/` data) and `unknown`
(a test-like target nobody has placed). A case is `{id, runner, project, target, level, file, name, devices?, dsp?}`; the id is
`runner|file|full name` and does not change when a case moves to another project or target. Sources: Vitest (each project is
collected with a name filter that matches nothing, so describe bodies run and hooks do not; the regression projects get a
nonexistent daemon path, so no emulator can start), `cargo nextest list` through `tools/nx/rust-env.mjs`, `pytest --collect-only`
(also `-m slow`), the Nx graph and `metadata.runtimeAcceptance` (devices, dsp). Whatever cannot be listed is in `unlisted` with its
reason: scenario sweeps (`pins`, `smoke`, `card`, ...), crates that link `sharc-gen`, and files that do not collect on this checkout
(a missing wasm build or `out/` input). The command prints the case counts by level and runner and the top unlisted reasons.

The default files sit under the worktree's own `dist/`, so lanes do not overwrite each other's before-file (`out/` is shared by all lanes);
`--out FILE` writes elsewhere and `--diff OLD.json NEW.json` compares any two. `--diff` prints counts of added cases, the ids of removed cases and the cases that changed level, project or target; it exits 1 when a
removed id is not in the allow file (one id per line, `#` comments, a trailing `*` matches a prefix). A diff of a ledger with itself is
empty and exits 0.

`--diff OLD NEW --map FILE` proves a rename or move PR. The id changes with the file and the name, so a rename is a removal plus an
addition; the map (committed in the PR, deleted after the merge) says which pairs are one case. Lines, `#` comments allowed:
`OLD_ID -> NEW_ID`; `OLD_ID -> NEW_ID [devices,dsp changed]` when the case's devices, dsp or level changed (name each);
`OLD_ID -> dropped: covered by ID` for an assertion drop; `runner|old/file.ts|* -> runner|new/file.ts|*` for a whole file with its
names kept. It prints the counts of renames, drops, level moves and added cases no line explains, and exits 1 when a removed id is
neither mapped nor allowed, a target or covering id is absent from NEW, an attribute changed without its marker, or a line names an
id that was not removed (stale). Pins are checked by folder (a pin's name is not in the ledger): every `dsp/pins/*.json` and `pins/*.pcm.json` under the old tests folder of a mapped case must exist at the same place under the new folder and be gone from the old one; a pin renamed with its case title is declared `pin OLD_PATH -> NEW_PATH`. The logic is `tools/nx/test-ledger-map.mjs`.

## The gate

### After main moves

A PR whose local device gate passed merges on that gate plus green CI. When `main` moved since the gate, the passed tests count: merge `origin/main` into the branch and push; CI and the merge queue check the result. Run device tests again only when the merge had conflicts. CI runs firmware-free integration tests; after merging main, run what it doesn't and your change reaches, per `test:changed`'s `integration` line.

### Merge queue

PRs to `main` merge only through GitHub's merge queue (AGENTS.md "Merging"):

1. A ready PR gates at once in its own lane: `mise run test:all` on main plus the PR. At most two gates run at once; with more ready, queue order decides who gates first. The PR's Gate section records the selected line and the `main` commit the gate ran on.
2. With the gate green and the PR approved, `gh pr merge N --auto` puts it in the queue.
3. If `main` has not moved since the gate's base, the queued PR merges on green CI.
4. If `main` moved, merge `main` into the branch ([after main moves](#after-main-moves)): no device rerun unless the merge had conflicts. Then run the tests of the conflicted area, or the gate again, in the same lane (the Nx cache is per worktree, so another lane reruns everything). Red: fix, rerun the failed targets; when the fix takes more than about 20 minutes, requeue behind the next PR.
5. Merge trains: with 3 or more PRs waiting, small PRs that touch separate files gate together. Check file overlap first; a non-doc conflict means the PR leaves the train. Merge them into one local train branch from `origin/main` and run one `mise run test:all`, plus any proof a PR names (smoke, pins). Then merge each PR in order, each with its head unchanged and CI green, and a Gate section that names the train. When the train goes red, split it and rerun only the PR that reaches the red target. A pure move or rename merges on static proof without a device gate ("Code moves and renames" in AGENTS.md); a docs-only PR needs no device gate.
6. A disk-guard refusal ("refusing to start: N GB free") is not a failure: rerun just those device runs after freeing space; that completes the gate. When the disk fills, check Time Machine local snapshots first (`tmutil listlocalsnapshots /`); only the user deletes them.
7. While the queue drains, heavy work outside the queue pauses on the keeper's request. Instruction-count and parity checks (load-independent) may continue.

### Gate device parallelism

`tools/nx/gate-selection.mjs` (`invocations`) makes the calls that run the device selection of the gate as one `nx run-many -t <all selected targets> -p <their projects>`,
so Nx starts the per-file device runs (`test-device--<file>--<dev>`) side by side; before 2026-12 it ran one `run-many` per distinct target, one
after another, and per-file names are unique, so a gate ran one device run at a time (introduced in 98d53f1a9). A target that a project of the
call defines without the selection selecting it (a generic name such as `test-device--dn2` shared by several projects) goes in its own
call, limited to its selected projects.

`--parallel` is `deviceParallel` in `tools/nx/resources.mjs`: `DEVICE_RUNS_AT_ONCE` (4, the one named setting) capped by the Nx task
count of the budget. `emu-slot.mjs` still admits each emulator by slots and the core budget, so 4 is a ceiling. Raise
it only after a gate at the higher value shows the same failures and a shorter wall time. `mise run test:plan` prints the calls (the
printed `device proof now` command, under 10 runs, has no `--parallel`: Nx then uses `NX_PARALLEL`).

### Gate selection

Nx selects by project. `pnpm nx:pilot show projects --affected --base origin/main` prints the selection
without running it.

- The gate projects `gate-smoke`, `gate-card`, `gate-stock`, `gate-fx-dn2`, `gate-fx-dt2`, `gate-pins`,
  `gate-fast-roots` (`fast-roots`), `gate-dt2-tone` and `gate-rust-modules` (in `tools/gate/` or `packages/emulator/tests/firmware/`; the latter runs only the `elektron-native-boot` tests, patchkit has its own `rust-tests` and `rust-tests-integration`) carry their inputs as positive
  `{workspaceRoot}` globs in their target inputs. Nx affected ignores negated (`!`) inputs, so inputs
  that decide selection (`rust-modules`; the [suites](#suites) are picked by folder) must be
  positive globs.
- `gate-fast-roots` replays fixtures built from the current runtime and fails when interpreted guest instructions per audio second (or, where a budget sets it, generated-block entries per audio second) exceed `tools/emulator/fast_budgets.json`, the sign that runtime patches bar hot generated regions or the generated core lacks links for hot blocks. It runs with a change of the emulator, so a runtime change that slows the emulator shows later. DN2 has two cases: `first-boot` (the state right after the first boot) and `reset` (the state after a guest soft reset, which installing modules and Apply & Restart boot into another kit with effect sends active; about 40% more host work). DT2 keeps its first-boot state, so it has one case. `gate-fast-roots:fixtures` builds the fixtures first, with the daemon from `digi-control:daemons`; the fixture key covers the project's `fixtureKey` input (no tests or Markdown), and the store keeps the newest 4 keys per device.
- Module projects with device tests depend on `regression` (harness), `digi-control` (daemons),
  `patchkit` (packs) and `devices`; shared SDK contract/compiler surfaces are explicit target inputs.
  Only modules with `test-conformance` also depend on `conformance`. A change in a dependency selects the modules that use it. The module targets
  `test-device` and `test-conformance` hash `^production` of their dependencies. `production` is the
  named input in `nx.json` (default minus `{projectRoot}/tests/**`, Markdown and `surface.toml`); for `regression` it is
  the harness only (see `tests/regression/project.json`). So a change to a stock test, a golden, an FX
  scenario, a host test or another module's tests still selects the dependent modules, but their device
  results replay from the cache. Packs still run (they are not cached).
- Build and pack inputs share `sdk/decl`, `sdk/dsp` (including `sdk/dsp/contract`) and `runtime/core/vectors`. From `sdk/include` a pack or object build reads only the headers its sources include: `packSourceInputs` (`tools/nx/pack-inputs.mjs`) scans `#include` and `.include` over the build sources and the headers they reach, with the lookup order of the build (the including file's directory, the modules' `build/gen`, `src`, `include`, then the dirs of `tools/patchkit/toolchain/pins.toml`). A computed include is not seen. An object build (`build-objects`) reads the same source inputs plus the patchkit production, not the production of every graph dependency. Full-input device tasks do not
  hash them; they hash the built bytes (see "Cached targets"). `tools/devtools/emu-slot.mjs` is no device input: it only schedules.
  The SDK sources under `sdk/src` are linked into every content module with C sources (the packer builds them into one library and
  keeps the functions the module calls), so `sdk/src/**/*` is an input of the pack of each such module, and the stored object of
  each content module carries the library digest in its `source_sha256`. A module whose bytes do not change keeps its device
  results (full-input device tasks hash the built bytes). `dkui-host:rust-tests` names the picker sources and headers compiled by
  its build script. Module and Cargo source ownership remains project-wide. Public headers and the SDK contract retain broad selection.
  `sdk:check-generated` names the shared generator inputs and all generated output surfaces, including outputs
  outside `sdk`; changes to generator output paths must update this list. It excludes `sdk/src`, `sdk/templates` and the hand-written
  `sdk/dsp` files (only the generated includes `dsp/contract/dk_{machine,fx,sample_pool}.inc` are inputs). `sdk:test-host` does not hash `sdk/src` either:
  its tests compile public headers and fixtures only.
- `tools:python-checks` and `tools:python-tests` run on changes to tools, tests, modules, sdk, devices, Python and
  Cargo manifests, and the patchkit, dkheader, control and plusdrive packages. `python-checks` runs ruff, ruff
  format, mypy and `patchkit gen --check`. `python-tests` first runs
  `tests/patchkit/test_pk_current.py` (module and port staleness), then the Python test files that
  `tools/devtools/py_select.py` selects by the diff: the gate test (`PY_GATE`), the `PY_SUITES` the
  change triggers, the tests that reach a changed module in the import graph, and the changed tests.
  One process runs one file.
- Inputs name the toolchain by version (runtime inputs such as the pinned `rustup run <version> rustc -vV`, node versions), not by
  `mise.toml`, so task edits in `mise-tasks.toml` do not select every project.
- If the selection is wider or narrower than the change can reach, fix the inputs and edges in
  `tools/nx/*.mjs` or the `project.json` files.
- The merge gate uses `nx affected` to select the other targets from changed declared inputs, including dependency outputs; device tests, conformance and [suites](#suites) are selected by folder ([Device test selection by ownership](#device-test-selection-by-ownership)). A selected task with an unchanged key replays its cached result. Use `nx show target inputs PROJECT:TARGET --check PATH` to inspect direct file inputs and `mise run test:plan` to see task selection. After a change to untracked firmware, snapshots or override binaries, or to what `tools/nx/device-inputs.mjs` or `coupled-inputs.mjs` hash, run named targets or the full tier.
- Shared loader and public SDK edits select the common machine and effect load fixture through the patched image and retain the other affected device behavior checks. Changes to an individual machine's or effect's private pack inputs select that shipped artifact's own load, as described in “Nx gate.” Use the owner targets for iteration and inspect `mise run test:plan` before the merge gate.

### Remote cache

All worktrees of a clone share one Cacheiro server on `127.0.0.1:47311`. Its state is in
`<git common dir>/nx-remote-cache` (config with a read/write and a read-only token, mode 0600).
Plain `pnpm nx:pilot run ...` and every gate tier read and write the cache when the server already answers
(`, remote` on the stderr line); only the gate starts the server.
`--skip-nx-cache` or `DIGI_NX_REMOTE=0` turns it off. `tools/nx/remote-cache.mjs` has `status` and `stop` subcommands
and sets the Nx variables only when the server answers.
The store has a 14-day TTL swept daily and no size cap.

The server always starts from the main worktree (the parent of the common git dir) with that checkout's `node_modules`, whichever lane
launches it first, so removing a lane never takes the server down. `node tools/nx/remote-cache.mjs status` prints the script the running
server was started from and warns when it is not the main worktree. A server that an earlier launcher started from a lane keeps running
from there until restarted: once, when no gate or test run is using it, run `node tools/nx/remote-cache.mjs stop && node tools/nx/remote-cache.mjs start`.
`tools/devtools/lane.sh --prune` keeps a lane that a running process uses, by command line, working directory or executable, and lists the pids.

Cached targets (module `test-device` and `test-conformance`, `gate-stock:stock` and the FX targets; the list is under "Nx cache") key on what the run consumes: the TypeScript import closure of the test files and the Vitest setup file (`tools/nx/ts-imports.mjs`), and the built bytes. The byte files come from build targets:

- The committed core objects (`**/build/*.dko.json`, outputs of `build-objects`) are held by the full key as outputs of that task. An object holds only content; its provenance is the ignored sidecar `.dko.prov.json`, which the key does not read. No digest file is written. A fresh checkout without toolchains gets objects and sidecars from the store by the index of the merge base (`patchkit objects fetch`, target `fetch-objects`); a change to a shared source needs a local build or the CI artifact.
- `patchkit:device-images--<device>` (one target per acceptance device, `tools/nx/device-image-targets.mjs`) runs `patchkit apply` for the acceptance firmware of its device (`CELLS` of `tools/nx/device-inputs.mjs`, from `[acceptance]` of the device files) and each patch set, and writes `images-<device>.sha256` (lines `<device>-<version> <set> image <sha256> plan <sha256> addrmap <sha256>`; the static `--modules` root lists of `image-roots.json` add `roots:<id>` lines) and `dist/bytes/images/<device>/`. A device run depends on the target of its own device only, so a `dn2` run builds no `dt2` or `st` image. The targets key on their own device's firmware, device file and ports (not the other devices'), and share the module manifests, the objects and the patchkit binary; their outputs do not overlap. `patchkit:device-images` is the merge of them: it builds nothing and writes `dist/bytes/images.sha256` (all devices); the readers of every device (the byte manifest, the gate projects, the assembly tests, `fast_roots.py`) depend on it. `patchkit:device-profiles` writes `images-<stem>-profile.sha256` for every device file, from the device files, so no run needs another device's images for them. Each device target runs its applies four at a time, so a run that needs all three devices may run twelve at once; most runs need one.
- `digi-control:daemons` writes `dist/bytes/daemon-test-<device>.key`: the daemon key without the patchkit sources and without the other devices' files. An unrelated workspace member leaves it unchanged; an emulator source edit changes it. It is the **guest key** (`emud-key.mjs guestKeyOf`, also written to `daemon-guest-<device>.key`): the same inputs over the files of `digi-engine` and the crates it reaches (`engine-files.txt` of the store entry: the daemon's dependency file without the files below a workspace crate the engine does not reach, from `cargo metadata`). `digi-control` (RPC, sockets, host folders, profiling, the snapshot store's eviction) depends on the engine and is no guest file, so a control-only edit keeps the device-test keys and is covered by the contract suite. The key adds the control constants `SCHEMA_VERSION` (`proto.rs`) and `SNAPSHOT_FORMAT` (`snapshot_store.rs`), so an RPC surface or snapshot format change rekeys the device tests and the snapshot store (`tools/nx/contract-pins.mjs` ties both to their pins). No list is kept by hand: the build fails (`emud-key.mjs engineAudit`) when the engine's own dependency file lists a file below the control crate. The device runs of the no-DSP devices follow `dist/bytes/daemon-nodsp.sha256`, the same key computed from the dependency file of the `daemon-nodsp` build (`emud-key.mjs nodsp-key`). There is no key over every file the daemon read: the uncached run of everything is `mise run test:full`. The guest key holds everything of the build as it was, except the PGO profile: the deny-list is the profile (path and content), `-Cprofile-use` / `-Cprofile-generate` with their path or directory, the `-no-pgo-warn-mismatch` switch and the `plain` marker (`emud-key.mjs withoutPgo`), and the scripts that only make profiles (`tools/devtools/pgo/*.mjs`, `native_pgo.py`, `wb_pgo.py`). rustc, every other flag (target features, llvm args, `CARGO_PROFILE_*`, features, the device) and the recipe scripts that set runtime env defaults (`digi_env.py`, `native_emu.py`) stay. The key of the generated SHARC core is the same rule (`core-key.mjs` `coreGuestKey`). A retrain therefore rekeys no device test: those inputs are the **build key** (`emud-key.mjs buildKeyOf`, `build-key`; `verify_build daemons` writes `dist/bytes/daemon-build-<device>.key`), the daemon store key still covers all of them and rebuilds the daemon. Only the **guard set** lists the build key of its device: the device runs of the basic device check on devices with a SHARC DSP (`tools/nx/build-guard.mjs`, read from `tools/gate/device-check-basic/project.json`), so a retrain makes those 16 runs new, and nothing else. A gate runs the DN2 ones; run `gate-device-check-basic:device` by hand to prove that a new DT2 binary boots and plays. `tools/nx/check-keys.mjs` fails when a guest key follows the profile, ignores a build flag, feature or recipe env file, or when a run outside the guard set lists the build key. Before and after a refactor that moves code between the engine and control, record `DIGI_TRACE=<dir>/` on both sides and compare with `node tools/devtools/trace_compare.mjs BEFORE AFTER`.
- `patchkit:cli` writes `dist/bytes/patchkit-test-<device>.key`: one sha256 line per repository file the build read, without other devices' files and test-only Rust, plus manifests, `Cargo.lock`, `.cargo/`, `rustc -vV` and the profile and rustflags environment. A patchkit edit that changes no packed byte selects no merge target. The key is of the `patchkit` program only: the host commands that shape no byte (`size`, the checks, `store dump`, `flash`) are the program `patchkit-tools` (`packages/patchkit-tools`, [patching](PATCHING.md#two-programs-patchkit-and-patchkit-tools)), which cargo keeps out of the dependency file the key is read from, so an edit there changes no device key. A device test that must run one imports `runtime/patchkit-tools.ts`: its key holds the `patchkit-tools` binary (`dist/patchkit-tools/patchkit-tools`, the output of `patchkit-tools:cli`) and the task runs with `DIGI_PATCHKIT_TOOLS_LIVE=1`.

A live test follows the patchkit key and runs with `DIGI_PATCHKIT_LIVE=1`; all test code starts patchkit through `runtime/patchkit-exec.ts`, which throws under Nx unless that variable is set (`tools/nx/check-patchkit-spawn.mjs`, run by `pnpm lint`, rejects any other spawn). `fx-evidence.ts` reads the gain pack's `needs` from `dist/bytes/pack-verdicts.json`. The full keys (`test-conformance-all-modules`, `stock-all-modules`, `test-device-full`) keep the patchkit binary and `dist/daemons.json`; merge and narrow keys leave out the driver packages (`DRIVER_ROOTS`) and the other device's files. A key also holds the pack outputs, the `plusdrive` and `dksample.wasm` outputs, the files in each record's `sources` and in `READ_BY_TESTS`, `config/emulator.json`, the emulator env switches, and the firmware, ready dirs and DT2 sample card (hashed by `tools/nx/device-inputs.mjs`, which also hashes `DIGI_EMUD`, `DIGI_PATCHKIT` and `DIGI_PLUSDRIVE` and the daemon overrides by content). A nonempty `PATCHKIT_MODULES` or `DIGI_PK_ROOT`, or any explicit `DIGI_RUNTIME_MODULES`, prevents cache reuse with a fresh runtime nonce.

### Check what a change selects

1. What the merge gate would run for your branch, without running it: `DIGI_GATE_BASE=origin/main mise run test:plan`. "Changing N files touches ..." counts the tasks whose declared inputs contain a changed file, by target; under each changed file or group the plan lists the tasks it selects. "Touching those tasks changes outputs read by ..." is the second step: a selected build task (for example `patchkit:pack-verdicts`) rewrites a file that device tasks hash, so they are selected too. A device task whose inputs did not change is not listed; its last result is replayed.
2. Which byte files key one device test: `pnpm nx:pilot show target inputs core/dynfx:test-device --json`, then read `depOutputs`. `dist/bytes/images-<device>.sha256` (patched images, plans and address maps of the device run's device) and `dist/bytes/daemon-test-<device>.key` (the daemon without the patchkit sources) key a merge target; `dist/bytes/pack-verdicts.json` keys a test that reads the `needs` of a committed pack; `dist/modules/*/*.dkm` are the packs it loads. `dist/patchkit/patchkit` and `dist/daemons.json` appear only on a full key (`test-conformance-all-modules`, `stock-all-modules`); a live test holds `dist/bytes/patchkit-test-<device>.key` instead. `files` in the same output lists the source files in the key, including the test's import closure. `show target inputs --check` lists file inputs only: a patchkit source edit selects live tasks through the key file (a dependency output), so check it with a graph diff or run `node tools/nx/patchkit-key.mjs` twice.
3. Which tests are live, and why: a test is live when its import closure holds `tests/regression/runtime/patchkit.ts` (it runs patchkit itself), or its record patches fixture modules. Look for `patchkit.ts` in the `files` of `show target inputs PROJECT:test-device--<file> --json` and follow the imports (`runtime-plan-modules.ts`, `dkm.ts`, `synth.ts` and `addrmap.ts` each import it); `show project PROJECT --json` shows `DIGI_PATCHKIT_LIVE` in the device run's `options.env`.
4. What an undeclared use looks like: a task that is not live cannot start patchkit, and the helper throws `patchkit needs: this task's cache key does not follow patchkit. Import runtime/patchkit.ts in the test (that marks it live), or read the result from dist/bytes (images.sha256, pack-verdicts.json).` `pnpm lint` also fails on a patchkit spawn or binary lookup outside `packages/test-support/src/rig/patchkit-exec.ts` (`tools/nx/check-patchkit-spawn.mjs`).

Overrides remain supported; these rare runs can write entries that will never be reused in local/remote
caches. Default runs retain a deterministic digest and do not scan override trees.
Specialized catalogue/files/LP0 card, patched-image, plan and boot-fixture overrides also prevent
reuse, because provenance can name further external files. LP0 case-selection flags are in the key.
Ignored/external edits alone do not trigger Git affected selection: invoke the owning Nx target
directly after changing an override binary/root or ignored firmware/ready/card input.
FX targets run the coupled-run binary, not a daemon. `digi-coupled:build` and `build-dt2` write
`dist/coupled-dn2.json` and `dist/coupled-dt2.json` (`coupled build --id-out`): the sha256 of the built binary and the store
key of the core library it loads, without paths. The FX key has this file (as a dependent task output), the named source globs `fxDn2` and `fxDt2` (they also
drive `affected`), and `tools/nx/coupled-inputs.mjs`. That digest covers the firmware and the ready inputs that
`tools/emulator/coupled.py` boots from (`[acceptance] ready_dir` of the device files, and the `DIGI_EMU_SYX*`,
`DIGI_COUPLED_SYX`, `DIGI_EMU_READY_DIR*` and `DIGI_EMU_DSP_*` overrides by file content). These are not the
patchkit ready dirs of `device-inputs.mjs`. Env in the key: `DIGI_FX_SWEEP`, `DIGI_FX_NO_AOT_SUBSET`, `DIGI_EMU_FAST`,
`DIGI_NO_PROGRESS_POLLS`, `DIGI_DT2_CARD` (its file content too), `DIGI_COUPLED_FEATURES`, `SHARC_AOT`, the `SHARC_FAST_*`
switches, `SHARC_BLOCKTRANS` and `UPDATE_GOLDENS`. The render cache (`out/cache/renders`) is keyed by content and is safe
to share. The tier targets write reports under `out/runs/fx-tier/<step>`; nothing reads them back. Not covered:
`SHARC_GEN_DIR` itself (the generated core enters through the store key of the core library in the identity file) and
`out/sections/*` (derived from the firmware file).
Not in the key on purpose: `dist/session-cache` and `<git dir>/snap-cache` (boot caches, cannot
change a result) and directory scans such as `modules/README.md`. Failed tasks are not cached.

## CPU budget of the gate

`pnpm nx:pilot` runs `tools/nx/nx.mjs`, the one Nx launcher. It computes a budget from the machine:
B = the performance core count on Apple Silicon, otherwise cores - 2, with a minimum of 2, or `DIGI_BUDGET=N`. A value already set in the environment wins over the derived one.

| Setting | Formula | B=4 | B=8 | B=12 | B=16 |
| --- | --- | --- | --- | --- | --- |
| Nx tasks (`NX_PARALLEL`), a lone run | 2 x max(1, min(B, floor(RAM GB/2))) | 8 | 16 | 24 | 32 |
| Nx tasks with other launcher runs alive | the row above divided by the runs alive now (this one included), at least 8 (2 x `DEVICE_RUNS_AT_ONCE`), at most the row above | 8 | 8 | 12 / 8 / 8 (2 / 3 / 10 runs) | 16 / 8 / 8 |
| Emulator cores E (`emulatorBudget`) | min(B, 8), or `DIGI_BUDGET` as set | 4 | 8 | 8 | 8 |
| Emulator ceiling (slots) | max(1, min(B, floor(RAM GB/2))) (B, not E) | 4 | 8 | 12 | 16 |
| Coupled (SHARC) emulators at once | floor(E/2) | 2 | 4 | 4 | 4 |
| `REGRESSION_JOBS` (Vitest workers per task) | 1 | 1 | 1 | 1 | 1 |
| `DIGI_JOBS` (emulator processes) | clamp(floor(B/2), 1, 6) | 2 | 4 | 6 | 6 |
| `CARGO_BUILD_JOBS` | the run's share: floor(B / (benchlock holders now + 1)), at least 2, at most B (no other holder: B); a run that takes a heavy-run slot: floor(B / `DIGI_HEAVY_SLOTS`), same bounds | 4 | 8 | 12 | 16 |
| `NEXTEST_TEST_THREADS` | a run of at most 3 tasks: floor(share / tasks), with the share of the row above, at most the idle cores minus the reserve, at least 2; else 2 | 2 | 2 | 2 | 2 |

Nx tasks are shared between launcher runs (`nxTaskShare` in `tools/nx/resources.mjs`, the runs counted by `LauncherRuns` in `tools/nx/launcher-runs.mjs`). Every launcher used to start the whole budget whatever else ran: ten gates at once put 240 tasks on 12 cores. An outermost run that runs tasks writes one sidecar `out/.benchlock.runs/<pid>.json` (beside the lock, so every lane shares it), removes it on exit, and counts the sidecars whose process lives (a dead one is deleted). A nested launcher (a gate's `nx`, a task that calls the launcher; marked by `DIGI_NX_LAUNCHER`) is not counted and inherits the parent's `NX_PARALLEL`. The floor is 8: device tasks hold an Nx slot while they wait for an emulator slot and the gate starts 4 device runs at once, so 8 leaves half the slots for lint, unit and build tasks. An explicit `DIGI_NX_PARALLEL` or `NX_PARALLEL` wins. The share is advisory: if a sidecar cannot be written, read or removed, the run counts itself alone and starts the whole budget. The count is taken when the launcher starts, so a run that then queues for a heavy-run slot counts while it waits, and a run that starts later does not shrink the share of the runs already going.

Nextest threads follow the run size. The launcher counts the tasks from the invocation alone (`runSize` in `tools/nx/nx.mjs`): `pnpm nx:pilot run P:T` is one task, `run-many -t T -p A,B` with explicit projects is projects x targets, and `affected`, all projects, tags and patterns are unknown. A run of at most 3 tasks has the machine to itself: each Rust test task gets floor(B / tasks) threads (B at B=12: 12, 6 or 4), at most the cores idle when the launcher decides (a 1 s sample) minus the reserve, so two sessions' narrow runs do not each take the whole budget, and at least 2; a wide or unknown run keeps 2 per task. `DIGI_NEXTEST_THREADS=N` or an already set `NEXTEST_TEST_THREADS` overrides it; the launcher's first line prints the value.
The values assume at least 2 GB of RAM per emulator. On Apple Silicon B is the performance core count, so a 12P+4E machine has B 12.
The emulators together may use at most `EMULATOR_CORES_LIMIT` = 8 cores: E = min(B, 8) (`emulatorBudget` in `tools/nx/resources.mjs`, the one function for it; on 12 performance cores with three heavy runs the machine had no idle time and unit tests hit their 5 s limit in about 5% of runs instead of 1 to 2%). An explicitly set `DIGI_BUDGET=N` wins over the limit (E = N). Cargo jobs, Nx tasks, script jobs and the slot count (`budget().tasks`, so that processes of two code versions look at the same slot files) keep the full B. The core budget of the queue, the capacity shown by the status report, the device-run parallelism and the emulator numbers in the launcher's budget line use E. A task has the cores of its DSP mode: a zero-DSP run (ColdFire only) uses about 1 core, a coupled run (`dsp: 'sharc'`) about 2 (`MODE_CORES` in `tools/nx/resources.mjs`: the p90 of 2918 status samples on a 16-core machine under load). The slot ceiling counts zero-DSP runs (12 slots at B 12, but only 8 cores, so the ninth one-core task waits though a slot is free); the core budget stops coupled runs from filling them: at most 4 coupled emulators (E / 2), or 8 zero-DSP ones, or a mix with cores 2 x coupled + zero at most 8. (Counting 12 slots of mostly coupled tests put the load at 60 and made each emulator about 3 times slower.)
A task that starts several emulator processes at once says how many in `DIGI_EMU_RUNS` (default 1): its cores are the mode cores times that, at most the budget. The fx tier targets (`tier-quick`, `dt2-tier-quick`, `tier-sweep`, `dt2-tier-sweep`) run `DIGI_JOBS=3` coupled-run shards and set `DIGI_EMU_RUNS=3`; the fx suites (`fx`, `fx-no-aot`, `fx-dt2`) run one coupled-run and are `sharc`. (They were declared zero-DSP with 1 core while running up to six coupled-run processes.) A slot is held while the task builds what it needs: `native_emu.py` builds `plusdrive` inside the task when a card is made, so a cold build holds the slot with no CPU use; build such prerequisites with a `dependsOn` target first.
The mode comes from the `metadata.runtimeAcceptance` record: `"dsp": "sharc"`; no field is budgeted as one core (`link` and `zero` cost the same). The Nx target passes it as `DIGI_EMU_DSP` (a conformance target takes it from the module: a dynamic non-service module is coupled). A test that needs the DSP (PCM, a DSP-written word or a machine or effect DSP path) and runs in a record without `dsp: 'sharc'` fails at run time: the session (`packages/test-support/src/session.ts`) throws on `pcm.*`, `dsp.*` and `audio.*` calls without it. A record that says zero while a file starts coupled sessions is not detected; the run takes 2 cores while the slot counted 1 (slower, not wrong): set `dsp` when a file passes `dsp: 'sharc'`.
`tools/nx/resources.mjs` holds this policy.

Several sessions run heavy work at once, so a fixed B per run oversubscribes the machine (four holders of the shared benchlock ran 48 rustc jobs on 12 performance cores, load 50 to 80, and starved the merge gate). Two rules keep the gate fast:

- Share: the launcher reads the live holders of `out/.benchlock.d` once at its start (`benchHolders`) and exports `CARGO_BUILD_JOBS` and the nextest thread base as `jobShare(B, holders)` = floor(B / (holders + 1)), at least 2 (`resources.mjs` owns it: the launcher is where B is computed, and the count is a read of the lock's sidecars, not a lock operation). The first run on an idle machine keeps B; a late arrival gets a small share. A run that takes a heavy-run slot ("Heavy-run slots") uses floor(B / `DIGI_HEAVY_SLOTS`, default 3) instead (`heavyJobShare`), because its holders are not known before it queues. An explicit `CARGO_BUILD_JOBS`, `NEXTEST_TEST_THREADS` or `DIGI_NEXTEST_THREADS` wins. The count is a snapshot (a run's share is fixed for its lifetime).
- No QoS clamp: on macOS both `taskpolicy -c utility` and `-b` confine work to the efficiency cores (measured under #1053: load about 116 with 60% of the CPU idle, rustc at 12 to 23% of a core, one sharc_gen compile 4 h 53 min instead of about 25 min). Heavy runs keep default QoS. Every `pnpm nx:pilot` run starts with `nice -n 10` (`tools/nx/nx.mjs`).

Each launcher run has its own budget, so several lanes could start more emulators than the machine runs well.
Module device targets and `test-conformance` therefore run behind `node tools/devtools/emu-slot.mjs --`. It takes one
of N machine-wide slots (lock files in `<git common dir>/emu-slots/`, N = the ceiling above), runs the command, and
passes on its exit status. The core budget alone decides whether a slot is taken: the load of the rest of the machine is not looked at, the OS scheduler shares the CPU once an emulator runs, and cargo builds run at a lower priority than emulators. One waiter at a time holds the
`admit` lock and decides: if the slots in use reach the ceiling it waits; the waiters are served in order, the longest expected run first (priority = seconds of the task's last passed run, kept per target in `<git common dir>/emu-slots/durations/` and shared by all worktrees, else a guess of 600 s for a coupled and
120 s for a zero-DSP task, so long coupled tasks start first and do not end the gate alone). The decision walks that order and admits the first waiter whose needs fit; a waiter that does not fit never blocks those behind it (a head that does not fit by cores may be overtaken at most 8 times, then nothing overtakes until it is admitted). A waiter that has waited 20 minutes (`AGED_MS`) goes before those that have not, the oldest first, so a short test is not pushed back without limit. A waiter fits when no emulator runs (work
never starves), or the cores of the running tasks plus its own do not exceed E. A task is charged its declared cores (the mode's cores times `DIGI_EMU_RUNS`). The admitted task writes its `cores-<pid>` file before the admit lock is released at once, so the next decision already counts it. The log shows
`emulator slot taken (M of ceiling), emulator slot waited N s`. With `DIGI_TRACE_DIR` set, it appends `wait` and `run` spans to `$DIGI_TRACE_DIR/slots-trace.json`, and a `refuse` event (`args.kind`, `args.reason`) each time a waiter's refusal kind changes: `slots-full`, `core-budget`, `admit-lock` (another waiter is deciding), `behind-waiter`. A gate that looks serial is read from these events. Overrides: `DIGI_BUDGET=N` sets B and E (the slot count and the emulator core limit, without the 8-core limit), `DIGI_EMU_SLOTS=N` is a fixed count with no core or order check, for an A/B.
Aged waiters (above) rank first. After them ranks a waiter whose Nx run (`DIGI_RUN_DIR`) has no emulator running, ahead of the other waiters that have not aged.
Priorities are absolute niceness values: the launcher runs at niceness 10 (`LAUNCHER_NICE`) and a `cargo build` started through `tools/nx/rust-env.mjs` at 20 (`BUILD_NICE`, with or without the build lock), both in `tools/nx/resources.mjs`. `niceCommand` adds only what is missing from the niceness of the calling process (`os.getPriority()`), and leaves the command unchanged when nothing is missing, so a launcher inside a launcher stays at 10, a build inside the launcher is at 20 and emulators keep the CPU. `taskpolicy` is not used (see "No QoS clamp"). Builds that the Python tools start themselves (`core_store.py`, `tools/emulator/coupled.py`, `native_emu.py`) do not go through `rust-env.mjs` and keep the priority of their caller: they are not lowered to 20 and run at the niceness of whoever started them.
One code version: the queue is shared by all worktrees, so every ticket and holder file carries `protocol` (`PROTOCOL_VERSION` in `emu-slot.mjs`), and a copy of `emu-slot.mjs` with a lower `PROTOCOL_VERSION` than the main worktree's re-executes the main worktree's copy once (a tie keeps the own copy; bump the constant with any admission rule change and any change another copy would misread). Version 4 holds emulators to E (8 cores). A waiter whose ticket carries another `protocol` is ignored by the decision, as head and as barrier (both versions look at the same slots, slot-0 to the slot count, and count the cores of every holder; a version 3 process admits itself up to B cores and version 4 up to 8, each by its own check, so during a version change together they may reach what version 3 alone allows, B cores): a copy with older rules decides about itself by checks this copy no longer makes. The main copy runs through `emu-slot-loader.mjs`, which imports it in-process and uses the own copy when it does not parse, import or export `main` (before any wrapped command runs); the child's exit status is passed through unchanged; the wrapped command never sees `DIGI_EMU_SLOT_SHIM`; SIGTERM, SIGINT and SIGHUP reach the child either way (`DIGI_EMU_SLOT_SHIM` guards the loop) and logs one line. A lane that predates this shim (or a checkout run on purpose from an old commit) cannot be redirected and speaks its own protocol.
Order limit: Nx starts twice as many tasks (2 x the slot count) as there are slots, so the order holds among the tasks that Nx has started;
A waiting task prints one line and waits without a limit; a lock of a dead process is taken over. The admit lock is stale after 30 s (`ADMIT_MAX_MS`) even when its pid lives, so a holder that never releases it cannot stop every waiter. The wait is outside
Vitest, so it does not count against test timeouts. The emulator gate targets are wrapped too (see the job rule below).

Formatting an emulator crate or `dkheader` changes the daemon key and the PGO key, so the PGO profile needs a retrain.

- For verbs that run tasks the launcher runs at nice 10 and takes no benchlock slot itself: emulator tasks and cargo builds take one
  when they start ("Benchlock slots"). `show`, `graph`, `--graph` and `--explain` run no task. Nx has no per-kind limit. No gate task is exclusive: a task with `parallelism: false` scheduled mid-run makes Nx wait for every running task to finish first, so do not add one. The `cli`, `digi-coupled` and `digi-control:daemons` builds run beside other tasks with the compile-job cap `CARGO_BUILD_JOBS` (the launcher's share, else floor(cores / `DIGI_BENCH_SLOTS`), `compileJobs` in `tools/nx/resources.mjs`).
- `DIGI_JOBS` is the only job variable. The `fx`, `fx-no-aot` and `fx-dt2` targets and the single-emulator gate targets (`card`, `dt2-tone`, `fast-roots`) run one emulator each (1 job), behind one `emu-slot`, beside device tests. The multi-emulator gate targets (`smoke`, `stock`, `pins`, `tier-quick`, `tier-sweep`, `dt2-tier-quick`, `dt2-tier-sweep`) keep their own `DIGI_JOBS` and run behind one `emu-slot` each like the others. `python-tests` runs with 2 jobs (`DIGI_JOBS=2`) beside other tasks, without a slot.
  `DIGIKIT_PART_JOBS` stays. One coupled emulator process keeps 2 cores busy.
- A no-progress watchdog (`packages/test-support/src/emulator/watchdog.ts`) is on by default. It starts with the daemon (`Session.start`
  option `onSession`), so it covers `firmware.load`, and it reads `status` over a second connection (`Session.watchStatus`):
  the status call answers while a load runs. It is the one owner of "the emulator stopped": it counts stalled polls, not seconds. A poll is
  stalled only when it was answered and none of the DSP frames, main loop hits, audio frames, `cf.icount`, `boot.icount` (the instruction
  count of a boot inside `firmware.load`) and the epoch moved; a slow reply that arrives, or a failed one, counts for nothing, so a
  loaded host never trips it. After 24 stalled polls (`DIGI_NO_PROGRESS_POLLS`; 0 turns it off) it closes the session and every pending
  call rejects with one error naming the stalled counters and the last pc. Three more cases close it at once or sooner: the control socket
  closed or failed (at the next poll); no reply to 36 polls in a row (1.5 times the stalled limit: a deadlocked or SIGSTOPped daemon; one late
  reply resets it); and a paused emulator with no job while a wait that needs the guest to run is pending (an emulated-clock or firmware-event
  wait, declared by the clock through `Session.awaitingGuest`), counted like a stalled poll, the error saying `waiting on a paused emulator: <wait>`.
  A memory read on a paused guest declares nothing. A livelock (counters move, the awaited event never comes) is left to the per-test backstop.
  `DIGI_NO_PROGRESS_MS` is gone and fails the watchdog start when set. Call sites await emulator operations with no timeout argument. A cold boot, a card-rig load and a
  multi-boot chain move the instruction counts; the counts are not monotonic (a soft reset or a snapshot restore lowers them),
  so a change in either direction is progress. A paused daemon without a job or a boot is idle and not counted. Host work (building a card)
  moves no counter and is not covered: a daemon is not asked to progress then, and only the per-test backstop applies.
- Host processes (the daemon, Chromium, Vite, dk:dev's helpers) are started, awaited and stopped by one supervisor
  (`packages/control-client/src/supervisor.ts`): a wait ends on the event (exit, ready line, socket, pid gone), there is one generous
  backstop per wait kind (`exit`, `ready`, `held`) defined there, and a stop is SIGTERM (or the polite quit RPC), then SIGKILL after a
  grace. A wait on a process ends the moment it exits, so `ready` covers only a live, silent process; it also bounds the work before the
  daemon has a socket (environment and image preparation, `supervisor.step`). A backstop error names what hung. The desktop preview's `stop()` and the daemon launcher go through it.
- One per-test backstop (30 min test, about 32 min hook) in `tests/regression/vitest.config.ts` guards the device and rig projects against a
  livelock; no project sets a tighter `testTimeout`. Host unit projects keep Vitest's defaults.
- Fixed waits are ratcheted by `node tools/nx/fixed-waits.mjs` (the `workspace:fixed-waits` gate command, a dependency of `lint`). It scans every
  `*.device.test.ts`, the helpers they import by a relative path (a path with a `tests/` segment) and `tests/regression/runtime/*.ts`.
  It also scans `packages/control-client/src`, `packages/test-support/src/device/session.ts` and the dk:dev process helpers. A timer or deadline
  (`setTimeout`, `setInterval`, `sleep(`, `Atomics.wait`, `AbortSignal.timeout`, `timers/promises`) fails outright in any scanned file
  except the two owners of wall time, `packages/test-support/src/emulator/watchdog.ts` (emulator liveness) and
  `packages/control-client/src/supervisor.ts` (host processes, and `quiet(ms)` for pacing between polls); there is no comment or baseline
  escape. A test or helper that needs a limit asks the owner. Fixed settles of emulated time are counted per file against
  `tools/nx/fixed-waits.baseline.json`: `waitClock(`, `advanceLong(`, `.settle(N)` and `{ ms: N, why }` (`ui.wait`, `until`). Bounded
  waits (`until: { view | stack | event | state | drained }`, `events.until(..., { withinMs })`) are not counted. A rise fails with the file and line
  and points to `until: { view: NAME }` (a view named in `[ui.views]` of the device file) or a runtime event (`packages/dk-session/src/runtime-events.ts`). A fall also fails until the
  smaller baseline is committed: run `node tools/nx/fixed-waits.mjs --write` after replacing a settle with a wait on state. `--report`
  prints the counts by helper and the 20 files with most.
- A service's version follows what it provides: `node tools/nx/service-versions.mjs` (the `workspace:service-versions` gate command, a dependency of `lint`)
  compares each service's provided imports (name and signature, from `sdk/decl`) and record kinds (name, kind, length, from its `module.toml`) with the committed
  baseline `services/<service>/dks/surface.toml`. It fails when the baseline is missing, when the version is below the baseline's, when an import or record was removed
  or changed without a MINOR bump (MAJOR from 1.0), when an addition has no PATCH bump, and when a provided import's `since` is above the service version. The message names
  the command, `pnpm nx:pilot release version <minor|patch> --projects=core/services/<service>`, which bumps the version and refreshes `surface.toml` in one diff. With the bump
  made but the baseline not refreshed it says "baseline stale": run `node tools/nx/service-versions.mjs --write`. The plan is
  [SDK versioning by service](plans/sdk-versioning-by-service.md).
- The controller's contract is pinned by `node tools/nx/contract-pins.mjs` (the `workspace:contract-pins` gate command, a dependency of `lint`; `--write` re-pins).
  `packages/emulator/control/contract-pins.json` holds three hashes, each with the version constant it belongs to (the third: the types of
  the stored object and its `.prov.json` and `.names.json` sidecars, `packages/dksharc/src/dko.rs` and `dko_names.rs`, pinned to `GENERATION`). A pin follows behaviour, not code locations: functions
  are found by name in their crate and comments, doc comments and whitespace never move a hash, so moving code or reformatting it passes. The RPC surface (the sorted
  method names `Controller::rpc` matches on, and the types of `proto.rs`: names, fields, field types, variants) is pinned to `SCHEMA_VERSION`: a change fails with "RPC
  surface changed: bump SCHEMA_VERSION when a call changes meaning (a new call needs no bump), or update the pin". A new call needs no bump, only `--write`. The snapshot
  bytes are pinned to `SNAPSHOT_FORMAT` (`snapshot_store.rs`) by one `snapshot-golden.txt` in the root of each of the `machine` and `elektron-native-boot` crates (so an edit invalidates that crate's cached `rust-tests`; each holds the `format` it was written at, which must equal
  `SNAPSHOT_FORMAT` and is checked by the pin, and the SHA-256 of the bytes that `Board::snap_save` writes for a fixed board, covering BORD, DMA/DSPI/SSI, ESDH, timers, gate and PEE3, and that
  `PanelLeds::snap_save` writes for LED2; unit tests in `machine` and `elektron-native-boot` check them and a load-then-save round trip) and by the body of `Emulator::save_state`
  and `load_state`, which write CPU_, BUS_, EMU_, FRMS and PCMC inline and need firmware to run, so they are pinned structurally. A change fails with "snapshot bytes changed: if a
  stored snapshot no longer restores the same state, bump SNAPSHOT_FORMAT and update the golden". Update the golden with `DIGI_UPDATE_SNAPSHOT_GOLDEN=1 cargo test -p machine
  -p elektron-native-boot snapshot_bytes_are_pinned`, then set the `format` line if `SNAPSHOT_FORMAT` was bumped (the update keeps it) and `--write`. (Later: once the engine split has extracted serialisers, a full byte golden replaces the structural pin.) What
  the peripherals write into a snapshot is guest code and moves the guest's device keys, not this pin. The device proof of both is the controller contract suite
  (`packages/emulator/tests/daemon`, project `emulator-daemon-tests`, level `e2e`: it boots firmware): boot and restore (a restore is the cold boot: state digest, frame and LEDs
  at ready and a second later), checkpoint resume (with the PCM of the continuation), input injection at instruction counts, the pushed events and the boot log, and the card
  mirror with `card.sync`. A change to the control, coupled, boot, live or dynlib crates selects it by ownership; DT2 device runs run in the full tier.
- The controller's contract is pinned by `node tools/nx/contract-pins.mjs` (the `workspace:contract-pins` gate command, a dependency of `lint`; `--write` re-pins).
  `packages/emulator/control/contract-pins.json` holds three hashes, each with the version constant it belongs to (the third: the types of
  the stored object and its `.prov.json` and `.names.json` sidecars, `packages/dksharc/src/dko.rs` and `dko_names.rs`, pinned to `GENERATION`). A pin follows behaviour, not code locations: functions
  are found by name in their crate and comments, doc comments and whitespace never move a hash, so moving code or reformatting it passes. The RPC surface (the sorted
  method names `Controller::rpc` matches on, and the types of `proto.rs`: names, fields, field types, variants) is pinned to `SCHEMA_VERSION`: a change fails with "RPC
  surface changed: bump SCHEMA_VERSION when a call changes meaning (a new call needs no bump), or update the pin". A new call needs no bump, only `--write`. The snapshot
  bytes are pinned to `SNAPSHOT_FORMAT` (`snapshot_store.rs`) by one `snapshot-golden.txt` in the root of each of the `machine` and `elektron-native-boot` crates (so an edit invalidates that crate's cached `rust-tests`; each holds the `format` it was written at, which must equal
  `SNAPSHOT_FORMAT` and is checked by the pin, and the SHA-256 of the bytes that `Board::snap_save` writes for a fixed board, covering BORD, DMA/DSPI/SSI, ESDH, timers, gate and PEE3, and that
  `PanelLeds::snap_save` writes for LED2; unit tests in `machine` and `elektron-native-boot` check them and a load-then-save round trip) and by the body of `Emulator::save_state`
  and `load_state`, which write CPU_, BUS_, EMU_, FRMS and PCMC inline and need firmware to run, so they are pinned structurally. A change fails with "snapshot bytes changed: if a
  stored snapshot no longer restores the same state, bump SNAPSHOT_FORMAT and update the golden". Update the golden with `DIGI_UPDATE_SNAPSHOT_GOLDEN=1 cargo test -p machine
  -p elektron-native-boot snapshot_bytes_are_pinned`, then set the `format` line if `SNAPSHOT_FORMAT` was bumped (the update keeps it) and `--write`. (Later: once the engine split has extracted serialisers, a full byte golden replaces the structural pin.) What
  the peripherals write into a snapshot is guest code and moves the guest's device keys, not this pin. The device proof of both is the controller contract suite
  (`packages/emulator/tests/daemon`, project `emulator-daemon-tests`, level `e2e`: it boots firmware): boot and restore (a restore is the cold boot: state digest, frame and LEDs
  at ready and a second later), checkpoint resume (`packages/emulator/tests/checkpoint-resume`, project `emulator-checkpoint-tests`, with the PCM of the continuation), input injection at instruction counts, the pushed events and the boot log, and the card
  mirror with `card.sync`. A change to the control, coupled, boot, live or dynlib crates selects both projects by ownership; DT2 device runs run in the full tier.
- Feature-gated Rust tests are checked by `node tools/nx/feature-gated-tests.mjs` (the `workspace:feature-gated-tests` gate command, a dependency of `lint`). Test code
  behind a cargo feature (`#[cfg(all(test, feature = "x"))]`, a `tests/*.rs` or `tests.rs` file with a feature cfg, `#[cfg(feature = "x")]` on `mod tests` or a `#[test]` fn,
  `required-features` of a `[[test]]`) is never compiled unless a test target passes the feature. The check fails for a crate and feature that no generated
  `rust-tests` target builds, with the fix: add the feature to `targets.rust-tests.metadata.features` in the crate's `project.json`. The feature then joins that crate's `rust-tests`
  (cached unless the crate says `cache: false`, so the feature must need no artifact; otherwise the uncached `integration` target). `sharc` and `play` of `digi-coupled` and
  `digi-control` are built there: a Linux runner without a sound library cannot build `play`, which is one reason those crates stay at the `integration` level.
- Tests have no wall-time limit of their own for runtime start, baseline reload, boot, restart and safe-mode waits. The
  watchdog catches a stopped emulator; a wait on firmware state uses emulated time (`pollUntil`, `pollEmulated` (thin callers of `poll` in
  `packages/dk-session/src/waits.ts`; clock and probe in `emu-clock.ts`; the harness constructor `emulatedOptions`/`emulatorDk` in
  `packages/test-support/src/rig/waits.ts`), `rt.ui` waits, `events.until(kind, match, { withinMs })` of `rt.listen()`). A stock MidiRpc request (`DkSession.rpc`, so `RpcFiles`) of a harness session waits `timeoutMs` of emulated time: the harness gives `DkSession` an `emulatedClock` and an `emulatedProbe` (`emulatedOptions`); `dk.waitForBoot()` and `dk.waitForRestart()` run on that clock and every LOG and INFO request of the wait is one 2 s emulated probe, and wall time only guards a dead link. `expectPollEmulated(session, read, assertion, { emulatedMs })` replaces `expect.poll(read, { timeout })` in device tests: a wall `timeout` there is cut by a loaded host. Wall limits that remain are readiness deadlines (`expectRemoteEnabled`, the runtime-menu rows) and polls of host processes. Vitest's `testTimeout` (30 min) and
  `hookTimeout` (about 32 min, above a cold boot at host load 30, which took 629 s) of every device project (`runtime`, `proofs`, `conformance`, `stock`, `fx-*`) are outer safety nets, not hang detectors: the setup hooks of the rigs are bounded by the no-progress watchdog (a stalled step fails after `DIGI_NO_PROGRESS_POLLS` stalled polls, naming the step: `inStep` in `emulator/watchdog.ts`), and hangs are caught by the progress guard and the emulated-time waits above. `runtimeTests` takes no `timeout` option, so a test cannot set a shorter wall budget that host load then cuts. The emulator-slot wait happens in `emu-slot.mjs` before Vitest starts and never counts against them.
  Hang guards that never fail a healthy slow run count answered readings, never seconds, with the one rule the session watchdog uses (`StallCounter`, `packages/dk-session/src/stall-counter.ts`): a clock that shows no movement for `DEFAULT_STALLED_POLLS` readings in a row (600, about a minute of 100 ms waits) fails a wait (a clock guard per wait, `stuckGuard`; `poll`, `waitClock`, `waitForBoot`, `waitForRestart` take `stalledPolls`), and a `step` or `run_until` whose status reading (every 2 s, `guardProgress`) is unchanged for 24 readings fails. A slow host or a slow reply adds no reading. The workbench and the audition fixtures use dk-session without a session watchdog (the desktop daemon sits behind Tauri), so these counts are their liveness; a daemon that stops answering is counted too: `emulatedProbe` ends a probe after `unansweredLimit` (M, 1.5 times the stalled count) readings in a row that got no answer or were rejected, and at once when the connection is closed (`closedReason`, as `guardProgress`). dk-session keeps no wall-clock limit of a wait (`DIGI_CLOCK_STUCK_MS` and `DIGI_PROGRESS_HANG_S` are gone).
  A paused daemon or a halted DSP is the counts' case; in the phase before the daemon has a socket nothing can be asked: the supervisor's socket wait (its `ready` backstop) is its only judge,
  and the watchdog covers the load behind the socket; `waitReset` stops after 200 steps
  of 400k instructions. Host processes (builders, tools) keep their own `timeout`: the emulator watchdog cannot see them.
- `pnpm nx:pilot run digi-control:daemons` builds the daemons and writes `dist/daemons.json`; helpers
  read it when `DIGI_EMUD_*` is unset. The builds use the daemon store (`<git common dir>/emud-cache`,
  `tools/devtools/verify_build.py`).

Test builds of `digi-emud` and `coupled-run` use the current PGO profile (`wb pgo resolve --gen`, tools/devtools/pgo/profile-resolver.mjs); a stale profile (its key drifted: a crate of the binary graph, the core, rustc) is used anyway and prints one warning naming what changed and the retrain command, and a device with PGO and no profile at all is an error (`DIGI_EMU_PGO=0` is the one opt-out). The key covers the local crates and the locked dependencies of the binary the profile is trained on (tools/devtools/pgo/crate-graph.mjs: the desktop app for DN2, `coupled-run` for DT2 and `both`), so an edit elsewhere does not move it. A host without PGO (anything but macOS arm64, CI included) and a target without a profile (Syntakt) build plain without a message. `mise run test:all` and `test:plan` print the DN2 and DT2 profile state before the first task and at the end. `DIGI_EMU_PGO=0` turns PGO off; a training clears old PGO experiment output and evicts old profiles ([packages/emulator/README.md](../packages/emulator/README.md#profile-guided-libraries)).



## Per-test timings

A gate run (`mise run test:all`, `test:integration`, `test:e2e`) keeps the per-test timings of the tasks it actually ran in its trace dir, `out/runs/gate/<stamp>/junit/` (the dir named by the `gate: trace dir` line of the gate's details file), next to `nx-profile.json`:

- `<crate>.xml`, `<crate>-lib.xml`: nextest JUnit of a `rust-tests` task, copied after the task by `tools/nx/junit-archive.mjs` (hermetic crates; `tools/nx/rust-env.mjs` does it for the others). nextest overwrites `target/nextest/default/junit.xml` on every run, so this copy is the only record of a crate's tests. Hermetic crates share one target dir and so one report store: when two finish together a file can hold the other's suites, which the `testsuite` names (`crate::binary`) tell apart.
- `vitest-host-<pid>.xml` and `vitest-regression-<pid>.xml`: the Vitest JUnit reports of the host projects and of a device test run.

A cached task replays and writes no report. Sort the `time` attributes of the `<testcase>` elements to find the slow tests. Outside a gate run (no `DIGI_TRACE_DIR`) nothing is written.

## Nx cache

The gate's device calls keep their task dependencies in their graph (no `--excludeTaskDependencies`), so `dependentTasksOutputFiles` in the per-file device keys (`tools/nx/device-test-keys.mjs`) sees the built daemons, packs and image hashes, and a gate key equals a plain `nx:pilot run` key. The host part and the device part run at the same time, so the gate first builds the dependencies of the picked tasks; the device calls restore the cacheable ones from cache, and `daemons` (`cache: false`) runs only in the device part, where cargo's build-dir lock serializes it against the host part's cargo tasks. A flag that skips task dependencies makes those inputs resolve to nothing: use it only to list a task graph (`--graph`). `node tools/nx/task-hash.mjs PROJECT:TARGET [--targets T1,T2 --projects P1,P2] [--exclude-deps]` prints the key Nx computes for a task in the graph of such a call, without running anything (dependency outputs are read as they sit in `dist/`): `core/runtime-diag-tests:test-device--fault-trace--dn2` gives the same key alone and inside a `run-many` over several device runs, a different one with `--exclude-deps`, and one that changes when `dist/bytes/daemon-test-dn2.key` changes. `--details` prints the breakdown as JSON (the hash of each input node, such as a `dependentTasksOutputFiles` pattern paired with the outputs of one dependency task, and of each `{workspaceRoot}` file set); `node tools/nx/task-hash.mjs --diff A.json B.json` lists the nodes that differ between two such files (`~` changed, `+` only in B, `-` only in A). To see why one commit hashes differently in two lanes, save `--details` in each after running the task's dependencies (`run-many` over them restores the same bytes from the cache) and diff the files: a node that differs is a built file that was not restored from the same cache entry, or a source that differs. A narrow key follows `patchkit.wasm` only when its closure reaches `wb transfer` or the module installer, or when its record declares a pack (`moduleStorePathOf` decodes the pack header); a device run with no declared pack keeps the wasm out of its key and of its dependencies.

Remaining gap (open): the host-chain targets that use `dependentTasksOutputFiles` (the gate targets `card`, `smoke`, `pins`, `dt2-tone`, `stock` inputs and others) are not proven to match plain-run keys. `gate.mjs` passes no `--excludeTaskDependencies` to the host commands (`affected`, `run-many`), so they should resolve dependency outputs, but no `task-hash.mjs` comparison covers them yet; check one before relying on it.

Core objects before packs: a core module's `build-objects` is cached (inputs: the sources of its manifest closure, `Cargo.toml`, `module.toml`, the patchkit sources and binary, the toolchain pins; outputs: its `build/*.dko.json` and sidecars, ignored files the objects store supplies), and its `pack` depends on it. `patchkit pack` reads core objects as files (only content modules are rebuilt when stale in `load_object`), so before this a pack and `core/runtime:test-assembly` could pass on a stale committed object while the service source was edited. A hit restores the objects a build of the same inputs wrote (byte-identical to the store's); a miss rebuilds a stale object in the tree (ignored, nothing to commit). `patchkit:objects-check` fails on a stale object (rebuild it) and the gate's `objectsMoved` (`tools/nx/object-state.mjs`) fails on one that moved during the run.

Patched-image device and conformance targets first run `build-objects` for the core modules in the
supported profiles' image closure. The plugin derives the `acceptance-image` tag from those profiles;
it is not a manually maintained module list. Stock-only targets and runtime host units have no such prerequisite.
The existing regression device target mixes stock and patched-runtime cases, so its prerequisites prepare the image too.

Each producer checks generated inputs with `patchkit gen --modules ID --check`, then runs the existing
incremental `patchkit build MODULE_ROOT` under shared benchlock. If generation is stale, run
`mise run gen:modules -- --modules ID`, inspect the generated diff, and retry. The module filter scopes
owner-generated files; SDK and firmware-interface generation is shared and is also checked or written.
Core objects are tracked `build/*.dko.json` outputs: a stale build may update them, and their diff needs review.
Conservative default inputs
remain in place, so existing graph edges can overselect preparation; narrowing awaits clearer test ownership.
Repeated per-owner generation checks currently repeat shared SDK/interface checks. This is a future optimization.

The byte producers are cached on their inputs, so a run with unchanged inputs replays and a consumer sees changed bytes only when the outputs change:
- `patchkit:cli` hashes the crate and its build and path dependencies, `COMPILE_SOURCE.patchkit` (the files outside the crates that the build embeds), the slice of `Cargo.lock` and the root `Cargo.toml` that patchkit sees ("Lockfiles" below), `.cargo/`, the compiler version, the release profile and the flag variables, and the `CF_NATIVE_DIR` variable with the bytes of the `kernels.rs` it names (`firmware-hash.mjs --cf-native`). Outputs: `dist/patchkit/patchkit` and `dist/bytes/patchkit-test-*.key`.
- Every module `pack` and `pack-aliases` (inputs: the manifest closure's sources, the SDK, the device files, the toolchain pins, `ports/<device>-<version>/**`, `ports/fw` and the patchkit binary by content, and the environment overrides through `firmware-hash.mjs --overrides`, where `PATCHKIT_MODULES` refuses reuse; outputs: the `.dkm`, address map and services files).
- `patchkit:device-images--<device>`. The latter reads the untracked stock images through the runtime input `node tools/nx/firmware-hash.mjs --syx --device <device> --overrides --module-files` (the image bytes of the acceptance cell of the device and the environment overrides; a module root override refuses reuse), besides the device files, `ports/*.toml`, `ports/fw` and the manifests that `patchkit apply` reads at run time. `--module-files` adds the payload bodies, registry `index_table` files and the system package object that the manifests name (`loaderFiles` in `tools/nx/module-manifests.mjs`). Outputs: `images-<device>.sha256`, `images-<device>-set-*.sha256`, `images-<device>-roots.sha256` and `dist/bytes/images/<device>/`.
A task that runs the patchkit binary (a pack, an object build, `pack-verdicts`, `device-images`, `ports`, `ports-test`, the catalog, objects, repo and workbench checks, `sdk:check-generated`) takes it through `dependentTasksOutputFiles` of its dependencies with every output but `dist/bytes/patchkit-test-*.key` (`BUILD_DEP_OUTPUTS` in `tools/nx/not-build-inputs.mjs`; in a `project.json` the same pattern, `!dist/bytes/patchkit-test-*.key`), not the patchkit sources. The key files list the sources of the patchkit build and only device tests read them, so a comment in a patchkit file rebuilds the binary and reruns no pack, and a comment in a `patchkit-tools` file moves neither the binary of `patchkit` nor any device key. The pattern is "everything but the key files", so an output a build reads cannot be left out. A negated pattern is the only form Nx accepts for this (an extglob is a parse error). An edit that makes cargo rebuild a byte-different binary re-keys every pack; a byte-identical output replays every consumer.
A Rust object and the pack made from it are byte-identical after a move or a rename of code (the canonical form, [patching](PATCHING.md#the-canonical-form-of-a-rust-object)), so a move that the compiler turns into the same code replays the device tests that load it. The address map of a pack (`<leaf>.addrmap.json`) is part of a key: it holds kept names (exports, `no_mangle`, C and assembly) with address and size, and canonical names for what the compiler named, so a move leaves it as it was and a rename of a name a test looks up (`serviceSymbol`) changes it. The compiler's readable names are in `<leaf>.addrmap.names.json`, which no key holds.

The packed `.dks` and `.dkm` files, the port files in `dist/ports/` and `dist/ports-test/` and the image info tables are gitignored `dist/`
outputs, and Nx hashes a file input only when git tracks it. So the device tests and `core/runtime:test-assembly` name them as
`dependentTasksOutputFiles` of their `pack`, `ports`, `ports-test` and `device-images` dependencies: a changed ABI word changes the packed
bytes, and the key changes with it. The stock firmware files stay plain file inputs.

**Lockfiles.** No target names `Cargo.lock` or the root `Cargo.toml` as a file: each Rust target, the daemon and patchkit keys and the gate projects that build crates hold one runtime input, `node tools/nx/cargo-lock-slice.mjs` (`lockSlice` in `tools/nx/cargo.mjs`). It prints a hash of the lock entries of the dependency closure of a set of root crates (normal, build and dev dependencies, read from `Cargo.lock` itself, so it can only be wider than one build's closure), of the root `[profile]`, `[patch]`, `[replace]` and `[workspace]` keys (not the member list), and of the `[workspace.dependencies]`, `[workspace.package]` and `[workspace.lints]` entries that a crate of the closure inherits. No list of crates is kept by hand: the roots are the crate of the target (`--dir`), the crates a project reads (`--project DIR`: the crates in its folder and those its input globs reach, from its `project.json`), or the crates that own the files a build read (the patchkit key). When the roots or the slice cannot be decided (a folder without a crate, an unreadable manifest or lock entry) the hash is of the whole of both files: wider, never narrower. `--whole` says so on purpose (the browser wasm build, which names its crates in code). A bump of a crate that only the desktop app uses selects the desktop app and the targets that build it; a bump of a crate the daemon links selects the daemon builds and their device runs; a `[profile]` edit or a bump of a crate that everything links stays wide. The daemon build key holds the slice of the daemon's package (a guest key that of `digi-engine`, `tools/nx/emud-key.mjs`), the patchkit test key that of the crates its build read (`tools/nx/patchkit-key.mjs`), and the key of the stored SHARC core library that of `sharc-core-lib` (`tools/nx/core-key.mjs`: a new workspace member leaves it alone, a `[profile]` edit changes it). A standalone crate (its own `[workspace]` and `Cargo.lock` inside a module) hashes its own lock as a project file. The PGO profile resolver (`tools/devtools/pgo`) still reads the whole lock to decide that a profile is stale: a warning, not a selection.

`nx affected` maps changed files to projects by the file inputs of their targets, and a runtime input is invisible to it, so a diff that holds `Cargo.lock` or the root `Cargo.toml` would select nothing. The gate, `changed-tests.mjs` and the CI job `integration` ask `diffArgs` (`tools/nx/lock-touched.mjs`) for the diff arguments: for such a diff `--files` with the changed files and every tracked file of the crates whose slice differs between base and head. Every crate is taken when the root `Cargo.toml` changed outside the slices (the member lists, a table no slice holds); a crate whose slice cannot be decided is taken too. A change of the root `package.json` whose slice moved adds `.oxlintrc.json` (an input of the lint and format targets). npm packages follow Nx: a task names the packages it runs as `externalDependencies`, `pnpm-lock.yaml` is no file input (a bump selects the projects that depend on the package), and the root `package.json` enters as `node tools/nx/package-slice.mjs` (everything but the dependency tables and the version).

`pnpm nx:pilot` keeps the task cache and the workspace data in `.nx/` of each worktree. The local cache is
per worktree; the "Remote cache" section covers sharing across worktrees. A hit
replays the stored output of a target with `cache: true`; the hash covers only the declared `inputs`.
Digest tools are inputs through their result, not their source text: `tools/nx/device-inputs.mjs` and `tools/nx/coupled-inputs.mjs` run as `runtime` inputs, so a format-only edit selects no device or FX task. Plugin sources (`tools/nx/*.mjs`) are not inputs: Nx hashes each project's resolved configuration, so a plugin
edit invalidates only the targets whose definition changes. `UPDATE_GOLDENS` is a cache input of module device
targets and `gate-stock:stock`.

The system package: `core/runtime:package` reads `build/package.dko.json` and the menu's `[package_part]` object `runtime/apps/digikit-menu/build/digikit-menu.dko.json` as `dependentTasksOutputFiles` of `core/runtime:build-objects` and `core/digikit-menu:build-objects` (a core module whose only object is a `[package_part]` has a `build-objects` target too, and that target declares the part as an output). Before, the menu object was a tracked input that nothing rebuilt: an edit of `menu.c` left the package and every device key unchanged until someone ran `patchkit build`. Proof: an edit of `menu.c` changes `system.dksp` on the first `core/runtime:package` run. Both objects are read through the producing target (which declares the object as an output and runs first), never as a tracked file: Nx hashes a tracked file before `build-objects` rewrites it, so a source edit would reach the package one run late. The hand-written input lists of `core/runtime` (`rust-tests`, `test-assembly`) name every crate of the `dkrt` closure (`Cargo.toml` of `runtime/core/src/rs`) as a `production` project, `dkrt-lifecycle` and `dkrt-svc-rt` included, plus the dev-only `services/*/dks` and `local-*` fixture crates as file globs; a new path dependency is added there. `patchkit` leaves dev-dependencies out of an object's source hash, so an edit of a dev-only crate (`dkrt-svc-rt`) reruns the tests and leaves the package cached. The compiler helpers (`__muldi3`, ...) that the parts use are defined once, in the object of `core/package-shared` (`[package_shared]`, `packages/patchkit-build/src/build/shared.rs`): a part (`Role::PackagePart`) leaves them undefined and names its sections and local symbols after itself, the shared object is the union of what the parts leave undefined, and `patchkit syspkg build` links it as one more `--part` with no toolchain (`with_part` refuses a repeated section or symbol). A crate project named in the `implicitDependencies` of a device test (`dkrt-svc-lfo`) is an Nx edge for `affected` only: its raw files are no input of the test's key, the pack, the object and the address map of the service are, so a move of code inside the crate leaves the key alone.

A package or a harness file that no test imports is not an input: an edit to `packages/dk-session/src/samples.ts`
leaves a target that does not import it cached. The narrow key holds the files of the driver packages (`DRIVER_ROOTS`) that the test imports, file by file, like any other import; a foundation is the exception ('Foundations'). `DRIVER_SUBJECT_FILES` stay in every key. Files read by path are described in "What a device test's cache key contains". `digi-control:daemons` declares the daemon
sources (`SOURCE_GLOBS` of `tools/nx/emud-key.mjs`) as inputs. The binary is keyed by content, and these
inputs make a source edit select every task that consumes `dist/daemons.json`.

The two costly integration targets are keyed on what they read (the read audit, "Read audit"), not on whole trees, and are cached. `@digi/web:test-wasm` lists the TypeScript files of the import closure of `apps/web/tests/*.wasm.test.ts` and `*.stock.test.ts` (one closure, also an input of `test-host-integration`) and the `package.json` of each package in it (the named input `webWasmImports`, derived by `tools/nx/web-wasm-inputs.mjs` with the walker of the device-test keys, so a new import is an input), the sources of the core objects that patchkit's `load_object` rebuilds when stale (`coreObjectSources`: what the `build-objects` targets read), the `module.toml` files and committed `build/*.json` objects of the module trees, the fixtures, `sdk`, `devices`, `ports`, and as dependency outputs the wasm, the patchkit binaries and the modules bundle; there is no `^production` and no `{modules,runtime,services}/**/*`. The stock images are untracked, so `tools/nx/firmware-hash.mjs` hashes the three it opens as one `runtime` input (a name is an image under `DIGI_FIRMWARE_DIR`, an argument with a `/` is a file from the repository root). Two tests read machine-local state and were changed to read declared data: `imported-page` (now in `test-host-integration`) reads `dist/dkmod/` (the `dkmod-export` output) instead of `out/patch/`, and the "wasm refuses what the CLI refuses" test generates its oracle module into its own folder (`pk_oracle_dn2_half.py MODULES_DIR`) and appends it to the declared `modules-bundle` output (`writeBundle`), instead of building every content module in the test. Both cached targets also hash the environment overrides (`firmware-hash.mjs --overrides`: `DIGI_PATCHKIT`, `PATCHKIT_BIN` by bytes; `PATCHKIT_MODULES`, `DIGI_PK_ROOT` refuse reuse, as `device-inputs.mjs` does). `tools:python-tests-integration` is only the gate file of `py_select` (`--gate only`: `test_pk_current.py`); its key holds the Python sources it imports, `devices`, `ports`, the patchkit binary, and one hash (`firmware-hash.mjs`) of the two stock images and of the analysis files `port_resolve` opens from `out/` (the cfdb and firmware sqlite databases, the Ghidra manifests, the extracted sections: untracked, named by their bytes). The tests that `py_select` selects from the git diff are the uncached target `python-tests-integration-selected` (`--gate skip`): the selection is a function of the diff, which no input names, and those tests read `out/` data and daemons. A new read of a cached target is found by running it under `DIGI_READ_AUDIT=<dir>` (add `PYTHONPATH=tools/devtools/py_read_audit` for Python: `sitecustomize.py` there records the files a Python process opens, its sqlite databases and the imported modules, in the record format of `tools/nx/read-audit.mjs`) and `node tools/nx/read-audit.mjs <dir>`. Not recorded: the reads of child programs that are not Python or Vitest (the patchkit binary, cargo, the daemons); the keys cover them through the binary's hash and the manifests, objects and sources above. The `test-wasm` files run side by side (`--maxWorkers=${DIGI_JOBS:-4}`, the launcher's job count): every test works in its own temporary folder.

#### Cached integration targets

`patchkit:rust-tests-integration` (`tools/nx/cached-integration.mjs`, which the crate plugin reads) and `module-generator:test-host-integration` are cached on what they read. Both share two named inputs of `nx.json`: `moduleBuildSources` (the module trees by source kind, the SDK, port bindings and ports, devices, toolchain pins, fixtures) and `coldfireToolchain` (the bytes of the installed compilers in `out/tools`: m68k-elf and the codegen-gcc back end with libgccjit). patchkit's tests also hold the stock images, the environment overrides, the host `cc`, and as dependency outputs the core objects (`build-objects`, which the target now runs first: a fresh worktree failed 125 tests without them) and `patchkit.wasm`. The generator also holds every crate's sources, the Python tools `patchkit gen` runs through, `uv.lock` and the two patchkit binaries. A module's TypeScript tests, documents, the apps and the device tests are no inputs.

**No skipped run is stored.** Both targets set `DIGI_REQUIRE_INPUTS=1`: a test that lacks a stock image, a tool or the wasm then fails. A patchkit test says so through `patchkit::test_input` (`skip`, `stock_image`, `acceptance_image`; one folder rule, `DIGI_FIRMWARE_DIR` else `firmware/`, which the key follows too). Never `return` from a test without it, and read a stock image only through it. The ISR replay proofs run on the stock image by its hash; `DIGI_STORAGE_FAULT_ISR_SYX` and `..._DN2_SYX` name another file.

**Environment.** `node tools/nx/env-reads.mjs [--crate NAME] [DIR]` is the runtime input for variables: it scans the sources for the variables they read and prints the set ones with their values (and the hash of a value that names a file). No list is kept.

The Vitest read audit does not see cargo test processes or their children. `tools/nx/read-log.c` records them (macOS; system binaries under SIP drop the variable):

```sh
clang -dynamiclib -O2 -o /tmp/read-log.dylib tools/nx/read-log.c
CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER="env DIGI_OPEN_LOG=/tmp/reads.txt DIGI_OPEN_ROOT=$PWD DYLD_INSERT_LIBRARIES=/tmp/read-log.dylib" \
  node tools/nx/rust-env.mjs -- cargo nextest run -p patchkit --bins --test '*' --release --locked --offline
node tools/nx/nx.mjs show target inputs patchkit:rust-tests-integration --json
```

A line is `KIND PROGRAM PATH` (`R` opened, `D` listed, `S` found by stat, `X` spawned). Every `R` under the repository is an input, or is one of: `firmware/*.syx` (the `firmware-hash.mjs` runtime input), a `build/*.{origin,prov,names}.json` sidecar (derived by the same build as the object), `out/cache` (content addressed), `package.json` (`package-slice.mjs`). For the generator, run `node node_modules/vitest/vitest.mjs run ...` with the variables set and `TMPDIR` as the logged root. A new runtime read outside the key is not detected by the target itself (cargo's dep files cover compile-time reads only): run this after adding a test that reads a new place.

Documentation does not select tests. The named input `source` (`nx.json`: `default` without `{projectRoot}/**/*.md`) replaces `default` in the Rust, desktop and typecheck targets, `hostTests` leaves out Markdown, and the gate inputs that list a package or tool directory (`pythonGate`, `fxDn2`, `fxDt2`, `pins`, `dt2-tone`, `fast-roots`, `tools:test-host`) exclude `packages/**/*.md`, `tools/**/*.md` or `tools/nx/tests/*.md`. Markdown that a task reads stays an input: module and service READMEs (the gallery bundle, `dkmod-export`, the `gen --check` of repo-check and `sdk/**`'s `REGISTERS.md`), fixture module READMEs, and the format and lint tasks. A new task that reads a README names it in its inputs.

### JS tool inputs and the Vitest project list

The named input `jsToolchain` (`nx.json`) holds the Node and pnpm versions, the environment switches, a slice of
`pnpm-workspace.yaml` and `externalDependencies` for the packages that targets execute: vitest, typescript, `@types/node`,
smol-toml, `@napi-rs/canvas` and solid-js. It holds no lockfile and no root `package.json`. Nx hashes an external dependency from its
lockfile entry and those of its dependencies, so a version change of one of these packages re-keys every target that uses
the input, and a lockfile change that only adds or edits workspace importers (a new package, another project's dependency)
re-keys none. A listed name stands for every installed version of it: with two versions Nx (pnpm 9 and later lockfiles) has no
plain `npm:NAME` node and hashes both, one that only an app uses included. So list a package only when no listed one already depends
on it: vite comes through vitest, which names the version that the runner resolves. The slice (`node tools/nx/package-slice.mjs pnpm-workspace.yaml`) leaves out the settings whose whole effect is in
the lockfile (`overrides`, `packages`, `catalog`, `catalogs`, `packageExtensions`, `patchedDependencies`, `minimumReleaseAge*`) and
comments; a setting that it does not know, `allowBuilds` among them, is hashed. So an override of a website package moves no device
key, and an override that changes a dependency of vitest or vite moves them all through that package.

Nx hashes `nx.json`, `.gitignore`, `.nxignore` and the root `tsconfig.base.json` into every task, whatever its inputs name, so any
edit of `nx.json` re-keys everything. Do not list it as an input to get that; no input can take it out.

A device-level target (level `e2e` of its name, `tools/nx/test-levels.mjs`) or a `test-dsp*` target holds no file under `apps/` and
no root `package.json`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `nx.json` or `tsconfig*.json`: `pnpm lint` (target
`workspace:device-settings`, run as `pnpm nx:pilot run workspace:device-settings`, since it reads the graph that the Nx run cached) reads the inputs that Nx plans and fails on one.
Its `EXCEPTIONS` table, with a reason for each, is the only place for an exception. Targets with `^production` also hash the npm packages of their project and its dependencies through the project
graph (checked with `show target inputs @digi/web:test-wasm --json` and `@digi/web:check`: `@astrojs/check`, `astro`,
`@astrojs/solid-js`, `solid-js` are in the `external` list); an app target without `^` lists the app's own packages itself (web
`test-host` names `astro` and `@astrojs/solid-js`; desktop names them once as the project's named input `desktopPackages`).
A cached target that runs no npm package (Cargo, patchkit, gate scripts) sets `{ "externalDependencies": [] }`: without any
`externalDependencies` entry Nx hashes every external dependency, and any npm bump re-keys it. A wrapper script counts: a target that runs `tools/nx/rust-env.mjs` lists `smol-toml`, which that script imports. `jsLintTooling` (`package.json` for the
`lint` and `fmt:check` scripts, oxlint, prettier and their plugins) is an input of the `lint` and `fmt-check` targets only. A
package that a target executes and that is in none of these lists must be added to the target's inputs as
`{ "externalDependencies": [...] }`; `pnpm nx:pilot show target inputs PROJECT:TARGET --json` lists the `external` packages that a target hashes.

A changed `pnpm-lock.yaml` still makes `affected` list every project with device tests, one that only an app's package changed
included. The keys decide: a task whose key did not move replays in a lane that has its result; a lane with an
empty cache runs it, unless the remote cache holds it.

Each Vitest project is one file, `vitest.host/NAME.json`, which `vitest.host.config.ts` reads. A project's Nx target lists its own
file as an input (`hostTests` does not hold them), so adding a project or editing an entry re-keys only that project's tests;
`vitest.host.config.ts` is an input of all host tests. To add a project, add its file and name it in the target's inputs: no shared file changes.
### What a DSP test's cache key contains

A cached SHARC rig target (`test-dsp`, `test-dsp-conformance`; `tools/nx/rig-tests.mjs`) keys on what decides the run's result, not on the trees that reach the DSP code:

- The linked DSP output of its module, `dist/dsp-fingerprint/<module>.json` and `_shared.json` (the budgets), in place of the patchkit binary, `sdk/include`, `sdk/decl`, `sdk/proto` and the device files. `@digi/sharc-rig-kit:dsp-fingerprint` keeps those as its inputs: it is what notices a change.
- The hash of the rig binary.
- Of a module with test files (`tests/dsp/*.dsp.ts`): `packages/dsp-test`, the hash of `dsp-motion` and `dist/dsp-motion/cores.json`.
- What the test process reads itself: the module's tests, manifest, gallery, DSP sources and includes, the adapters, `sdk/dsp`, `pins.toml`, the kit and its baselines, and the hash of the stock DSP section.
- The device facts, `dist/device-facts/rig.json` (`@digi/sharc-rig-kit:device-facts`): the fields of `devices/*.toml` that `packages/sharc-rig-kit/src/device-facts.ts` projects. The kit gets device data only from there (the target names the file in `DIGI_DEVICE_FACTS`), so a field that the kit starts to use is added to the projection, and a direct read of a device file is a read-audit gap.

The targets of `runtime/`, `services/`, `core/dsp-stereo-proof` and `sdk:test-dsp` link code that no fingerprint covers, so they keep the patchkit binary as an input and a patchkit change still reruns them.

Both rig projects of `vitest.host/` set `readAudit`: `DIGI_READ_AUDIT=<dir> pnpm nx:pilot run-many -t test-dsp,test-dsp-conformance --skip-nx-cache`, then `node tools/nx/read-audit.mjs <dir>`.

### What a device test's cache key contains

Where the targets come from:
- `tools/nx/modules.mjs` is the inference plugin that creates the build and pack targets; `tools/nx/plugins/device-targets.mjs` is the one that creates the device and conformance targets. `tools/nx/module-index.mjs` holds the sets both read.
- `tools/nx/module-build.mjs` defines the build and pack targets.
- `tools/nx/device-tests.mjs` defines the target shape: one target per test file, a device run for each device the file runs on, and a parent.
- `tools/nx/device-test-keys.mjs` is the key policy.
- `tools/nx/ts-imports.mjs` and `tools/nx/py-imports.mjs` compute import closures.

Three keys exist:
- Device tests: one key per test file, the narrow key; the full tier runs the same targets uncached with `DIGIKIT_TIER=full` (no all-modules variant, no `metadata.mergeTests`). Full key (all shared reads and all built outputs, including the patchkit binary): `test-conformance-all-modules` and `stock-all-modules` only; the merge targets `test-conformance` and `stock` hold the closure of what they import.
- Cell key (`test-conformance`, one cell per module): the bytes the cell loads (the module's `.dkm` pack, the debug pack and the packs of the shipped services, the system package `dist/syspkg/runtime/system.dksp` that every card carries, the digest line of the one patch set the cell boots (`[conformance] patch_set` of module.toml, default `emulator`; checked against the `[patch_sets]` of devices/*.toml, it stays a field because `requires` does not name what sets `device` apart from `emulator`), the daemon key of the device) and the reads its import closure needs. A device run of it leaves out the files of the other device. A port edit moves it only through the files the card cache hashes: `devices/*.toml` and the acceptance ports (`acceptancePortFiles` of `@digi/devices/ports`), never `ports/fw`.
- Narrow key of a device test and of `test-conformance`: one rule, one builder (`deviceInputs` in `tools/nx/device-test-keys.mjs`; `conformanceTarget` calls it). Builds key on sources, tests key on what they run. The key holds only the artifacts the test loads (the image hashes and the daemon test key of its device run, `MERGE_BYTES`, and its packs: the packs the test loads for a narrow key, the module's own for `test-conformance`, the patchkit key when the test runs patchkit live), its own test files and setup (the import closure of the test files and the Vitest setup, and for a test-only project that is a tests directory the files under it: `ownFiles`), the files its records list in `sources`, `DRIVER_SUBJECT_FILES` (global: protocol, log layout, emulator launch and key codes that every test sends or reads, so they stay a list) and the driver files its records declare in `driverSubjects` (the test exists to test them, e.g. the USB bulk client of `digikit/usb-fast`; `driverSubjectsOf` fails on a path outside `DRIVER_ROOTS` or a missing file); the driver files it imports are in the import closure. No other source file is an input: not `src`, `include`, `fit`, `sdk` or the other files of the module (its pack carries them), and not the runtime or an image module (the image hashes carry them; a runtime edit that leaves the image bytes alone, such as a comment or `runtime/core/src/rs/Cargo.lock`, selects no device test). A test that reads a source file at run time, as `reload.device.test.ts` does through `packModuleVariant` (the files of the `sine` fixture), lists it in its record's `sources` (globs are allowed); a Python tool goes there too. For a test-only project the module under test is a fileset, `<moduleUnderTest root>/**/*`, without `src`, `include`, `fit`, `sdk`, `build` and `tests` at its top level, without the directories of nested projects and crates (found when the graph is built), without `*.md`, `Cargo.toml` and `Cargo.lock`, without test sources (`moduleUnderTestFiles`), plus its pack output when it is packed (a service or content module); the device run of a device whose image holds the module under test follows the image hashes, and the other device runs follow the pack or, when the module under test has none, its `production` files. A fixture module that a record names in `patchModules` is built from source at run time and keeps its production files and the patchkit key. The full keys (`test-conformance-all-modules`) are unchanged: they hold `production` of the project and the built binaries. The gate's `--explain` plan and `nx show target inputs --check` show a key.

`affected` and `test:plan` stay source based and list the coarse set; the cache keys decide what runs.

`mise run test:all` selects device tests by ownership, and their narrow keys decide what replays. `mise run test:full` runs for real: the gate exports `DIGIKIT_TIER=full` and passes `--skip-nx-cache`, so nothing replays. The basic device check runs cached like every other selected task: the undeclared-artifact guard, the rig preflight, the read audit and the weekly full CI run catch key gaps, and an uncached basic device check run cost about an hour per gate.

Files of a device without an acceptance cell (no `[acceptance]` table; none today) are no input of a device test key, except of a test that loads the whole registry (its import closure holds `packages/devices/src/node.ts`); the daemon test key leaves them out too (`tools/nx/device-files.mjs`, `emud-key.mjs nonCellDevicePrefixes`). A live test follows `dist/bytes/patchkit-test-<device>.key`, which holds only the files of its own device; a merge device run leaves out the other device's files (`filesOf` in `tools/nx/device-files.mjs`, `forDevice` in `device-test-keys.mjs`), and takes `images-<device>.sha256` and `daemon-test-<device>.key` of its own device. Full keys keep them all.

Inputs computed from code:
- The TypeScript import closure of the test file. The cache keys follow every import, a barrel (a file of only `export ... from`, for example `packages/dk-session/src/index.ts`) included: Vitest loads every module a barrel re-exports whichever names the importer uses, so each is an input (`testImportInputs(root, { whole: true })`; the read audit showed the files that following per imported name dropped). The group importer check (`importersIndex`) still follows a barrel per imported name.
- Keys follow build output, not TypeScript source. A key holds the type-stripped build of the import closure (`tools/nx/device-js.mjs`, the cached `device-js` target of the project, `device-js--<file>` per test file; `workspace:conformance-js` for the cells), not the `.ts` sources: types, comments and formatting are gone and the compiler prints the rest, so an edit that leaves the JavaScript alone (an optional interface field, a comment, a reformat) gives the same bytes and the same key. The test files themselves, `sources`, the driver subject files and a test-only project's own files stay sources. The key names the one output file (`dependentTasksOutputFiles`); the guard `workspace:device-keys` (`tools/nx/check-keys.mjs`) checks that every closure file is in the command of the strip task the key follows. No selection rule looks at a diff: the cache status line of `--why` shows a task whose bytes did not change as a hit.
- The Python import closure of the `.py` tools that a record lists in `sources`. A test that runs a new Python tool must list it in the `sources` of its record. `tools.devtools.benchlock` is skipped (`NO_RESULT_MODULES` in `tools/nx/py-imports.mjs`): it only serialises runs and changes no result. The gate projects (`tools/gate/*`, `packages/emulator/tests/firmware/*`) list their Python by hand and leave it out too.

A test whose import closure holds `packages/test-support/src/card/card-cache.ts` also holds the files it hashes into every card key (`BUILDER_SOURCES`, read from that file by `cardBuilderSources`) and, in a narrow key, `dist/plusdrive/plusdrive` (the target then depends on `plusdrive-format:cli`). `DRIVER_SUBJECT_FILES` are in every merge and narrow key, reached by an import or not. A full key holds `dist/bytes/images.sha256` (all devices).

Inputs listed by hand are files that a test reads by path. No import walk sees them. They are in `READ_BY_TESTS` and `TEST_READS` in `tools/nx/device-test-keys.mjs`. Add an entry when a test reads a new file by path.

The firmware declarations (`ports/fw/**/*.toml`) are in a narrow key only for a test whose record lists Python tools in `sources` (`pk_services.py` runs `patchkit port build`, which reads them), and for the two test helpers that read one declaration file each (`boot-window.ts`: `menu.toml`; `choice-window.ts`: `window.toml`; a `readers` entry in `SHARED_READS` names the helper). The patchkit commands a test runs live (`pack`, `synth-dkm`, `apply`) read only `ports/*.toml`, the daemon never reads `ports/fw` (`tests/devtools/test_emud-key.mjs`) and the built bytes carry its effect, so a comment or `users` edit moves no other test's key.

To inspect a key, use `pnpm nx:pilot show target inputs PROJECT:TARGET --json`, or `--check PATH` for one file. Inspection executes no target. It shows the declared hash plan, not every file a subprocess reads.

Before enabling or changing a cache, review source/dependency reads, outputs, toolchain and
environment identities, including setup commands and runtime digests. Run scoped behavior checks
appropriate to the change: invalidation for relevant inputs and restoration of declared outputs.
Verify affected selection separately: a runtime hash does not select a task after an ignored input changes.

Cached targets: module `test-device` and `test-conformance`, `gate-stock:stock`, the gate emulator targets
(`gate-fx-dn2` `tier-quick` and `tier-sweep`, `gate-fx-dt2` `dt2-tier-quick` and `dt2-tier-sweep`, `gate-pins:pins`,
`gate-dt2-tone:dt2-tone`, `gate-card:card`, `gate-smoke:smoke`, `gate-fast-roots:fast-roots`; `gate-fast-roots:fixtures`
stays uncached, because it writes a content-keyed store outside Nx), `typecheck` (set in
`nx.json` `targetDefaults`; the `typecheck` of `regression` is not cached because its tsconfig reads every
module's device tests), `@digi/web:check`, `@digi/desktop:build:ui` and `typecheck`, `workspace:lint`, the
host tests, and the cached Rust crate targets ("Rust crates" below).

#### Rust crates

`tools/nx/cargo.mjs` makes every Cargo workspace member a project with `rust-clippy`, and `rust-tests` when it has
tests. A new crate needs no edit in `tools/nx`. What differs is said in the crate's own `project.json`:

| The crate | Says |
| --- | --- |
| reads files outside its folder | `namedInputs.reads` (dependents get them through `^reads`; `ccEnv` is what a `cc` build script watches) |
| tests read firmware, the generated core or `out/` | `"cache": false` on `rust-tests` and on `rust-clippy` (the crate then runs through `tools/nx/rust-env.mjs`, at level `integration`) |
| has a test that reads a built artifact or the stock firmware | the file name: `tests/artifact_*.rs` or `tests/stock_*.rs`. `rust-tests` leaves it out, `rust-tests-integration` runs only it |
| needs packs for those tests | `targets.rust-tests.metadata.packs` (`kind` of module, `also` extra projects) |
| builds tests with features, or links the generated core | `targets.rust-tests.metadata.features`, `.gen` |
| caches only its library tests | `targets.rust-tests.metadata.lib` (patchkit; `tests/*.rs` is then `rust-tests-integration`) |
| has tests that skip or cannot run on a CI runner, or macOS code | `"tags": ["test-local"]`, and why in `description` ([What test:all leaves to CI](#what-testall-leaves-to-ci)) |
| has integration tests that cannot run in CI | `"tags": ["integration-local"]`, and why in `description` ([Integration tests in CI](#integration-tests-in-ci)) |
| has any other target (`cli`, `check-wasm`, daemons) | the target itself |

Tests are cached by default, and `tools/nx/cargo-depfiles.mjs` proves only what the compiler reads. A test that reads firmware
or `out/` when it runs is named `stock_*` or `artifact_*`, or its crate says `"cache": false`.

Cached tests run
`rustup run <mise rust> cargo nextest run -p NAME --release --locked --offline --target-dir dist/cargo-tests`.
patchkit's library tests read the module library, ports, devices and toolchain pins at run time, so those files are inputs, and
they read no firmware or `out/` data. `patchkit:rust-tests-integration` (cached, `DIGI_REQUIRE_TOOLCHAINS=1`, "Cached integration
targets") is a merge-gate target and not part of `test`.
The runtime key of a cached crate includes the sorted present `CARGO_PROFILE_RELEASE_*` names and values, including
build-override options; changing these environment settings requires a direct target invocation when
there is no tracked change selecting the crate.
The service crates `services/*/dks` are no members of the root workspace (own `[workspace]` and Cargo.lock); `standaloneRustTests` in `tools/nx/rust-inputs.mjs` gives the module project of every such crate a `rust-tests`; when the crate holds tests (`hasRustTests` in `tools/nx/test-source.mjs`, the ledger's source scan) it is cached and tagged `rust-cached`, so level `test` (`mise run test`, CI) runs it like a hermetic crate (until then only the merge tier did, and #1020 merged with a red `core/services/machines:rust-tests` because its gate ran level `test`) (`cargo nextest run --manifest-path <crate>/Cargo.toml --release --locked --offline`), found by the `[workspace]` table, so a new service crate needs no list entry. Its inputs are the project files, the production files of its path dependencies (transitively) and the toolchain; the tests read no firmware, `out/` or `dist/` data, so they stay hermetic. Run one with `pnpm nx:pilot run core/services/machines:rust-tests`; a crate without tests (all but `core/services/machines` today) gets no `rust-tests` target at all: running nextest on it would only compile it in release while holding a benchlock slot, and `pack` builds it.
`workspace:fmt-check` is not cached: prettier also opens files it never formats (`.py`, `.rs`),
and nested `.gitignore` and `.editorconfig` files change its result.

Compiler depfiles provide separate evidence. For the cached `rust-tests`, run
`node tools/nx/cargo-depfiles.mjs` after the targets ran. It checks every repository file in cargo's
dep-info files under `dist/cargo-tests` against the crate, its path dependencies and its extra inputs.
It judges only the units of the build the target just made, which cargo names when the check asks for the same build again
with `--message-format=json` (nothing compiles): a target dir also holds the dep-info of other and older builds.
Dep-info does not show run-time reads (`std::fs`), so a crate stays cached only if its tests read no
firmware, generated core or `out/` data.

### Undeclared-artifact guard and read audit

A narrow key holds only the packs, sidecars and port files its `runtimeAcceptance` record declares (`modules`, `aliases`, the project's own pack, the port
files that go with a service; `declaredPackIds` and `declaresPorts` in `tools/nx/device-test-keys.mjs`). A test that loads another one from `dist/` would
replay a cached result when that file changes. Two checks close the gap:

- **Guard (every run).** The device-test target sets `DIGI_DECLARED_ARTIFACTS` (comma list: `pack:<leaf>`, `port`, `port-test`; `*` for a full key, which
  hold every pack and port file) and `DIGI_DECLARED_RECORD` (the project and test file to fix). The readers of `dist/` artifacts (`moduleArtifact`,
  `neededServices`, `serviceMapPath`, `cardPortFile`, `cardPortTestFile`) call `requireDeclared` (`packages/test-support/src/rig/declared-artifacts.ts`), which throws
  `undeclared artifact pack:<leaf>` and names the record. The fix is the record (add the module to `modules`), not the test. Without the variable (a hand
  run, a host test) nothing is checked. `pnpm lint` runs `tools/nx/check-artifact-readers.mjs`: no other device test code names `dist/modules`, `dist/ports`,
  `dist/ports-test` or `DIGI_RUNTIME_MODULES` (`transfer-cli.ts` hands the whole library to `wb transfer` and is the one exception).
- **Read audit (on request, a command; the gate also records it passively, and a setup-only mode records the setup reads without booting, "Read audit modes" below).** `DIGI_READ_AUDIT=<dir> pnpm nx:pilot run <project>:test-device--<file>--dn2 --skip-nx-cache` makes
  `tests/regression/read-audit-setup.ts` record, per test file, the repository files the test process read (`readFileSync`, read-only `openSync`,
  `readdirSync`, `createReadStream`, `fs.promises.readFile/readdir`) and the modules Vitest loaded, as `<dir>/<test file>.<device>.json`. Then
  `node tools/nx/read-audit.mjs <dir>` compares each record with `nx show target inputs <project>:<target> --json` (`files` and `depOutputs`) and lists reads and
  modules the key does not cover (exit 1). `out/`, `node_modules/`, `.git/` and `.nx/` are ignored; a directory read is covered when any input lies below
  it; a built file is covered by the `dependentTasksOutputFiles` pattern the target declares (the lane need not have built it). Further reads are
  counted, not listed, by rules in `EXCLUSIONS` of `tools/nx/read-audit.mjs`, each with its reason: Node builtins Vitest reports as modules, the audit's own setup file, `dist/session-cache/`, the scratch folders a test writes and reads back
  (`dist/svc-providers`, `dist/svc-reload`), and three proxies that apply only when the task's key holds the proxy file: `dist/bytes/images.sha256` and
  `dist/bytes/images/` (key: the split digests `images-<device>-set-<set>.sha256` and `images-<device>-roots.sha256`, or `images-<device>.sha256` for a live key; written from the same `patchkit apply` jobs), `devices/<stem>.toml` (key: `images-<stem>-profile.sha256`), `dist/daemons.json` (key: `daemon-test-<device>.key`) and
  the stock firmware (hashed by `device-inputs.mjs`). `DIGI_READ_AUDIT_INPUTS=<file>` keeps the resolved inputs between runs (not after a key change). Reads by child processes (patchkit, the daemon) are not seen: their bytes are in the image hashes and the patchkit key. The audit is a measured check,
  not proof (a branch the run did not take is not read).

### Patch sets in keys and selection

A device test depends on its own patch sets, not on the whole device file. A `runtimeAcceptance` record has `patchSets: [..]` (default `["emulator"]`): the sets of `[patch_sets]` in `devices/<stem>.toml` that the file boots or reads the members of (`sample-tracks` for the entry and shot tests, `device` for the USB, module-load, live-service and native-page tests, `["emulator", "device"]` for usb-fast, which boots the first and selects its devices by the second). `tools/nx/device-tests.mjs` fails the graph build on a name no device file has, so a set removed while a record still declares it is an error at lint and every Nx call.

- **Digests** (`patchkit:device-images--<device>`, declared outputs `images-<device>*.sha256`, so a cache replay restores them): `dist/bytes/images-<device>-set-<set>.sha256` (the set's image, plan and address-map line and its `members`), `images-<device>-roots.sha256` (the static `--modules` sets) and `images-<stem>-profile.sha256` (written by `patchkit:device-profiles`; the digest of every table of the device file but `patch_sets`, `tools/nx/device-tables.mjs`). `images-<device>.sha256` stays for the gate projects, `fast_roots.py` and the runtime plan check; `images.sha256` (the merge `patchkit:device-images`) for the byte manifest.
- **Narrow key** (every device test file that does not run patchkit live): the profile digests of all device files (the registry loads them all), the device's roots digest, the set digests of the record's `patchSets`, the daemon key, and as raw files only the companions (`devices/<stem>-*.toml`) and the files in folders below `devices/`. An edit of one set's list changes only the keys that declare it. A live test keeps the patchkit key and the whole image hashes. Print a key with `node tools/nx/task-hash.mjs <project>:<target>`.
- **Guard.** The target sets `DIGI_DECLARED_PATCH_SETS` (the union of the `patchSets` of the file's records; `*` for a full key). `rigPlan`, `patchSetHas`, `emulatorSetHas` and the runtime plan take their set through `patchSetOf` (`packages/test-support/src/rig/declared-patch-sets.ts`): a call that names none gets the record's set when it declares exactly one, else `emulator`; a set the record does not declare throws and names the record. Code names a set only in a file whose record declares several. Unset (`dk:dev`, a direct Vitest run), nothing is checked.
- **Read audit.** A read of `devices/<stem>.toml` is covered by the profile digest, of `dist/bytes/images/<device>/set-<set>.*` by that set's digest, of `images/<device>/<id>.*` by the roots digest.

### Read audit modes

The comparison (`tools/nx/read-audit.mjs`) needs records (`DIGI_READ_AUDIT=<dir>`). Three ways to make them:

| Mode | How | Records | Misses |
| --- | --- | --- | --- |
| Manual | `DIGI_READ_AUDIT=<dir> pnpm nx:pilot run <project>:test-device--<file>--dn2 --skip-nx-cache`, then `node tools/nx/read-audit.mjs <dir>` | every read of the test process, after boot included | a run takes a full test; a cached task records nothing |
| Passive (the gate) | `tools/nx/gate.mjs` sets `DIGI_READ_AUDIT=out/runs/gate/<run>/reads` for each tier command (`gate-read-audit.mjs`) and, after the command, runs `read-audit.mjs <dir> --compact --warn-only`: one line per gap, `file: device run: read PATH (project:target): what to edit` (a loaded module: `module PATH`), then a count, written to `<trace dir>/read-audit.txt` | the device tests that really ran under the gate | tasks that replayed from the Nx cache (no run, no record); child-process reads |
| Setup-only | `DIGI_READ_AUDIT=<dir> DIGI_READ_AUDIT_SETUP_ONLY=1 pnpm nx:pilot run-many -t test-device --skip-nx-cache` | every setup read of a real start, in minutes, no emulator | reads after boot (a test body that opens fixtures, a patch applied later); tests that start outside the rig |

The passive step reports only by default: a gap prints and the gate result is unchanged. Warn and fail mode alike write the list and the summary line to `<trace dir>/read-audit.txt` (`--out=`; a run without device-test records writes none). Each line reads `file: device run: read PATH (project:target): what to edit`: for a source or module, the record's `sources`/`modules` in the project's `project.json` (path printed); for a built or hashed file under `dist/` or `firmware/`, the key rule in `tools/nx/device-test-keys.mjs`, or a proxy in `read-audit.mjs` with its reason (a gap under `out/` points the same way, never to the record's sources: other `out/` reads are now checked, only the run's own output is ignored). Proxies are per device: the firmware proxy accepts the stock image of the device named by the device run's `device-inputs.mjs --device`, `dist/bytes/daemon-guest-<device>.key` is covered by the same device's `daemon-test-<device>.key` (the daemon-test file holds the guest key, or the full key, a superset, under `DIGI_DAEMON_KEY=full`), and ports match the device run's `dist/ports/<device>-*.dkport` globs; `proxy:ready` covers the files of the device run's own device ready dir that `device-inputs.mjs` hashes, and not when `DIGI_PK_READY_<DEV>_<VER>` points the hash at another dir; `proxy:samples` covers the sample card of a cell that has one; `proxy:contract-pins` covers `contract-pins.json` (the daemon key hashes it); a device run's read of another device's firmware or port is a gap. Out of scope, covered by byte keys: reads of child processes (patchkit, cargo, the daemons, Python tools). `DIGI_GATE_READ_AUDIT=fail` makes a gap fail the gate (the gate prints that it failed because of the audit); `DIGI_GATE_READ_AUDIT=0` turns the step off; a `DIGI_READ_AUDIT` set by hand is left to its owner (`readAuditMode`, `tools/nx/gate-read-audit.mjs`).

Setup-only mode: `DIGI_READ_AUDIT_SETUP_ONLY=1` makes the rig (`startRig`, `packages/test-support/src/device/runtime-rig.ts`) run every setup step of its start (image, artifacts directory, cards, the packs, ports and fixtures the test loads) and stop with `SetupOnlyStop` before the daemon; the block's tests end skipped. A start outside the rig (`Session.start` called directly, the stock-firmware emulator) fails with `starts a daemon outside the rig ... not covered`; list those files as not covered. Passive and manual see after-boot reads of tests that ran; setup-only sees none of them.

### Rig preflight

A device run fails for reasons that need no boot: a pack that is not built for the device (`dist/modules/st/*.dkm`), a device without prebuilt
images whose device run has no patchkit runner (the rig throws "needs patchExec"), a missing port file. `tools/nx/rig-preflight.mjs` finds them in seconds
from the Nx graph and the device data (`devices/*.toml`; never a device name). For each device run it checks:

1. **The rig rule** (`rigNeeds`, one function; the mirror of `resolveImage` over `hasPrebuiltImages`, which is the one definition of prebuilt images: the device has an acceptance cell, `[acceptance] firmware`, in `packages/test-support/src/firmware-inputs.ts`; `ready_dir` is only the optional snapshot of a cell and decides nothing here): a device
   without prebuilt images needs the patchkit runner: the device run must be live (`DIGI_PATCHKIT_LIVE=1`, i.e. the test imports `runtime/patchkit.ts`) and depend on
   the patchkit build (`patchkit:cli`).
2. **The declared artifacts** (`DIGI_DECLARED_ARTIFACTS`, the set of the guard above): each `pack:<leaf>` exists as `dist/modules/<device>/<leaf>.dkm|dks` or
   is an output of a dependency of the device run (a `:pack` target packs for the module's ports only); `port` and `port-test` likewise. A pack that is only a
   named module under test of the project (allowed in the key, not loaded) is not required. A full key (`*`) is not checked.

It prints `file: device run: problem — fix` lines and exits 1. The gate runs it on the selected device runs (basic device check included) before any device task: the gate stops with
`rig preflight failed`; `node tools/nx/gate.mjs --level all --explain` and `mise run test:plan` print `gate: rig preflight: N device runs, M
problems` and the lines, without failing. On named targets, or on every device run:

```sh
node tools/nx/rig-preflight.mjs <project>:test-device--<file>--<dev> ...   # a no-op parent test-device--<file> expands to its deviceRuns
node tools/nx/rig-preflight.mjs --all
```

The unit cases are `tools/nx/tests/rig-preflight.test.mjs` (`nx-selection`). It does not see a wrong patch set or a root the rig image lacks: those
are decided inside the test's rig options.

### Daemon store

`verify_build daemons` (the `digi-control:daemons` target) keeps the coupled `digi-emud` daemons in
`<git common dir>/emud-cache/<dev>/<key>/` (`digi-emud`, `key.txt`, `depfile.d`). All worktrees of the
clone share it and it is never committed. A worktree with the same key restores the daemon and builds
nothing; a stored file is never rewritten. The last 4 used keys per device stay (a restore refreshes the use time),
and so does every key that `dist/daemons.json` of any worktree of the clone points at: the store holds at most 4 plus one per active lane.
`digi-control:daemons` has `cache: false`, so every run restores or rebuilds the entry. `DIGI_EMUD_STORE` moves the store (tests only).

The key is printed by `node tools/nx/emud-key.mjs key --device DEV` (the Python launchers call it through `tools/devtools/emud_key.py`; the core library key is `tools/nx/core-key.mjs`): a sha256 over the
content of the repository files in `SOURCE_GLOBS` and `RECIPE_FILES`, every file of the generated core
directory, the PGO profile (the newest of the device, as `wb pgo` resolves it), the `tools.rust` pin from `mise.toml`,
`rustc -vV` of that toolchain, and the build flags. Task definitions in `mise-tasks.toml` are excluded.
Narrowing this input changes the key once, so existing stored daemons miss on the next request.
A device without its stock firmware or ready directory is skipped (`SKIP` on stderr); the command fails when no daemon is built.

Each build audits itself: `verify_build` compares the dependency file cargo wrote (`digi-emud.d`) with
the key. A dependency that the key does not cover (and that is not under the cargo target dir) fails the
build, so nothing is stored with an incomplete key. Add the missing path to `SOURCE_GLOBS` in
`tools/nx/emud-key.mjs`. `node tools/nx/emud-key.mjs audit --device DEV --depfile FILE --target-dir DIR --daemon`
repeats the check on a kept file.

The generated SHARC core library store (`verify_build cores`): [Core library store](../packages/emulator/README.md#core-library-store).

To clear the Nx cache: `pnpm nx:pilot reset`.

## PCM pins

A PCM pin (`tests/scenarios/*.json`, the device pins `<case>.pcm.json`, the rig pins) is set or changed from a numeric report of the captured signal (pitch against the expected note, crest factor, harmonics, level envelope, onset, stereo match), with the WAV kept for listening; never from a hash alone. Claude approves when the report matches what the fixture should produce; a change in how a module sounds goes to Em. The harness keeps the capture: a pending or changed device pin prints its artifacts directory, which holds `run.wav` (stereo float32, 48 kHz). The report for a pin names the expected values (for `test/sine` at note 60: 261.63 Hz, crest 1.414, no harmonics, a steady level) beside the measured ones. Fingerprint pins (a numeric fingerprint with tolerances compared by a tool, replacing the hashes) are written by the pin CLI of `@digi/sharc-rig-kit` (docs/plans/test-architecture.md T2).

`tests/sharc/integration/test_sharc_golden.py`
hashes six SHARC core outputs: a refactor keeps them; an intended change updates them with
`--update` and says why.

Rig pins and device pins are numeric fingerprints compared with tolerances by one comparer (`packages/sharc-rig-kit/src/pcmpin.ts`,
import `@digi/sharc-rig-kit/pins`). A hash alone never sets a pin.

**Fingerprint v2** (plain numbers, no audio; the reader still accepts v1, comparing its onset, peak, bands and block levels):

| Field | Meaning |
| --- | --- |
| `rate`, `channels`, `frames`, `window_frames` | the format; `window_frames` is the number of frames analysed from the onset (device pins: 12000 = 0.25 s; rig pins: null, the whole output) |
| `onset` | first frame with a sample above 1e-6 |
| `peak_db` | peak, dBFS |
| `stereo` | `identical` (L = R) and `max_diff` (largest abs(L-R)); two channels only |
| `rms_db` | level of each 10 ms window, dBFS |
| `bandHz`, `bandDb` | 64 log-spaced band levels, 40 Hz to 22 kHz, of the channel mix |
| `periodic` | only when the fundamental and harmonics 1..6 hold 90 % of the energy: `pitch` {`hz`, `midi`} from the parabolic peak of the zero-padded Hann spectrum, `crest` (peak over RMS) and `harmonics_db` (2..6, dB re the fundamental) |
| `block`, `block_rms` | rig pins: RMS per 32-sample block |
| `tolerance` | the fields below that differ from the defaults |
| `exact` | `{ sha256 }`: the pin is exact |

**Tolerances** (defaults tight enough that a change you can hear fails): `onset` 0 frames, `level_db` 0.1 (peak and each 10 ms window),
`band_db` 0.5 (bands more than `band_floor_db` = 60 dB under the loudest band are skipped), `pitch_cents` 1, `harmonic_db` 1
(harmonics under `harmonic_floor_db` = -80 dB in both signals are skipped), `crest_pct` 0.5, `rms_floor_db` -90 (a 10 ms window under it in both is skipped).
`compare(pin, capture)` returns the differences in plain words and an empty list when the capture is within tolerance:
`pitch +14.0 cents`, `level -3.1 dB from 200 ms to 250 ms`, `harmonic 3 rose to -38 dB`, `onset moved 32 frames`,
`bands moved: 102-20942 Hz -2.0 dB`, `L and R differ now`. A test fails with that list.

`exact`: the pin also needs the SHA-256 of the analysed float32 words (the fingerprint differences are listed all the same, or
"only bits differ"). Use it only where the test proves identical output: the device pin `equiv-dn2-set` (exact RECIPS output,
finding 102; written with `--exact`). `equiv-dt2-sine` and the rig pins are tolerant: a refactor that keeps the sound within
tolerance passes without a re-pin.

**Rig pins**: `tests/dsp/pins/<module>.<device>.<case>.json`, beside the test file whose case says `unchanged()`. Only
`dsp-motion --tests --pin` writes them ([Pins](INSTRUMENTATION.md#pins)); a tolerance in the old file stays.

**Device pins**: `services/machines/tests/voice/pins/<case>.pcm.json` (`pcmPinFile`), checked by `defineEquiv` over 12000 stereo frames
from the onset (`checkCapture`). Cases of a plain sine (`sine: { note }`) also assert properties that hold whatever the pin says:
pitch within 5 cents of the note, crest factor of the second device run of the window within 1 % of sqrt(2) (`crest_settled`: the amplitude of the DT2 sine starts 1.7 % high and settles within about 0.15 s, which the whole-window crest includes), harmonics under -60 dB, level steady within 0.5 dB.

**Equiv pins are onset-aligned.** A device pin of `defineEquiv` compares the signal from the onset on (12000 frames, fixed length), so an exact pin's SHA-256 is taken over the onset-aligned signal. The onset stays in the fingerprint and the report, and it may move by whole DSP blocks, at most 4 in `defineEquiv` (2 elsewhere; `block` of `checkCapture`: `deviceBlockFrames(device)`, the sample rate over `dsp_blocks_per_second` of the device profile, 32 frames on DT2 and DN2). A shift of another size, or of more blocks, fails. Reason: a change that makes each block cheaper (the fx stubs of R12-8) moves the block in which the key press lands, so the note starts a block earlier or later; the signal from the onset on is unchanged (findings 45, 57). A pin written after such a shift records the new onset. Why 4: the main loop reads the key on its next pass, so the onset depends on where the loop stands when the key goes down. Twelve notes on each of three Digitone II builds (before the zeroing of PR 1325, with it, and with its limit) started 121 to 217, 121 to 249 and 121 to 185 frames after the press.

**Failure and report**: a failed or missing pin prints the differences and the full report, expected beside measured (format, onset, peak,
stereo, level range, loudest bands, pitch, crest factor, harmonics), and writes `<case>.plot.png` (the window and the pin's band curve) and
`<case>.window.wav` beside the capture (`out/runs/...` of the case for a device pin) for listening. For a rig pin, `--pin` writes the WAV and plot to `out/dsp-pins/`.

**Approving a pin**: read the report; Claude approves a pin that states the fixture's own facts (for the DT2 sine: 261.63 Hz = MIDI 60, crest
1.438 over the window and 1.412 in its second device run, harmonics -115 dB, peak -23.9 dBFS, level within 0.4 dB, L = R) and a change that keeps the sound; a change of the sound goes to Em. Then write it from the capture
(the WAV the device test keeps beside the run, `run.wav`, or the window WAV) with the CLI:

```sh
node packages/sharc-rig-kit/src/pin-cli.ts show  --wav CAPTURE.wav --pin PIN.json   # report and differences, exit 1 on a difference
node packages/sharc-rig-kit/src/pin-cli.ts write --wav CAPTURE.wav --pin PIN.json [--window 12000] [--exact] [--tol pitch_cents=3,level_db=0.2]
```

## Waiting on runtime events and reading the screen

- `rt.listen()` and `events.until(kind, match, { withinMs })` read the runtime log; the log commands exist only while `digikit/debug` is loaded (`installWithDebug`).
- `ringWatch` (`tests/regression/runtime/runtime-menu.ts`) reads the runtime's small ring (32 events) straight from guest memory, so it works without the debug module, for
  example in a card rig whose runtime has none (`CARD_SYMBOLS` of `card-symbols.ts` carries the symbols). `next(kind, match, { withinMs })` waits in emulated time; poll every
  100 ms, as the ring is short. Events a test must see are logged with `DK_LOG_F_KEEP`, which the ring keeps.
  Use `rt.listen()` when the debug module is loaded anyway, `ringWatch` otherwise.
- `viewStackFacts(device)` and `readViewStack(read, facts)` (`packages/test-support`, `boot-window.ts`) give the firmware's view stack from guest memory, the top view first (object, class
  pointer, opaque byte): compare the identity of the top view, never count views. `readTopMenuItems(read, facts)` gives the item count of the top view's stock menu (SETTINGS).
  `emulatorRead(session)` is the `read`. A screen is never read from pixels.

## Guest coverage

Which ColdFire functions of our loaded code the device tests run, per test. Off by default; `DIGI_COVERAGE=1` turns it on for a device test run:

```sh
DIGI_COVERAGE=1 pnpm nx:pilot run core/services/fx-send-tests:test-device--track-send-knobs--dn2   # the profiles land in dist/coverage/<project root>/<target>/
node tools/devtools/coverage_report.ts dist/coverage --min-tests 5                                 # totals per module, per test, overlaps; writes coverage.json and coverage.md
```

How it records. `Session.start` sends `coverage.start` with everything above the firmware's own image (`coverageRanges`, `loadedCodeRange`: from the end of `cf.flash_cave` to the end of `cf.expansion`; the runtime core is placed in the expansion region, and the arena that holds the modules and services is bss of the runtime below it) before its first `firmware.load`; the daemon arms every runtime it installs, after the snapshot restore. The engine keeps the ranges and arms every runtime it installs, and it keeps the hits of a runtime that a reload replaced, apart by generation (`coverage.dump` returns `hits` of the running runtime and `retired` per replaced one), so recording survives reloads and no hit is resolved against another generation's load table (the recorder keeps the memory read at each case end by generation) (`packages/emulator/engine/src/engine/coverage.rs`). A recording restores the snapshot like any other load (no cold boot, no measurable wall time, about +4 s of CPU per light test): `Cpu::coverage_start` evicts the cached decodes of the ranges, so code the restored runtime already ran is recorded when it runs next. What the snapshot skips (the boot and init of the runtime, card init) is therefore not recorded; the profiles carry `coverage.cold_boot` (false) and the report flags windows that were not cold. Recording rides on the decode cache miss in `Cpu::fetch_miss` (one decode per first execution; the hit path is untouched). Each case end of the rig (`RigHost.coverage`, in `endCase`) calls `coverage.dump` with `reset`: the window of the case is taken and the next one starts empty (the reset evicts the cached decodes of the ranges, so the next case sees its code run again). `tests/regression/runtime/coverage-recorder.ts` records facts and resolves nothing (it runs no tool and imports no address map code, so a change to the report never changes the key of a device test): at each case end it writes `<test file>.<test name>.raw.json` (`dk.coverage-raw/1`) with the window's `start_used`, the image's sha256 and a copy of its ship map (`ship-<8 hex digits>.addrmap.json`, beside the raw files), and one window per load generation: the hit addresses (ascending, delta coded) and, for the generation, the raw memory of the module tables (`DKRT_INDEX`, the host directory, the DSP ranges, `dyndsp_info`, the providers and the head of each module entry, as hex by symbol: the read plan of `dkaddrmap::snapshot`) read while that generation ran. A rig with a fresh lifecycle (the conformance cells, the runtime tests) has one case and writes it at `close`. The report (`tools/devtools/coverage/resolve.ts`, run by `coverage_report.ts`) does the rest: `patchkit addr --snapshot` decodes each generation's load table (after checking the snapshot against `patchkit addr --format reads` for the ship map), `patchkit addr` names the hit addresses against the ship map and the module maps (`dist/modules/<device>/<leaf>.addrmap.json`), and the report derives the functions per module (the module's functions, and `runtime` for the ship map), the instruction offsets per module (from the load address; absolute for `runtime-<image>`), the unresolved hits (no map names them, such as the system package, which has no map file), the lost generations (a runtime a reload replaced inside the window with no table read while it ran: its hits count as unresolved and the report flags the window) and `cold` (`start_used`), and the function totals of each device (the never-hit lists).

Nx. `DIGI_COVERAGE` is no part of a device test key: recording does not change a test's result, so a later delta or fix round (not recording) reuses the cache entries of the gate that recorded. Each device run starts with its coverage directory emptied (`rm -rf` in its command) and declares `dist/coverage/<project root>/<target>` as its output and sets `DIGI_COVERAGE_OUT` to it, so the profiles it recorded, if any, are restored with a cache hit (a run without `DIGI_COVERAGE` leaves none). Without Nx, `DIGI_COVERAGE=1` writes to `out/coverage` (or `DIGI_COVERAGE_OUT`).

Limits. A boot restored from a ready snapshot ran its start-up code when the snapshot was made, not in the test: only a cold boot (a miss of the snapshot cache) records it. Functions are named from the maps of the image and of the packs; code the maps do not name counts as `unresolved`. The load table is read at the case end, so a test that reloads a different module set maps the earlier hits through the last table.

### Lines, lcov and the HTML report

`mise run coverage:html` puts the device coverage on source lines and next to the lower levels. It reads the raw per-case files of `DIGI_COVERAGE=1` runs (under `dist/coverage/`, or the directories named after the options) and does not run device tests itself. The report places the instructions of each case on lines: the offsets per module (from the load address) go through the line table of the module, and the runtime's absolute addresses through `runtime-<8 hex digits of the image's sha256>` (`patchkit lines --plan`, which `coverage:html` runs for each image that ran).

```sh
mise run coverage:html                                         # device profiles under dist/coverage -> dist/coverage/lcov.info and html/index.html
mise run coverage:html -- --host --level test --lang rust,ts --project dkrt-svc-fx dk-session   # run the host coverage first (a separate instrumented build)
mise run coverage:html -- --lcov unit=out/coverage/rust.lcov   # use the tracefile of an earlier `mise run coverage`
node tools/devtools/coverage_report.ts dist/coverage --lines dist/coverage/lines --host unit=out/coverage/ts.lcov   # the report tool alone: Markdown, JSON, lcov/*.info, audit.html
```

Line tables. `patchkit lines MODULE... --out DIR` writes `DIR/<module id with / as ->.lines.json`: ranges of module-relative addresses (the offset the load table gives) with a repository-relative file and a line. It builds the module's object again with line tables in a side build: a Rust object with `-Cdebuginfo=line-tables-only` (a rustflag, in a target dir of its own, `<cargo target>-lines`, cloned from the shipped one on its first use), C sources with `-g1` (`LINES_CFLAGS` in `packages/patchkit/src/build/toolchain.rs`, the gcc counterpart of `-gline-tables-only`; assembly sources get none). Both go through one reader of the DWARF line program of the merged object (gimli, `packages/patchkit/src/build/lines.rs`); `coverage:html` runs it for each module that ran and has no file yet. `patchkit lines --plan PLAN --out DIR` does the same for the resident runtime of an image: for each Rust or C object of the modules in the plan it finds the base `apply` gave it (a section of the object with a symbol in the plan), accepts it when every function of the object is in the address map beside the plan at that address, and writes `DIR/runtime-<image>.lines.json` with absolute addresses (the runtime is built with the Rust toolchain environment: run it under `mise x --`). The shipped build is not touched: its flags, objects and packed bytes are those of a build without the command. The Rust side build must give the shipped object's symbols: the rustc wrapper (`rustc_wrapper.rs`) leaves the debug-info level out of `-C metadata`, so the crate hashes in the section names are the shipped ones (a wrapper that hashed the flag made every name differ and every table empty). Line tables still nudge the code generator in a few functions, so only the sections the side build reproduces byte for byte are placed (the file says how many are not, `unmapped_sections`; their lines are missing from the report); a module of which it reproduces none is an error, not an empty table. `coverage_map.ts` prints the share of executed instructions that have a line and names every module under half. A line is instrumented when the table has an address for it and hit when one of its instructions ran. Code from other repositories (the standard library) has no file in the repository and is left out. Assembly sources have no table: their functions count at function level only.

Reports. `lcov/device.info` (test name `device`; a count is the number of cases that ran the line), one file per lower level given (`unit`, `integration`; paths made repository-relative), merged with `lcov -a` into `lcov.info`, and `genhtml` over it into `html/` (source pages with hit and missed lines). Host levels come from `mise run coverage` (cargo llvm-cov and Vitest v8); the Rust one is a separate instrumented build with its own target dir (`dist/cargo-llvm-cov`), so its first run pays a cold build of the crates it covers.

Audit (`coverage.md`, `audit.json`, `html/audit.html`). Coverage is a candidate signal, not proof. Per device test: the lines it ran, the lines beyond the baseline (the lines every case of the device ran, i.e. the boot, plus the cases of `--baseline REGEX` on the test file name, e.g. a smoke test), the unique lines (beyond the baseline and run by no other test of the device) and the lines a lower level covers too. A test with at most `--min-unique` (default 2) unique lines is a candidate to merge or drop; a test whose lines beyond the baseline are all covered by a lower level is a candidate to move down. A table lists the source files with the most lines that a device test and a lower level both cover. Function names of guest code (demangled paths) do not match host function names, so the overlap is by line.


### Coverage map

Only `mise run tia:record` records it: the full gate (`test:all`, with its arguments) with `DIGI_GATE_COVERAGE=1`, slower than a normal gate. No other run does. The selected device runs all run again, because a replay records nothing. The command of every device test turns that variable into `DIGI_COVERAGE=1` (`tools/nx/gate.mjs`, `tools/nx/device-tests.mjs`; host tasks never see it), so each case writes its raw file into its run's `dist/coverage/...` as above. After the run the gate calls `node tools/devtools/coverage_map.ts` (also runnable alone on `dist/coverage`), which resolves the raw files to source files and lines through the same tools as `coverage:html` and writes `out/coverage-map/<worktree name>/<device>/<test id>.json` (never committed; `out/` is shared by the lanes and a map names the commit its gate ran on, so each lane keeps its own, `tools/nx/tia/map-files.ts`):

```json
{ "test": "file name", "device": "dn2", "commit": "<head>", "files": { "services/fx/src/lib.rs": { "sha256": "<content hash>", "lines": [12, 13] } } }
```

Each covered file carries the sha256 of its content, so a later change tells the tests whose files are unchanged from those to rerun. Run it under `mise x --` when alone (the runtime line tables need the toolchain; the gate has it). The map covers only guest code that ran after the snapshot restore (a test whose load boots cold, `start_used: cold` in its raw file, records its boot too): boot and init code (loader, store, settings, card init) is in no map, so a changed file that no map names must select wide. Test impact analysis reads it in shadow mode ("Test impact analysis" below); no selection acts on it yet. The map is updated per test: a test the run recorded gets a new entry, a test it did not (a failed or partial gate, a cached task whose entry holds no coverage) keeps its old one, and an entry goes only when its test file is gone. Entries are comparable only by `start_used`: the reports show it per test, and boot and init are in the map of a test only when its load missed the snapshot.

Completeness. The runtime's line table is made from the plan of the image the test ran on, the recorder copies beside the raw files (`ship-<image>.plan.json`, taken from the run directory of the session while it exists), else found under `dist/bytes/images` or in a session directory of `dist/session-cache` (`<device>-<n>` or `<key>/<device>-<n>`); a module's table is made again when its address map is newer. A test whose image has no plan left (a gate recorded before the recorder kept plans, and the run directory reused or removed) has `"incomplete": ["runtime-<image>"]` in its entry and the tool warns: its files are missing the resident code, so a consumer must run it, never read the absent files as untouched. A module with several lined objects (`core/services/machines`: the main and the Syntakt peer object) has a table per device (`patchkit lines MODULE --device D` writes `<id>.<device>.lines.json` from the objects that device gets).

A map from the data of an older gate. The tools of the checkout read raw files of any gate, but the `patchkit` they call must be built from the checkout (`nx run patchkit:cli`, or `DIGI_PATCHKIT=PATH`): an older one lacks `addr --format expected` (the snapshot check stops with "patchkit addr ... usage") or `lines --device` (the warning "no line table for MODULE" names it). The module sources must be those of the gate's commit, because a line table is made of the object built now: build the map in a lane at that commit with the newer tools overlaid, link its `dist` to the gate's, and run `patchkit build` there first (the objects of the services are not in git).

### Test impact analysis (shadow mode)

[Plan](plans/test-impact-analysis.md). It runs only by hand: `mise run tia:record` writes the map, `mise run tia:explain` computes which device runs the map says a change can reach. No gate computes, prints or records it, and it skips nothing.

- A worktree with no map (`out/coverage-map/<worktree name>/`, written by `mise run tia:record` here) gets `tia: no map: wide`.
- The **base** is the newest map commit that is an ancestor of HEAD (the last recording here); the changed files are `git diff -M -U0 BASE HEAD`, so renames follow the old path and deletions the old side. An entry whose commit is not an ancestor of HEAD, or whose file hash differs from the file at HEAD while the diff does not show it (changed before the base), is stale.
- **Per device run** (`tools/nx/tia/select.ts`, pure, over fakes in `tools/nx/tests/tia.test.mjs`): kept when it is the basic device check; when it was selected for a select-wide file (headers, data, `ports/`, `devices/`, `sdk/decl`, ABI files, generated tables, boot code: `tools/nx/tia/wide-class.ts`); what the map cannot vouch for contributes exactly the runs the project selection picked for that file, mapped files narrow, and the union is the set; when it has no map, an `incomplete` entry, a stale entry, or is a Syntakt run (its peer layout is unverified); when the selection picked it for a changed file that no map names (an unmapped, new or helper file); or when a file of its map entries changed (the reasons give the file and the old-side lines the change touched that the test ran). Anything else the map shows it cannot reach: `skip`.
- A changed `.ts`/`.tsx` file whose type-stripped JS is the same (Node's strip-only transform; comments and whitespace normalised; an enum or namespace the strip refuses counts as changed) is not a changed file here. Unit and type tasks are unaffected.
- Beside `skip` the result lists `add` (runs outside the selection whose map reaches the change) and `lineSkip` (what line level would also skip).

`mise run tia:explain -- --base SHA [--record FILE] [--map DIR] [--root WORKTREE] [--worktree]` prints the decision with the reason per run, for the device runs of `--record` (default: the newest `selection.json` under `out/runs/gate`; `--record none` lists only what the map reaches). `--worktree` judges the uncommitted tracked changes instead of HEAD. `--base` defaults to the newest map commit that is an ancestor of HEAD.

`mise run test:fanout -- [--map DIR] [--top N] [--json]` (`tools/nx/test-fanout.mjs`, decision in `tools/nx/tia/fanout.ts`) reports, for each tracked file with commits in the last 90 days, how many device runs a change to it selects, answered two ways and weighted by churn. Runs nothing; about a minute. `--map` defaults to the worktree's map; pass a map directory to use another. It prints a markdown table of the top N (default 30) by Nx fan-out times 90-day commits, a per-class summary and the weight per directory; `--json` prints every row.

- **Nx fan-out**: the device runs Nx reaches from the file alone: one `nx affected --explain` against the empty tree (every file changed), then the cut of `tools/nx/explain.mjs` (`reachedTasks`) per distinct set of tasks that name the file. Import and project-graph driven, with the device cache keys. The gate does not select by this: it selects by folder.
- **Executed fan-out**: the device runs (device and test file) whose map entry shows a line of the file executed. The map holds guest code (`.rs .c .h`) only: any other file, a file in a directory with no mapped file, and a file newer than the map's commit show `n/a` (unknown, not zero). Entries marked `incomplete` still count what they hold.
- **Class** (shares of the runs; thresholds are printed): `over-coupled` (Nx at least 25%, executed at most 5%: the selection is wider than the code), `central-hot` (executed at least 25%, 8 or more commits in 90 days), `central-cold` (same, fewer commits), `unattributed` (Nx at least 25%, outside the map), `fine`.

The fixes the classes point at: split a file by concept so a change reaches one concept's tests; set a test up directly instead of through a wide helper; split an Nx project so its inputs stop reaching every run; pin a wide file with a contract test so its change need not select device runs.


## Semantic traces

Dormant test tooling: nothing runs unless `DIGI_TRACE` or `DIGI_REPLAY` is set (an env check at session start; the hooks are `if (traceEnabled)` guards). No test adopts it yet. It exists to prove helper refactors offline and to compare what a test did before and after a change of its waits.

What a trace records (ndjson, one record per line; `packages/dk-session/src/trace-recorder.ts`): the panel inputs of a test (`input`), every host command of the dk protocol with its reply (`req`), each runtime log event once (`event`, from the LOG pages the test read), decoded view-observer states (`view`), guest memory words read through `emulatorRead` (`read`), and a `mark` per test (suite setup is its own `[setup]` section). Each record carries `a` (inputs and non-LOG requests so far: the causal position) and `ms` (emulated ms).

- **Record**: `DIGI_TRACE=out/traces/NAME.ndjson pnpm nx:pilot run <project>:test-device--<file>--<dn2|dt2>`. The file is appended to: delete it first. A path ending in `/` is a folder: each test process writes its own `<repo-relative dir of the test file, / as ->--<file stem>--<device>.ndjson` (`traceFileName`), so tests running at once do not interleave; record a whole batch in one run: `DIGI_TRACE=out/traces/before/ pnpm nx:pilot run-many -t test-device--<file>--dn2 --skip-nx-cache` (a cache hit records nothing). A recorded trace holds firmware-derived screen text and memory: it stays under `out/` (ignored) and is never committed; unit tests use hand-written synthetic traces.
- **Replay**: `cd tests/regression && DIGI_DEVICE=dn2 DIGI_REPLAY=/abs/out/traces/NAME.ndjson pnpm exec vitest run <path of the device test file>` (the command of the Nx target without the emulator slot). `runtimeTests` and `runtimeSuite` then skip the emulator, boot and setup and give the unchanged test body a `DkSession` over `ReplayDaemon` (`packages/test-support/src/replay-daemon.ts`): one transport that answers each command with its next recorded reply (verifying the request body) and serves LOG pages from the event store, and a client of six methods (input tap, button and turn, memPeek, step, status; a virtual emulated clock). Seconds, no device. The first request the trace cannot answer fails with `replay of 'TEST': first unmatched request 0xCMD ...`; the test's own assertion failure is reported next to it (the divergence is checked in an `afterEach`, so a test that swallowed the error still fails).
- **Compare**: `node tools/devtools/trace_compare.mjs A.ndjson B.ndjson [--context N]` prints the first divergence of the normal form per test with the lines before it, exit 1. With two folders (`trace_compare.mjs out/traces/before/ out/traces/after/`) it compares files of the same name and prints per file `equal`, its first divergence or `missing in before|after`; exit 1 on any difference or missing file. `normaliseTrace` and `compareTraces` (`trace-normaliser.ts`) drop event firmware time and sequence numbers, `ms` and `a`, wall times and temp paths, memory-read bytes beyond the requested ones; the random ticket of module query requests (MODULE_UI call and poll) is masked, and so is the `stable` word of the INFO reply's boot report (it shows the age of the restored snapshot, not the code); replies of polled commands (RELOAD_STATE, LOADS, MODULES, whose reply starts with a counter that grows per poll, PROFILE_STATE, REMOTE_STATE, and the probe STATUS and READ polls of a live capture) become `polled (was read)` with their values kept in `polled`; equal consecutive lines collapse, so poll counts do not matter. Repeated runs of one test compare equal.
- **Limits**: install-heavy setups and upload data are not recorded (requests over 64 KiB keep only their length, and a replay answers them empty); polled values are replayed in recorded order, not as a function of time; a fake answers only what was recorded, so a body that asks something new fails by design; the test's own timing (poll counts, timestamps) is not part of the comparison; SHARC audio and PCM are not recorded; replay serves only `runtimeTests` and `runtimeSuite`, and `Session.start` throws when `DIGI_REPLAY` is set (`packages/test-support/src/replay-guard.ts`), so a test of any other kind fails instead of running live.
- **Named views**: `[ui.views]` of `devices/<device>.toml` maps a name to the class of a view (vtable + 8, the `classId` of VIEW_CHANGED), each with its evidence and a mark (**[D]** measured with the observer, **[O]** not measured on that device). `rt.ui.tap(key, { until: { view: 'settings' } })` ends on the firmware's VIEW_CHANGED to that class when `digikit/debug` is on the card (the observer is armed before the key; free-running runtime rigs only), and otherwise when the top of the view stack read from guest memory is a view of that class that was not the top view before the key; the rig picks the mechanism, the caller never does: a free-running runtime test (`runtimeTests`) with the module on its card uses the observer, a runtime test without it and every card rig (the daemon is paused and each protocol call goes through the rig's `usb`) read memory. `{ stack: fn }` takes a predicate over the stack now and before; a name the device file lacks throws before a key is sent. `withViewObserver` and `viewChanged` (`@digi/test-support/rig/runtime-views`) give the events for a wait that is no named view. `until: { drained: true }` is the delivery of an input, not its result: new waits name the view, event or state they need.
- **View log**: `DIGI_VIEWLOG=PATH` (or `1`: `out/traces/viewlog.ndjson`) appends the view stack (object:class:opaque, top first) before and after every `ui.tap` and `ui.turn` of the regression `Ui`, to find the class of each view an input opens (the log gives the vtable word; `fw.py class NAME` names it) and which inputs change the stack (`until: { view: NAME }` fits those; a change inside one view needs its own state, such as the menu cursor `selected`, or an event). The merge cache key does not include it: run the test file's command directly (`DIGIKIT_TIER=full` for `full: true` scenarios) when a cached result would skip the run.
- **P4 use**: record a test before a helper or wait refactor, replay the refactored test offline against that trace (it must pass with unchanged bodies), then record again and `trace_compare` the two traces: a wait change that alters inputs, requests or events shows up as the first divergence.

## Moved sections

These sections of this file now live with the tool they describe. Code comments and older docs that quote the old heading by name (`docs/TESTING.md "Sound checks"`) mean the section below.

| Old heading | Now in |
| --- | --- |
| Levels | "Test levels" above |
| SHARC-only rig | [packages/sharc-rig/README.md](../packages/sharc-rig/README.md) |
| Machine and FX conformance; The Vitest kit; Sound checks; Pluck test coverage; Adapter tests on the rig | [packages/sharc-rig-kit/README.md](../packages/sharc-rig-kit/README.md) |
| Resumable SHARC matrix | [docs/PERF-MATRIX.md](PERF-MATRIX.md) |
| Retiring idle lane builds; Removing finished lanes; Disk hygiene of kept lanes; Run directories and stores in `out/` | [docs/LANES.md](LANES.md) |
| Digikit boot scenarios; memory audit and capacity tests; DSP budget gate (patchkit smoke); Owner hashes (`patchkit owners`) | [docs/PATCHING.md](PATCHING.md#digikit-boot-scenarios) |
| SDK-surface coverage | [sdk/README.md](../sdk/README.md#sdk-surface-coverage) |
| AOT versus interpreter equality | [tests/regression/scenarios/README.md](../tests/regression/scenarios/README.md#aot-versus-interpreter-equality) |
| Render cache | [tests/scenarios/README.md](../tests/scenarios/README.md#render-cache) |
| Byte manifests for repository moves | [tools/nx/README.md](../tools/nx/README.md#byte-manifests-for-repository-moves) |
| Coverage; Desktop UI preview | [docs/DEVELOPMENT.md](DEVELOPMENT.md#coverage) |
| The boot window | [docs/INSTRUMENTATION.md](INSTRUMENTATION.md#the-boot-window) |
| Core library store | [packages/emulator/README.md](../packages/emulator/README.md#core-library-store) |
| Session, snapshot and card caches | [packages/test-support/README.md](../packages/test-support/README.md) |
| Layout (test directories) | [docs/LAYOUT.md](LAYOUT.md#test-directories-and-harness) |
| Analysis inputs (sections, SHARC database, ColdFire dump) | [docs/TOOLS.md](TOOLS.md#analysis-inputs) |

## Known issues

- fx-contract: the onset shift varies by +-64 samples between identical runs (free-running coupled
  emulator); the tolerance is 128.
- DN2 chorus-width sweep assertion (full `fx-dn2` tier): an open question whether the oracle or the
  DSP is wrong. See [tests/regression/scenarios/README.md](../tests/regression/scenarios/README.md).

