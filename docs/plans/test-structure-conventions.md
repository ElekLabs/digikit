# Test structure conventions: the file system is the configuration

Status: Plan, for Em's review, 2026-12-23. Owner: Agent orchestration and implementation review session.
Replaces the 18 December draft of this file. Marks: **[D]** measured or read once, **[E]** estimated.
Facts checked against main at e31f1c8ce4 (2026-12-23). The replay figures in sections 2, 3 and 6 are from the writer's replay of 13 PRs;
no run record is committed, so main cannot reproduce them. They are [D] from one session and need a recount before Em relies on them.

## 1. Goal

Convention over configuration. Where a file sits and what it is called decide four things: its owner (the project), its kind (the file
suffix), its level (`test`, `integration` or `e2e`, as in [testing](../TESTING.md) "Test levels"), and which device tests a change
selects. No hand-kept selection tables.

The rule we want, stated once: a changed file selects the device tests in its folder, or in any folder above it. The folder is one owner
of behaviour (a service, a platform module, a content module or a part of the runtime core, "Test names and locations" in testing): its
code, its interface slice and its device tests.

## 2. Measured state (2026-12-22 and 23)

Over 13 recent PRs the merge check selected 611 device runs [D]. Where they came from:

| Source of the selection | Runs |
| --- | --- |
| Ports | 168 |
| The whole-image area | 165 |
| The basic device check | 113 (about 190 with overlap) |
| Other runtime areas | 74 |
| Owner rules | 39 |
| TypeScript imports | 38 |
| Not itemised in the source | 14 |

The rows add up to 597; the source of the 611 does not itemise the other 14. Configuration that does this selection today:

- `tools/nx/runtime-areas.json`: 548 lines, 39 areas, 141 globs, 119 test entries. Its own `_doc` calls it an approximation.
- `hostProven` (in the same file), and the `runtimeAcceptance` records in 64 `project.json` files [D, counted on main].
- The level table in `tools/nx/test-levels.mjs`.
- The groups in `config/gate.json`, the foundations, and the port owner rule.

20 files in `tools/nx` (about 5,200 lines in all) name these files, among them `runtime-areas.mjs`, `device-owners.mjs`,
`foundations.mjs` and `test-subset.mjs`.

## 3. Why folder placement cannot select today

We replayed the same 13 PRs with the rule "a change selects the device tests in its folder or above". It gave 942 to 1,209 runs
[D]. That is worse than today.

The cause is the layout. `runtime/core` is laid out by kind (`src/rs/src`, `abi`, `sdk`, `build`), not by concept. So most tests
can only sit at `runtime/core`, and every change under it selects all of them. The area table in `runtime-areas.json` is the concept map
that the folders lack.

Two hard cases [D]:

- 46 device tests load modules from several unrelated folders.
- 39 tests would lose their own service or module owner if we placed them by area.

## 4. Steps

| Step | Status |
| --- | --- |
| 1. Folder selection | Done in this change |
| 2. Shorter basic checks | Open |
| 3. `runtime/core` by feature | Open |
| 4. Records into the test files | Open |

**1. Folder selection.** A changed file picks the device tests of its folder ([testing](../TESTING.md) "Device test selection by ownership").
The code that picked by lists, imports, port users, harness groups, Nx reach and the runtime-abi class is deleted. `runtime/core` still
picks by area (`runtime-areas.json`). A change to a service does not run the device tests of the modules that use it:
`mise run test:integration` is a step before a merge.

**2. Shorter basic checks.** Cut `gate-device-check-basic` to one device run per firmware seam. A removed run names its replacement. The harness
check targets in `gate-device-check-basic` and `harnessGroups` in `config/gate.json` now only give cache-key inputs; remove them with this step.

**3. `runtime/core` by feature, reload last.** Lay the core out by feature, one pure move per area (moved-lines check and ledger), with its
device tests in the feature's `tests/`. Then delete the area from `runtime-areas.json`. Order: storage, transfer, settings, UI text pages,
diagnostics, and reload last. The svc-rt area, package loading and the SDK interface wait for the extensible architecture plan.

**4. Records into the test files.** A device test declares what it loads in the test file. Then the `runtimeAcceptance` records,
`runtime-areas.json` and `hostProven` go.

## 5. Already done on the way

Pilot of the folder rule for host tests, 28 December 2026: the DIGIKIT menu's host tests sit in `runtime/apps/digikit-menu/tests/host` ([testing](../TESTING.md)
"Test names and locations"). Open: a new test crate still needs a
`HERMETIC` entry in `tools/nx/cargo.mjs`.

Merged 22 December 2026 (checked with `gh pr view`); interim, folder selection (step 1) replaced them:

- #1394: host-proven cuts every route.
- #1395: UI paths are host-proven.
- #1397: Cargo additions select nothing.
- #1404: re-prove by selection.

From the 18 December draft, landed on main:

- Debug setup commands: `SETUP` and `setMachine`/`setFilter` (`packages/dk-session/src/setup.ts`), used by the waits (aa439ec65d).
- SDK surfaces: generated files and headers per surface, `sdk/include/dk/<surface>/gen` (#1317). The selection mapping per surface is
  [sdk-surface-selection](sdk-surface-selection.md), its own plan.
- Patchkit split: host-only commands moved to `packages/patchkit-tools` (#1402). `patchkit/src/main.rs` is still 1,434 lines.
- `fx-live.ts` taken out of the card cache key (the one over-wide helper); `tests/fixtures/modules` holds 83 fixture modules.

## 6. Not doing

- **Selection by build keys alone.** We replayed it: 245 to 256 runs, against 34 to 106 today on PRs that change the runtime. The shared
  runtime image is in every key.
- **Per-test runtime reachability keys.** Medium confidence, because function pointers hide the calls. We revisit them only if step 2
  stalls.
- **Split the test helpers into `test-ui`, `test-setup`, `test-card`, `test-evidence`, `test-cli` projects, and split the three device
  TOMLs into folders** (18 December steps 1 and 2). Both measured no change in selection [D, 18 December]: 170 device runs before and
  after, because selection follows each file's import closure and #1296 already selects by device-file table. The branches
  `refactor/split-test-helpers` and `refactor/split-device-files` keep the work; `harnessGroups` (5 groups in `config/gate.json`) goes with
  step 4 instead. The panel-key lint (`no-panel-keys-outside-ui`) was never written and is not wanted without the helper split.
- **Splitting `emulator/boot/src/runtime.rs` (7,593 lines)**: the same project, so no change in reach. It is the emulator's file-size
  work, not selection, and stays outside this plan.

## 7. Relation to other plans

Read in full on 23 December:

- [test-selection-by-reads](test-selection-by-reads.md): this plan supersedes the selection half of its P2 (recorded read sets) and the
  bullet "Selection = recorded read sets" of its section 6, as the way to retire `runtime-areas.json`, the hub rule and the hand-kept
  read tables. It does not supersede the rest of P2: the read audit as `fail` for undeclared fixtures and modules, and the cost guard
  replacing the fixed 25, stay there. P0 (selection record), P1 (bytes per device), the keys of section 6 and P3 stay. Step 1b here
  (declared needs) is the declaration that P2 says a test still keeps.
- [test-impact-analysis](test-impact-analysis.md): not superseded. Its coverage-map narrowing of re-proofs stays. Its rule "an unmapped
  file selects wide" is unchanged; fewer files are unmapped as areas move to folders.
- [test-architecture](test-architecture.md): this plan supersedes T1e (service-scoped selection: the `tags` of `runtimeAcceptance`, the
  `S:` and `A:` tags, `owners.toml`, `patchkit:runtime-owners`), and the tagging half of T1d ("tag each device test by the layer or
  service it exercises"). T1d's moves of checks to host and `--dsp zero` rigs stay, and this plan's step 3 is their continuation. T2
  (the pyramid) and the levels stay.
- [common module suite](common-module-suite.md) cites "section 3 and step 6" of this file. Those sections are gone; its contract tests remain open work. Its link is updated in the same PR.

## 8. Open questions for Em

1. May we name the hand-named targets (checks, builds, special runs) so that the name carries the level, as with suffixes?
2. Should the basic device check (17 runs, in 11 of the 13 PRs) sit at the runtime root folder and run only for runtime changes?
3. May a content module's own device test press panel keys when its page is what it proves? We propose yes, in that module's own test
   only (from the old draft).
4. Do we accept deleting content-module tests that re-prove a common feature, once a contract test proves it? Each deletion names its
   replacement (from the old draft, step 3).

## 9. What testing.md changes when each step lands

Each step's PR edits [testing](../TESTING.md) in the same change ("plans always current"): step 2 "Basic device check" and "Foundations",
step 3 "Runtime areas" and "Test names and locations", step 4 "Writing a test", "Module-owned tests" and the cache key sections.
