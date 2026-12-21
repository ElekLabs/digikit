# Test structure conventions: layout is the selection policy

Status: draft for Em's review (2026-12-18), uncommitted. Owner: to be named.
Related: [test:fanout](../TESTING.md) (PR #1302), [sdk-surface-selection](sdk-surface-selection.md) (draft, lane `sdk-surface`),
[one-to-one declarations](one-to-one-declarations.md) (step 8b, inventory M1 to M7, #1292), [testing](../TESTING.md) "Test levels",
"Foundations", "Runtime areas", [layout](../LAYOUT.md), AGENTS.md "Development and analysis" (one file per concept, tests beside code).
Pending, referenced but not written: the debug setup commands plus a recipe-built fixture card (setup-indirection finding); the lockfile
per-project keys (lane `lock-slice`).

Marks: **[D]** measured or read once here, **[E]** estimated (the method is given), **needs research: X** where a step cannot be
made concrete yet. Fan-out is `reachedTasks` of `mise run test:fanout`: 169 device runs is "everything".

## 1. The principle

Nx selects by project structure: a file reaches the tasks of its project and of every project that depends on it. So the layout is the
selection policy. Today the widest files sit in projects that are too large to be honest about what they own, and the repository then
grows rules (areas, groups, foundations, `runtime-areas.json` with 517 lines, `port-entries`, the `FAN_OUT_LIMIT` guard) that approximate
the structure the folders do not have. The fix runs the other way: smaller projects with one concept each, a name pattern that says what a
test proves, and a rule that follows from both. No new selection rules; some existing ones retire.

The rule that falls out, stated once: **a change runs the unit, contract and own device tests of the project it is in; the device tests of
the projects that depend on it run only when its contract changed** (a contract is a `*.contract.test.ts` / `contract.rs` / `test_*_contract.py`
the project owns, or a declaration file it publishes).

## 2. Conventions

### a) One concept per folder, one inferred project per folder, tests beside code

Today [D]:

- `packages/patchkit` is one crate with 7149 lines of top-level src. `main.rs` (1549 lines, one `run` match of about 50 commands from line
  294) and `lib.rs` (101 lines, 8 `pub mod`) reach 169 runs; churn 157 and 64 commits in 90 days. Packs run only `pack`/`build`/`dkmod`/
  `objects`; `flash`, `size`, `coverage`, `storedump`, `svccheck`, `records`, `wire`, `workbench` are developer tools that no device run reads.
- `packages/emulator/boot/src/runtime.rs` is 7461 lines (struct `Emulator` plus two `impl Emulator` blocks at lines 572 and 4997, the
  USB DTD and peer-audio helpers at lines 94 to 280, `IntroFrameTracker` at line 4844). 169 runs; churn 106 in 90 days.
- `tests/regression` is one Nx project with 111 non-test files in `runtime/` (fx session, panel waits, card builders, project menus,
  transfer CLI, glyph, coverage ...). Any edit of any file reaches the 169 runs through the project; the `harnessGroups` and the
  foundation rule exist to cut it back.
- `services/machines/src/machines.rs` (546 lines, 37 commits in 30 days, 78 executed and 169 Nx runs) holds the `Machines` provider, its
  `Ticker`, `Describe` and `ProcessorPart` impls and the three table names.

Target: a folder with a `project.json`-less inferred project (a `Cargo.toml`, `package.json` or `module.toml` marks it) per concept,
each with `tests/` or `*.test.*` beside it. Concretely the splits are the steps in section 5; the folder names are fixed there.

### b) Test types by file name

| Level | TypeScript | Rust | Python |
| --- | --- | --- | --- |
| unit | `*.test.ts` | `<file>/tests.rs` beside the code | `test_*.py` |
| contract (a seam, owned by the provider) | `*.contract.test.ts` | `tests/contract.rs` | `test_*_contract.py` |
| assembly / integration | `*.integration.test.ts` | `tests/assembly.rs` | n/a |
| device | `*.device.test.ts` (131 today, mostly beside their code) | n/a | n/a |

Seven `*.contract.test.ts` exist today [D]; the groups in `config/gate.json` name their contract files by hand. The convention makes the
suffix itself the registration: the device-target plugin (`tools/nx/plugins/device-targets.mjs`) derives, for a project, "unit and
contract tests are inputs of its dependents' `test` only through the contract", and a consumer's `*.device.test.ts` gets the provider's
`*.contract.test.ts` sources and declaration files as inputs, never the provider's implementation files. That replaces the hand-kept
`harnessGroups` records and `consumers` lists as each group is split off (steps 1 and 2). needs research: whether Nx can express "inputs of
the dependency's contract files only" with a named input over `**/*.contract.test.ts` plus the declaration glob, or the plugin must write it
(read `tools/nx/device-test-keys.mjs` `deviceInputs`).

### c) Helpers split by concept; panel key presses only under `ui/`

Today [D]: `tests/regression/runtime/` mixes setup (`card-builder.ts`, `fx-session.ts`, `fx-live.ts`, `fixtures.ts`), panel drivers
(`panel-waits.ts`, `fx-track-ui.ts`, `fx-pages-ui.ts`, `project-menus.ts`, `fx-kit-ui.ts`), signal checks and evidence (`fx-evidence.ts`)
and CLI drivers (`transfer-cli.ts`). 24 test or helper files press panel keys (`panelKey`, `panelTurn`, `.press(`, `.tap(`) and 14 use a panel
helper as setup (`pickSine`, `buildPanelProject`, `selectTrack`, `kitMenu`, `setAmount`) [D, grep]. `fx-live.ts` (60 lines) imports
`device-data.ts`, `fx-evidence.ts`, `fixtures.ts`, `lifetime-safety.ts` and the rig. **[C]** It did not reach 169 runs for living in the one
project: selection already follows each test file's import closure (a measurement, below). It reached all of them because
`packages/test-support/src/card/card-cache.ts` listed it among the card cache's `BUILDER_SOURCES`; the card it asks for is keyed by
its modules' hashes, the selection and the kind, so the file was no input of any card, and the entry is removed.

Target: small Nx projects under `packages/` (TypeScript, the existing `@digi/test-support` pattern):

- `@digi/test-setup`: boots a card with state (the fixture card of section 2f, the debug setup commands). No keys.
- `@digi/test-ui`: the only package that presses keys: `panel-waits`, `fx-track-ui`, `fx-pages-ui`, `project-menus`, `kit-ui`, `panel-ops`.
- `@digi/test-card`: card builders, card cache, card spec, `declared-artifacts` (today `tests/regression/runtime/card-*.ts` plus
  `packages/test-support/src/card`).
- `@digi/test-evidence`: `fx-evidence`, `lifetime-safety`, `dsp-state`, glyph and PCM checks (uses `packages/signal`).
- `@digi/test-cli`: `transfer-cli`, `files-api` drivers.

Guard (to add): an ast-grep rule `tools/lint/rules/no-panel-keys-outside-ui.yml` fails `panelKey`, `panelTurn`, `.press(`, `.tap(` and `input.turn`
outside the panel driver files and the `*.device.test.ts` of a UI feature (`runtime/platform/ui`, `modules/**/ui`). In the current
layout the driver files are `tests/regression/runtime/{panel-waits,panel-ops,fx-track-ui,fx-pages-ui,fx-kit-ui,fx-routing-ui,project-menus,
glyph-screen}.ts` and `tests/regression/runtime/flows/panel-keys.ts`, so the rule to add names these file names (a `ui` suffix or the `panel-`
prefix says the file drives the panel); `packages/test-ui/` replaces the list if step 1 is done. A test that needs a state
uses setup; it drives the panel only when the panel is what it proves. Depends on the pending setup commands: until they exist, a UI
driver may be imported from setup helpers as today (step 1 does not wait, step 3 does).

### d) Device data split into files by concern

Today [D]: `devices/digitakt-ii.toml` (833 lines), `digitone-ii.toml` (783), `syntakt.toml` (742): about 30 tables each (`modules`,
`card`, `input`, `ui`, `panel`, `midi`, `chain`, `adapter`, `storage`, `screen`, `rows`, `protect`, `patch_sets`, `limits`, `fx`,
`emulator`, `capabilities`, `board`, `acceptance` ...). Churn 140, 127 and 99 commits in 90 days; 169 runs each. The `patch_sets` table is
already selected by digest (`tools/nx/device-tables.mjs`); every other table is "wide". Companion files `*-keys.toml`, `*-leds.toml` exist.
36 files read `devices/*.toml` directly [D, grep]; the readers are `packages/devices/src/{node,parse}.ts`, the Rust `dkports`/device-profile
loaders and `tools/nx/*`.

Target: `devices/<device>/` with `device.toml` (identity, board, capabilities), `ui.toml` (`ui`, `panel`, `screen`, `input`), `keys.toml`,
`leds.toml`, `limits.toml` (`limits`, `storage`, `modules`, `rows`, `protect`), `patches.toml` (`patch_sets`), `card.toml`, `emulator.toml`,
`acceptance.toml`. The loader (`packages/devices/src/node.ts`, one per language) merges the folder; every reader goes through it, which
the #1296 reader scan already enforces. A file is a named input of the projects that read its concern; the digest-by-table machinery of
`device-tables.mjs` retires once the folder is the unit. needs research: the table-to-consumer list (which tests read `ui` vs `limits`)
is the same list `device-tables.mjs` implies; produce it with `tools/nx/check-port-readers.mjs` before choosing file boundaries.

### e) Generated files beside their surface

Sketched in [sdk-surface-selection](sdk-surface-selection.md) section 2: `sdk/<surface>/gen/` next to `sdk/<surface>/decl.toml` and the
surface's hand-written headers; `sdk/shared/gen/` for what serves none. 472 over-coupled files, 257491 weight [D]: this is the whole class.
This plan adopts that design unchanged and adds only its order (step 4).

### f) Fixtures, not content modules, in tests

Today: `tests/fixtures/modules/*` exists (about 40 directories: `dyn-fx-gain*`, `files-proof`, `dsp-stereo-proof`, `entry-demo`), but the
device tests under `modules/**/tests` and the shared helpers still boot real content modules (`modules/machine/digikit/shot` has 12 device
tests). A change to a content module then reaches the tests of the helpers that use it.
Target: a test of a common feature (section 3) uses a fixture module that exercises only the surface under test; a content module's own
device tests assert only what that module's own render, params and pages do, on a card built from the fixture recipe, and depend on surfaces
and contracts, never on the internals of the common feature. The recipe-built fixture card is the pending piece (setup-indirection finding):
until it exists, new tests use `tests/fixtures/modules/<name>` and the existing `card-spec`.

## 3. Common functionality proven once, in isolation

Taken from the central-and-hot (41 files, weight 45134) and over-coupled (472) lists of the report [D]. "Isolated proof" is where the
feature is proved; content modules' device tests then do not need to re-prove it.

| Common feature | Where it fans out today | Isolated proof (exists / to add) | Gap |
| --- | --- | --- | --- |
| machines host (assign, steps, params, pages) | `services/machines/src/machines.rs` (78 executed, 169 Nx), `assign.rs`, `steps.rs`, `build/collection.rs` | exists: `services/machines/tests/{rows,voice,device}` (6 device tests), unit tests; add `tests/fixtures/modules/machine-minimal` (one machine, one page, one param) | M5 (every export and import at the declared version) |
| service lifecycle (attach, detach, reload, carry, can_stop) | `runtime/core/svc-rt/src/service.rs`, `runtime/core/abi/src/lib.rs` | exists: `runtime/core/tests/reload` (3), assembly tests; add a lifecycle fixture service in `tests/fixtures/services/lifecycle` with all hooks | M3 (call phases), M4 (refusals) |
| the loader (module load, relocation, `[uses]` check) | `runtime/core/**` (area `module-load`), `packages/patchkit` | exists: `dyn-*` fixture modules (about 15), `core/runtime:test-assembly` | M5, M6 (limits) |
| UI view pool and page stack | `runtime/platform/ui`, `sdk/include/dk/ui`, `tests/regression/runtime/fx-*-ui.ts` | exists: `runtime/platform/ui/tests/ui-demo` (2), `design-stories*` fixtures; add `fixtures/modules/ui-pages` that pushes, pops and overlays | M3; UI surface suite in the design-system session |
| sample loading | `services/samples`, `modules/machine/digikit/shot` (12 tests) | exists: `services/samples/tests/device` (2), `sample-pool-dn2`, `files-proof`, `dsp-facts`; add one pool fixture (sine, one-shot, loop) the shot tests no longer need | contract for the pool table; needs research: which shot tests assert the pool rather than the shot |
| FX routing, send, pages | `services/fx` (27522 weight; 5+5+2 device tests) | exists: fx-track-ui and fx-pages-ui contracts, `dyn-fx-gain*` fixtures | fx surface contract (see sdk-surface step 5) |
| log kinds, boot report, ABI tables | `runtime/core/sdk/src/gen_abi.rs`, `gen_proto.rs` | #1295 deterministic generator | M1, M2 |
| device data (limits, ui tables) | the three device TOMLs | per concern after 2d | none after the split; contract is the file schema (the loader's own tests) |

The machine and fx rows are broken out in [common module suite](common-module-suite.md): a coverage matrix per kind, the split rule between
the common suite and a module's own tests, and the steps (they feed step 6 below).

A content module's `*.device.test.ts` imports the surface's headers and the fixtures it needs; it does not import `fx-live`, the machines
internals or the card builder directly. The rule is checked the way the layer rule is: `tools/lint/rules/no-internals-from-modules.yml`
(an ast-grep import ban from `modules/**/tests` into `packages/test-card` internals), alongside `mise run check:layers`.

## Measured outcomes (2026-12-18)

What narrowed selection [D]:

| Change | Before | After |
| --- | --- | --- |
| #1296 selection per device-file table | 105 runs for a device-data edit | 17 |
| #1309 lockfile slices | 19 + 240 for an app-only crate | 0 |
| `fx-live.ts` removed from the card cache key (`mise run test:fanout`) | 170 runs | 2 |
| `setMachine` instead of `pickSine` as test setup (pending #1306) | panel keys in setup | state set directly |
| SDK surfaces | layout byte-identical; the selection mapping is next | not yet measured |

What did not [D]: the helper split (step 1) and the device-file split (step 2) changed no selection: 170 runs before and after, median 13
for the helpers. Selection already follows each file's import closure and the per-table digest, so a file move alone does not narrow it; a
narrowing came each time from a key or an input that was too wide, found by `test:fanout`.

## 4. Steps (each is one PR)

Fan-out numbers: **before** from the report [D]; **after** estimated [E] by recounting reached tasks over the new project graph with
`mise run test:fanout` on the branch (the PR must print it, see section 5). Hours are for one agent with host proof; days include the
device proof.

### Step 1: split the test helpers (deferred: measured no selection change)

Deferred. Measured on the branch `refactor/split-test-helpers` (lane `split-helpers`): 170 device runs before and after, median 13 both
[D]. Selection already follows each test file's import closure, so a helper that moves reaches the same device runs. The branch keeps the work
for when the helpers are next reworked. The one over-selection of the helper area, `fx-live.ts` through the card cache key, is fixed
by the key (see 2c), not by a split. What follows is the plan as it stood and is not an open step.

- Moves: `tests/regression/runtime/{panel-waits,panel-ops,fx-track-ui,fx-pages-ui,fx-kit-ui,fx-routing-ui,project-menus,glyph-screen}.ts`
  and their `*.contract.test.ts` to `packages/test-ui/src/`; `{card-builder,card-cache,card-record,card-rig-api,card-rig,card-spec,
  card-store,card-symbols,declared-artifacts,fixtures}.ts` to `packages/test-card/src/`; `{fx-evidence,lifetime-safety,dsp-state,
  guest-access,guest-mailbox}.ts` to `packages/test-evidence/src/`; `{transfer-cli,files-api}.ts` to `packages/test-cli/src/`;
  `{fx-live,fx-session,fx-route-live,fx-service-drop,fx-boot-inspection}.ts` and the setup helpers to `packages/test-setup/src/`.
  The device tests (`*.device.test.ts`) stay where they are; only their import paths change (`./fx-live.ts` becomes `@digi/test-setup`).
- Tests move with their code: each `*.contract.test.ts` goes with its helper; `config/gate.json` `harnessGroups` records for `fx-track-ui`,
  `fx-pages-ui`, `project-menus`, `transfer-cli` get the new paths, then retire when step 6 lands.
- Fixture: none new. `@digi/test-ui` host contracts keep `tests/regression/host/panel-rig.ts` and `FakeDaemon` (it moves to `test-ui`).
- Fan-out **[C]**: the earlier estimate (every helper in the project reaches 169, median 169 falling to about 20) is disproved: the
  split measured 170 runs before and after, median 13 both. Only `fx-live.ts` was wide, through the card cache key, now fixed.
- Proof: static. `node tools/nx/moved-lines.mjs --strict`, `mise run test:ledger` before and after then `--diff`, `check:layers`,
  `workspace:device-keys`. No device run; the harness canary (`harness-device-check`, 4 runs) once at the end because test code moved.
- Size: 2 days (about 120 files touched by import path; mechanical, scripted).
- Depends on: nothing pending. The no-panel-keys guard (2c) is added here only for new code (existing violations in a baseline file),
  and tightens in step 3.

### Step 2: split the device TOMLs into `devices/<device>/` files by concern (deferred: measured no selection change)

Deferred. Measured: every new file still reached 170 runs, because #1296's per-table selection already narrows device-data edits
(105 to 17) [D]. The branch `refactor/split-device-files` (lane `split-devices`) keeps the work. What follows is the plan as it stood.

- Moves: `devices/digitakt-ii.toml` to `devices/digitakt-ii/{device,ui,limits,patches,card,emulator,acceptance}.toml`, with the existing
  `-keys.toml` and `-leds.toml` becoming `keys.toml` and `leds.toml`; same for `digitone-ii` and `syntakt`. Table to file as in 2d. Update
  the loaders only: `packages/devices/src/{node,parse,vite}.ts`, the Rust device-profile loader and `dkports`, `tools/nx/device-tables.mjs`,
  `device-test-keys.mjs` (`devices/*/**/*.toml` already matches), `check-port-readers.mjs`. The loader merges the folder and fails on a
  missing or duplicate table.
- Tests: loader unit tests (`packages/devices/tests`): one case per table reaching its file, one duplicate and one missing table. No
  tests of file layout itself.
- Fixture: `devices/fixture/` (a minimal device with each table), used by the loader tests and `tools/nx/tests`.
- Fan-out: 169 each for the three files [D]. After [E]: an edit of `patches.toml` selects the patch-set users (digest rule exists), of
  `ui.toml` the UI view tests (about 30 of 169), of `limits.toml` the load and storage tests (about 25), of `keys.toml` the input tests
  (about 15); method: count the files per table that `device-tables.mjs` already distinguishes. needs research: the exact table to test
  lists; run `check-port-readers.mjs --by-table` (to add, 1 hour) before fixing file boundaries.
- Proof: a pure data move with an identical merged profile: compare `profileDigest` of the old file and the new folder's merge for all
  three devices (a one-off script in the PR, not a committed test); `workspace:device-keys`; `test:plans` replay and diff. The device
  data rule in testing ("Shared device data") needs device runs only when a table changes value: none here. One basic device check on
  the three devices at the end to prove the loaders: [E] 17 runs, about 40 minutes.
- Size: 2 days (loaders in two languages, 36 reader files checked).
- Depends on: nothing. #1296's reader scan may retire afterwards.

### Step 3: panel keys only under `test-ui/`; setup commands replace panel setup

- Moves: the 14 files that use a panel helper as setup (`pickSine`, `buildPanelProject`, `selectTrack`, `kitMenu`, `setAmount`) switch to
  `@digi/test-setup` verbs that talk to the debug setup commands and the recipe-built fixture card. The guard becomes strict.
- Fixture: `tests/fixtures/cards/<recipe>.toml` per setup state (sine pad on track 1, FX routed, project saved); built by the card builder.
- Fan-out [E]: each of these 14 tests drops its dependence on `fx-*-ui.ts` and `project-menus.ts`, so those four groups stop being
  imported by non-UI tests; group device checks (5 groups, 23 runs) shrink to the tests that prove the panel.
- Proof: device. Each converted test is a real device test: `modules/machine/digikit/shot/tests/*.device.test.ts`,
  `services/fx/tests/{send,pages}`, `services/project/tests`, `runtime/core/tests/reload` on dt2 and dn2 (named per PR by `mise run
  test:plan`); about 40 minutes. A test converted must not change what it asserts.
- Size: needs research: the setup-commands PR is pending, size it when it exists; the conversion itself is about 1 hour per test file
  (14 files, 2 days).
- Depends on: **pending** debug setup commands and fixture card.

### Step 4: SDK surfaces and generated files beside their surface

- Moves: as in sdk-surface-selection section 2: `sdk/include/dk/gen/imports/<provider>.h` to `sdk/<surface>/gen/imports.h`;
  `runtime/core/sdk/src/gen_sdk/api/<provider>.rs` and `gen_abi.rs` surface parts to `sdk/<surface>/gen/imports.rs`;
  `packages/dk-session/src/gen_proto/*.ts` per surface to `sdk/<surface>/gen/`. Surfaces named by `sdk/decl/imports/<provider>.toml`:
  machines, fx, project, shortcuts, sequencer, ui, input, usb_bulk, sdhc_large, plus `sdk/shared/gen/`. Generators change destinations only.
- Fixture: M5, one fixture module per surface that imports everything of that surface, `tests/fixtures/modules/surface-<name>`.
- Tests: each surface's suite and M1, M5, M6 (contract inventory) move into `sdk/<surface>/tests/`.
- Fan-out: 472 over-coupled files, 169 each [D]. [E]: a gen file of a surface selects that surface's suite and its consumers' device runs
  (about 10 to 25 of 169; the `[uses]` readers per surface); `sdk/shared/gen` stays 169 until pinned.
- Proof: static for the move (moved-lines, ledger, `check:layers`, `objects-check` since objects keep their hashes), then the basic device
  check once. Selection narrowing (class table row per surface) is the sdk-surface design's step and its device proof (about 3 targets
  per surface).
- Size: 3 days for the move plus 4 days for the `[uses] surfaces` field and class-table rows, per the sdk-surface draft. needs research:
  the draft's own estimate; this plan takes its design as given.
- Depends on: **pending** sdk-surface review (Em), M1 to M7.

### Step 5: split patchkit and the emulator by concept

- patchkit: `packages/patchkit-pack/` (lib modules and commands `pack`, `build`, `dkmod`, `objects`, `dko`, `lines`, `cf-link`, `sharc`,
  `syspkg`, `services`, `catalog-check`, `inspect`, `verify`, `preflight`; what packs and builds call) and `packages/patchkit-tools/`
  (`flash_cli`, `size_cli`, `storedump`, `svccheck`, `coverage_cli`, `records_cli`, `record_rules`, `wire_cli`, `workbench_cli`, `isa-scan`,
  `reference`, `explain`, `gen`, `list`, `port`). `main.rs` becomes two small dispatchers; `run` splits into one file per command
  (`commands/<name>.rs`). Both binaries are built into `dist/patchkit/`; the pack tasks depend on `patchkit-pack:cli` only. needs
  research: which of the 25 hidden commands in `main.rs` (lines 394 to 790) packs and the Python tools call; derive from
  `grep -r 'patchkit' tools runtime services modules`.
- emulator: `packages/emulator/boot/src/runtime.rs` splits by behaviour into `runtime/` (existing `call.rs`): `usb_dtd.rs` (lines 94 to 280),
  `peer_capture.rs`, `intro_frames.rs` (`IntroFrameTracker`), `emulator/{new,step,snapshot,regs}.rs` for the `impl Emulator` blocks. A pure
  move; no symbol changes owner. Then `emulator/boot` stays one project with files of about 400 lines.
- Tests: patchkit unit tests follow their module (`<file>/tests.rs`); the pack integration tests stay with `patchkit-pack`.
- Fixture: `tests/fixtures/modules/dyn-demo` as the pack smoke input (exists).
- Fan-out: `patchkit/src/main.rs` 169 (churn 157), `lib.rs` 169, `svccheck.rs` 169 [D]. [E]: a tool-only edit (`flash_cli`, `size_cli`,
  `svccheck`, `coverage_cli`) reaches its own tests and no device runs (0 of 169); an edit of `patchkit-pack` still reaches 169 as it is
  the build of every module, but that is 40 percent of the churn (commands: pack side about 600 of 1549 lines). The emulator split alone
  does not change reach (same project); it is a precondition to separating `emulator-usb` from `emulator-cpu` (needs research: whether
  `runtime.rs` pieces have no shared state, 1 day of reading).
- Proof: static (moved-lines strict, ledger, `cargo check`), no device runs where code only moves. The two patchkit binaries are proved by
  `catalog-check` and `pk_modcheck`. If the emulator split touches a loop, `DIGI_TRACE` before and after with `trace_compare.mjs` on the
  smoke target.
- Size: patchkit 2 days; emulator runtime.rs 3 days.
- Depends on: nothing pending.

### Step 6: common-feature fixtures and contracts; retire the group records

- Add the fixtures of section 3 (`machine-minimal`, `lifecycle` service, `ui-pages`, sample pool) and the contract gaps M1 to M7 in the
  order of the inventory (M1, M7, M6 first: each at most 1 day); each device test of a content module that re-proves a common feature
  is deleted or reduced to its own assertion (a test removal needs a named equivalent, never a skip).
- Retire `harnessGroups` records whose helpers are projects now (step 1); retire `runtime-areas.json` entries whose area equals a folder.
- Fan-out [E]: `services/machines/src/machines.rs` 169 to about 30 (its own tests plus consumers on a contract change); `svc-rt/service.rs`
  169 to about 20.
- Proof: device, but only the removed-test replacement: each new fixture test runs on dt2 and dn2 once, then the change gate. Time:
  about 30 minutes per fixture.
- Size: 8 to 10 days spread over the surfaces.
- Depends on: step 4 (surface folders) and M1 to M7 (#1292).

Not planned: Cargo.lock, pnpm-lock and the root `Cargo.toml` (rows 4, 7, 8). They go through lane `lock-slice` (per-project keys): this plan
leaves them to it and measures the result.

## 5. Measured success

After every step run `mise run test:fanout` and paste the diff of the top-30 table and the class totals into the PR. Order and target
([E], to be corrected by the first measurement):

| After step | Top-30 sum of Nx x churn (today 314000, summed from the report) | Over-coupled files | Files at 169 runs |
| --- | --- | --- | --- |
| 1 helpers (deferred, no change measured) | unchanged | 472 | 0 |
| 2 device TOMLs | below 190000 | 472 | -3 |
| 4 SDK surfaces | below 130000 | below 60 | -about 400 |
| 5 patchkit and emulator | below 90000 | below 60 | -3 |
| 6 fixtures, contracts | below 60000 | below 30 | -central-hot files |

Final: the top-30 file ranks list files that are legitimately wide (the lockfile, `sdk/shared/gen`, the runtime image) and no hand-written
code file. Success also means the rules retire: `harnessGroups` empty, `runtime-areas.json` below 200 lines, `FAN_OUT_LIMIT` unused.

## 6. Open questions for Em

1. Package names (`@digi/test-ui`, `test-setup`, `test-card`, `test-evidence`, `test-cli`) and their location (`packages/` or
   `tests/support/`): which do you prefer?
2. Step order: helpers first (pure move, no pending dependency) versus device TOMLs first (highest churn x fan-out: 140, 127, 99 commits).
   The plan puts helpers first for safety; swap if you want the churn win earlier.
3. Device TOML file set (2d): `device`, `ui`, `limits`, `patches`, `card`, `emulator`, `acceptance`, plus keys and leds: agreed, or fewer files?
4. Patchkit split: two crates (`pack` and `tools`) or one crate with two binaries and separate Nx projects over folders? The second
   keeps one Cargo package but needs a project per folder (Cargo features); the first is cleaner.
5. May a content module's device test ever press panel keys (a UI machine proves its own page)? The plan allows it in that module's own
   test only; stricter would move even those to `test-ui` verbs.
6. Do we accept deleting content-module tests that re-prove common features once the fixture proofs exist (step 6)? Each deletion would
   name its replacement.
7. Should step 3 wait for the setup commands, or start with the fixture-card recipe alone (no new debug commands)?
