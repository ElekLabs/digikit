# Service shape migration: the overall plan

**Status: parked (Em, 2026-12-16) until an independent review; do not start any step.** Em had agreed W0 and W1 before parking; that approval is on hold with the rest. Nothing is built. The questions for the review are in [section 11](#11-independent-review). This is the single entry point for the restructure of the digikit services: it holds the order, the steps, the proof, the tests and the status. Marks: **[read]** read in the tree or a named document, **[est]** an estimate, **[inferred]** concluded from what was read, **[open]** undecided or unmeasured, **[G4]** to be measured by the tooling step G4 and filled in.

## Documents

| Document | What it holds | Use it for |
| --- | --- | --- |
| this file | order, steps, proof classes, test strategy, gates, status | what to do next; the brief of each step |
| [domain-model.md](../design/domain-model.md) | the why: problems, layers, parts of a service, moves (Part C), test strategy (Part D), decisions (Part E) | the reason for a move; decision numbers |
| [service-shape.md](../design/service-shape.md) | the target shape (normative): crate layout, facets and seams R1 to R6, enforcement E1 to E6, framework (`FirmwareIdAllocator`, `UndoLog`), the LFO example, patterns | what a finished service looks like |
| [fx-host-model.md](../design/fx-host-model.md) | the fx sub-plan: facets, roles, kinds, turn, steps 0 to 5 | steps FH0, FH1, F5, F6 |
| [signal-chain-model.md](signal-chain-model.md) | `dkchain`: routes and placement, P2 to P5 | step F5 (P3 and P4) |
| [sequencer-change.md](sequencer-change.md) | sequencer and mantra changes; 12.10 bake needs the service-surface rule | steps SQ1 and the project binding (B2) |
| [shortcuts.md](shortcuts.md) | shortcuts actions and bindings (8.8b) | step SH1 |
| [TESTING.md](../TESTING.md) | levels, rules, ledger, moved-lines, contracts, coverage map, abi classes | every proof below |
| [PATCHING.md](../PATCHING.md) | `patchkit objdiff` (lines 92 to 115) | the P0 proof |

`docs/design/device-facets.md` was retired into service-shape section 2; its rules live there. [domain-model.md](../design/domain-model.md) Part C and [fx-host-model.md](../design/fx-host-model.md) section 9 keep their own step lists as the reasoning and defer to this plan for **order and status**.

## 1. Summary

| | |
| --- | --- |
| Goal | Every service has the shape of service-shape section 1; the shared rules (`FirmwareIdAllocator`, `UndoLog`, `Origin`/`Slot`) exist once; device specifics sit behind facets; the tests reach behaviour through owners and contracts |
| Waves | W0 foundations, W1 LFO pilot (stop for Em: PI1), W2 machines M-A (stop for Em: MC1), then the rest of W2 in parallel lanes, W3 visible behaviour changes |
| Steps | 43 (W0 13, W1 7, W2 21 with the stop MC1, W3 2) |
| PRs | 12, plus up to 2 standalone W3 PRs if Em's yes comes late |
| Size | step sizes S, M, L (section 5); no day figures: agents do the work and the clock is set by the gates, the device and Em's reviews |
| What sets the pace | 12 full first gates (documented runs took 41 and 101 minutes; real minutes come from G4 and `--explain`); 10 device proofs; Em's review points: after W0, after the pilot PI1, after M-A (the machines checkpoint MC1), per later W2 service PR, each W3 behaviour change |
| Calibrated at PI1 and MC1 | the pilot records the actual agent working time per step; the machines sizes are converted to time then; MC1 repeats the measurement on the largest service and corrects the sizes of fx and samples |
| Device proofs | 10 (one per PR that can change what the firmware shows), plus up to 2; each is the one TIA-narrowed command printed by `mise run test:changed` on the final head; minutes [G4] from `--explain` |
| Full first gates | 12, one per PR; every one refreshes the coverage map |
| Net tests | repo total falls or holds: about 855 service tests today, budget about 837 at the end; the ledger diff is the proof |

```text
W0 foundations      W0-A tooling+baselines (M) -> W0-B rules and recorded results (M) || W0-C direct memory reads (M)
                         |                              |
W1 LFO pilot        W1 (L, creates the shared crate with lfo as its first user), based on W0-B head; the pilot measures minutes per proof class
                         |
                    STOP for Em: PI1 (the pilot's measured costs)
                         |
W2 machines first   M-A (M1 to M4)
                         |
                    STOP for Em: MC1 (machines checkpoint)
                         |
W2 lanes (parallel)  machines: M-B -> M-C     fx: F-A -> F-B -> F-C     samples: S-A (S2 after M-B's measurement)     conform: C-A
                         |
W3 behaviour        B1 fx send refusal, B2 project ID-binding warning: each needs Em's yes, folds into the nearest open PR
```

**Key to the names in this plan.**

- **Step IDs.** G: tooling; X: the shared crate; T0, LR, PC1: template, lint rules, provider contract; MR1: direct memory reads; L: lfo; M: machines; FAC1: machine facets; F and FH: fx and fx host; S: samples; SQ1, SH1, PJ1, TC: sequencer, shortcuts, project and the template fit; B: visible behaviour changes; PI1 and MC1: the two stops for Em. PR names W0-A to W0-C, W1, M-A to M-C, F-A to F-C, S-A, C-A group the steps.
- **Proof classes.** P0: a pure move, shown by `moved-lines` and `objdiff`. P1: host tests (unit, contract, assembly). P2: the same behaviour on a device, shown by a `DIGI_TRACE` before and after. P3: what only the firmware shows, one device run.
- **Words.** PRs merge through GitHub's merge queue (`gh pr merge N --merge --auto`) after the device gate, the overlap check and Em's OK ([merge workflow](merge-workflow.md), [testing](../TESTING.md#re-proving-after-main-moves)); no session orders merges by hand. A characterisation test records what today's code does. An advance is a set of tests added early and paid back by deletions in later steps. Direct memory reads are tests and tools that decode a service's private table from raw memory (for example `DKRT_ASSIGN`) instead of asking the service, so a layout change breaks them without warning in the service's code. The other terms are in the Names table of [service-shape.md](../design/service-shape.md).

## 2. Goal, scope, non-goals, payoff and confidence

**Goal.** Move seven services (`machines`, `fx`, `lfo`, `samples`, `sequencer`, `shortcuts`, `project`) to the shape of service-shape sections 1 to 8, at the lowest proof and test cost, without changing what a user hears or sees except the two behaviour changes of W3 and the failure-path changes listed in 5.3.

**Inputs.** [domain-model.md](../design/domain-model.md) Parts C to E (move IDs, decisions 1 to 26); [service-shape.md](../design/service-shape.md) sections 1 to 11; [fx-host-model.md](../design/fx-host-model.md); [TESTING.md](../TESTING.md); two fact notes of 2026-12-16, a proof-tooling note and a test inventory of the services (about 850 tests by level and service, the `_for_test` couplings, the static direct memory reads); Em's TIA decision of 2026-12-16.

**In scope.** The seven services; the shared crate; the template and service-check rules; the lint rules of decision 25; the tests and tools that read a service's memory directly; the tests of all of these.

**Non-goals.**

| Not in this plan | Where it goes |
| --- | --- |
| The extra LFO, `ModMatrix`, `Modulator` | its own plan (decision 16) |
| fx-host step 3 (draw through the value-labels formatter) and step 5 | the value-labels plan; fx-host step 5 waits on FH0's read |
| Facet step 5 (`ALL_DEVICES` from device data, the 53 test comparisons) and the device-data reader (decision 6) | a follow-up wave after W3 |
| The waveform component | the design-system session (service-shape 2.9) |
| Real FX on the Syntakt | after signal-chain P2 and a measured peer budget (fx-host decision 6) |
| Building the TIA selection step | the session that owns the test selection designs it the idiomatic-Nx way; this plan only uses it |
| A PCM change or a change in how a module sounds | goes to Em; none is planned |

**Payoff.** Silent failure paths end (silent range fallback, silent eviction, an ignored save result, a silent master downgrade, a missing anchor); the number-assignment rule exists once; a fourth device or a new module kind becomes data plus one impl; the proof of each later change is cheap because contracts sit at stable boundaries. **Confidence.** High for W0 and the pure moves; medium for W1 and W2 (the seams, measured against decision 13); medium-low for F6 and S2 (reads not done). **Recommendation.** Do W0, then the pilot W1, then **stop and review** the measured costs with Em before W2 starts (the pilot's exit, PI1). W0 and W1 decide whether the rest is worth its cost.

## 3. Strategy

### 3.1 Principles

| Principle | Why |
| --- | --- |
| **(a) Fix behaviour in tests before moving.** Contract and characterisation tests sit at the boundaries that do not change (provider contract, record kinds, static layouts, SDK calls); they survive the restructure unchanged | a test that survives proves the move; a test that must change is a signal |
| **(b) Proof classes.** Each change kind has the cheapest sufficient proof (3.2). Commits never mix classes; a PR's proof is the strongest class it contains | the device is asked only what the firmware shows; a pure move never costs a device run |
| **(c) Direct memory reads first.** Every reader of a service static goes through one reader, with a layout contract per directly read static, before anything moves | a changed static layout otherwise breaks three tools silently (`DKRT_ASSIGN` has readers in TS and Python) |
| **(d) Framework first, then a pilot, then lanes.** The shared crate and its contracts exist before the first service adopts them; LFO, the smallest and best-tested service, adopts everything once; machines (M-A) then shows the shape on the largest service; only then the other lanes run in parallel | the pilot finds the cost of the workflow while it is cheap |
| **(e) Fewer, larger PRs.** About one PR per service wave | each PR's first gate is full (Em's TIA decision); fewer PRs is fewer full gates |
| **(f) Stop rules.** Stop and report when: the size budget of decision 13 is exceeded; `patchkit objdiff` is not identical on a step meant as a move; a device test needs a change in a move step; a characterisation test records a bug as correct | a measured limit ends the step, not a debate |
| **(g) The inner loop is host-only** (3.4) | most iterations should cost seconds, not a boot |
| **(h) No piling on tests; simplify.** Every new contract or unit test replaces tests; tests made redundant by a contract are deleted; near-duplicates are merged; the net test count of each service falls or holds, and the ledger diff is the proof | contracts at stable boundaries are the reason many crate tests that reach into internals (`_for_test` accessors, statics) can go. Adding a contract and keeping the old tests would double the cost of every later change |

**Why LFO is the pilot, and what it does not prove.** LFO is the smallest service (about 1,100 neutral lines, against about 8,200 for machines and 4,400 for fx), its tests already appear to use stable interfaces [inferred in the inventory], it uses the registry, the ID allocator, the undo log and a firmware seam, and it has silent failures to fix. It does **not** prove: device facets (the sequencer's `TracksFacet` is the only built one), knob turns, page drawing, DSP voice rows, module calls through the core, or anything on the Syntakt. That gap is why a second stop (MC1) follows M-A, before the other lanes start: the pilot alone would give false confidence.

**Rule (h) per step.** The brief of every step carries three numbers, `added / deleted / net` (the column in 5.2), taken against the inventory baseline of the service. The step finishes with `mise run test:ledger -- --diff --map FILE`; the PR text quotes the net. A step whose net is above its budget says why, and the next step of the lane repays it. The shared crate's own tests (X1, X2 and X5, about 40) are an **advance**: the adopting PRs (L2, M2, M3) must delete at least as many. If work stops after the pilot, about 32 of the 40 loaned tests stay unpaid back (the pilot repays about 8). The goal is that the test count falls, not that it holds; each PR's ledger diff decides.

### 3.2 Proof classes

| Class | Proves | Commands | Device run | Used by |
| --- | --- | --- | --- | --- |
| **P0 static** | a pure move or rename: same code, same behaviour | `node tools/nx/moved-lines.mjs --strict` (a free-function-to-method rename fails `--strict`; the reviewer reads the residue); `patchkit objdiff OLD NEW` exit 0 `identical` (PATCHING.md 92 to 115; matches by demangled name without module path; `--erase TYPE` for a function that became generic over one type); the ledger | none | M1, L1, X4, and the move-only commits of F1 and S1 |
| **P1 host** | logic, rules, seams | `mise run test:changed` (unit, contract, host, lint, types, `check:layers`); the assembly tier `core/runtime:test-assembly` when a seam to another real artifact changes | none | every step with new owners |
| **P2 trace** | same behaviour, different bytes on a device path | `DIGI_TRACE=<dir>/` before and after on the named scenario set, then `node tools/devtools/trace_compare.mjs BEFORE AFTER`; the set is recorded once at G4 | one run per side, uncached | M2, M4, F2, L2 (device path touched) |
| **P3 device** | what only the firmware shows | the one command `mise run test:changed` prints as `device proof now` on the final head, narrowed by TIA and contracts (3.5); the minutes estimate goes to Em first (`--explain`) | one per PR | every PR except W0-A, W0-B |

F1 and S1 are not pure moves (F1 drops a duplicate table and breaks a cycle; S1 renames `Track` to `Entry`): they are P1 steps, and `objdiff` identical is required on the commits that only move. Pure Rust moves change object bytes (mangled names hold the module path, function order changes, panic locations embed file names; `panic=abort` in every service), so a byte compare of moved objects always fails (PATCHING.md 92 to 98). The proof of a move is therefore `objdiff` plus `moved-lines`, **not byte identity**; domain-model D2 says "byte-equal" and is amended by this plan. `objdiff` is not yet confirmed on `.dks` service objects (G1).

### 3.3 Stop rules

| Rule | Trigger | Action |
| --- | --- | --- |
| Size (decision 13) | a step above +256 B image or +64 B resident per device, or a service above +512 B image or any resident growth; a tick or turn step above 0.1 % ColdFire instructions per idle second | stop the step; report with the G2 table |
| Move not identical | `objdiff` differs on a step meant as a move | stop; split the move from the change |
| Device test needs a change in a move step | a device test must change for a P0 step | stop; the step was not a move |
| A pinned bug | a characterisation test asserts a wrong value | stop; write it up and fix in its own commit |
| Tooling gap | `objdiff` cannot read `.dks`, or `FakeCore` cannot fail a row write on cue and cannot be taught cheaply | stop; ask (G1, X2) |
| Pilot cost | the pilot (W1) costs more than twice its estimate | stop; review the plan with Em before M-A |

### 3.4 The inner loop

| When | Run | Not |
| --- | --- | --- |
| While iterating (seconds to a minute) | `mise run test:changed` (a one-line pass or the failures; its `rig preflight` shows 0 problems); the assembly tier for a seam; for one device test, `mise run dk:dev -- --test FILE` on a kept daemon (about 9 to 10 s per rerun after the first boot; debugging, never proof) | `test:all`, a directory of tests, `--all-affected`, `--skip-nx-cache` to rerun a failure |
| At the end of a P0 step | `moved-lines --strict`, `objdiff`, the ledger (`mise run test:ledger`, `-- --after`, `-- --diff --map FILE`) | a device run |
| At a milestone of the PR | the printed `device proof now` command, once, on the final head; `DIGI_TRACE` pairs for P2 steps | one device run per fix |
| Before merge | `mise run test:all` once (its first run is full and refreshes the coverage map); after a main merge, `mise run test:integration` | a second full gate without a new change |

While another session or an audit has the machine (`out/device-window` exists) run only `node tools/nx/gate.mjs --level test`. Agents never run `wb` and never stop processes they did not start.

### 3.5 TIA and contracts: how rechecks narrow

Em's decision (2026-12-16): rechecks narrow with both TIA and contracts; each PR's first gate stays full and refreshes the map; line level comes later, after a shadow comparison.

| Part | Rule |
| --- | --- |
| First gate of a PR | full (`mise run test:all`, which sets `DIGI_GATE_COVERAGE=1` and writes `out/coverage-map/<device>/<test>.json`); it refreshes the map for the PR's head |
| Recheck after a fix | a test is selected if its map covers any changed file at the PR base (file level, hash-checked); anything unmapped, stale or new selects wide; the basic device check is always included |
| Contracts | a change inside a closed boundary selects the contract and its small device check, not every consumer: the abi class (TESTING.md 333 to 344: `none` or `additive` selects the service's own projects and its contract suite; `breaking` adds dependents and conformance cells) and `harnessGroups` (a group-only change selects the group's contract and its 2 to 4 device runs) |
| Not yet built | the selection step. Until it lands, a recheck falls back to today's owner-based selection (the service's projects, its contract suite, the printed `device proof now`), so **batch more fixes per recheck** and run P1 until green first |
| Known limit | the map covers only guest code that ran after the snapshot restore; boot and init code (loader, store, settings) is in no map, so a changed file no map names selects wide. `FirmwareIdAllocator::settle` runs at boot with no module loaded: edits to it select wide, and the FirmwareIdAllocator contract (P1) is what narrows its rechecks |
| Moved files | a move renames paths: the old path is stale and the new path is unmapped until the first full gate of the PR refreshes the map. This is why the first gate is full and why a P0 commit is never the last one before a recheck |

Coverage selection for large foundations was measured and stopped on 2026-12-14 (TESTING.md 362: it selects nearly all). Services are not foundations; the foundation rule is unchanged.

## 4. Test strategy for the migration

Baseline (the inventory of 2026-12-16; counts of `#[test]`; bodies not all read): machines about 230, fx about 110, lfo about 55, samples about 110, sequencer about 85, shortcuts about 75, project about 190; about 855 in all, plus about 34 device test files.

### 4.1 What happens to each category

| Category | Count (baseline) | Disposition |
| --- | --- | --- |
| **Contract suites** `services/*/tests/contract.rs` (`provider_contract` over `FakeCore`) | about 49 (machines 22, fx 10, sequencer 8, lfo 4, samples 2, shortcuts 2, project 1) | **Survive unchanged.** They are what principle (a) fixes in place. Exception: fx `contract.rs` reads statics (`DKRT_FXP_*`), so it is rewritten onto the owner (F2) and then survives |
| **Crate tests through `_for_test` or statics** | machines `tests/{build 28, file 20, records 14, carry 3, assign 7, state 5}` (about 77) with 43 `_for_test` hits in 11 src files; fx `fxsend` 6 `_for_test`, `contract/table/fxpage_checks` static reads (about 20) | **Rewrite onto the owner's verbs, push down to a unit test beside the owner, or delete when a contract covers them.** Each is decided in the ledger map of the step that removes its accessor; a rewrite that only restates a contract is deleted |
| **Unit tests beside moved code** | machines `src/*/tests.rs` (about 130), fx src (26), lfo, samples src (63), sequencer (65) | **Move with the code** in P0 commits (M1, L1, and the move-only commits of F1 and S1): no assertion changes in the same commit; the ledger map records the new paths |
| **Device tests** (`*.device.test.ts`) | about 34 files: machines 11, fx 12, lfo 3, samples 2, sequencer 2, shortcuts 1, project 3 | **Unchanged**, except the readers of statics (4.3). They assert only what the firmware shows |
| **Host TS tests touching symbols** | `lfo-fit.test.ts`, the `sharc-shapes` fixture (mention `SHAPES`); `packages/patchkit/tests/machines_fw.rs` (the `DKRT_MF_TAB` layout contract with `.equ T_*` in `dks/src/hooks-*.s` and `info.rs`); `tests/regression/runtime/service-symbols.ts` (plumbing) | held in place by MR1; changed only when a static's layout changes |
| **Tests of the tools I add** | none | no test of wiring, layout or CLI text; gate commands instead |

### 4.2 New contracts

Each replaces tests (rule (h)); the replaced set is named in the step.

| Contract | Level | Owner (the file that holds it) | Replaces | Step |
| --- | --- | --- | --- | --- |
| **Facet contract harness**, one per facet trait: `contract<T: XFacet>()` plus one test that names every impl (`tracks_facet/tests.rs` is the built model); runs for every device in `[targets]` over fakes | unit (`test:changed`) | `services/<name>/src/<x>_facet/tests.rs`; service-check requires it | the per-device assertions in device tests and the `guard`, `peer_voices` and per-device unit tests of the facet's service | FAC1 (6 machines), S2 (`SamplePoolFacet`), FH1 (4 fx), SH1 (`PanelKeysFacet`), SQ1 (`PassCounters`) |
| **`FirmwareIdAllocator` contract**: same ID same number across boots; pinned ID resolves in range; eviction logged; save result checked; carried map; unique per boot; reload. Includes a differential characterisation of today's machines `assign` and lfo `settle` against it, with the four known differences (log, save result, carry, pinned IDs) listed as expected | unit | `services/shared/tests/firmware_id_allocator.rs` (shared crate) | `machines tests/{assign 7, state 5, carry 3}` and the lfo registry cases in `tests/records.rs`, at the adopting steps | X3 (recorded results), X5 (contract), then M2 and L2b |
| **`UndoLog` failure-injection helper**: fail at step k for every k, compare state byte for byte; the repeat case (the same attach twice is a no-op) | unit helper | `runtime/core/test-support` (`fail_at_each_step`), used by the owners' tests | the hand-written rollback cases of lfo `records.rs` and machines `build.rs` | X2 (W1), then L2c, M3, F3a |
| **One layout contract per directly read static**: a recorded byte fixture (small, synthetic, in the repo, never firmware material). The owning crate's test builds the static through the owner's verbs and asserts equality with the recorded bytes; the one reader's test decodes the same recorded bytes and asserts the expected values. Change either side and one fails | unit | owning service crate and `tests/regression/runtime/service-symbols.ts` | the ad hoc decoders and the comments that document a layout | MR1 |
| **Provider contract on every `[targets]` device including the Syntakt**: the device list comes from the service's `[targets]`, not a hand filter (`services/lfo/tests/contract.rs:216`) | unit | `runtime/core/test-support` (`provider_contract`) and each `tests/contract.rs` | the hand device filters | PC1 |

### 4.3 Direct memory reads (the static inventory)

[read] from the inventory. G5 turns this table into the checked list.

| Static | Readers | After MR1 |
| --- | --- | --- |
| `DKRT_ASSIGN` (`DKAS`: 3 header words, 8 map words, 64 idx, 64 keys, 64 types) | `tests/regression/runtime/machine-type.ts:15`, `fx-evidence.ts:89`, `tools/patchkit/pk_dkrt_boot.py:495` (`rig.dyn_type` at `:29,509`); used through `machine-type` by `machines-kit.ts:13` and `dynfx` `loaded-fx-chain.device.test.ts:104`; `layercheck/kind-free.mjs:29` bans the name pattern | one TS reader in `service-symbols.ts`; the Python reader decodes the same recorded bytes (a third reader test), or is ported with `pk_dkrt_boot.py` [open: D-A below]; decision 22 can then be taken because only our tools read it |
| `DKRT_MF_TAB` | `packages/patchkit/tests/machines_fw.rs:25,219,416,647,878` (already a layout contract); `.equ T_*` in `dks/src/hooks-*.s`; `info.rs`; `machines/tests/state.rs:5,102`; `pk_dkrt_boot.py` | kept as is; `state.rs` reads go through the owner at M2 |
| `DKRT_VROWS`, `DKRT_FROWS` | comments; `package/handlers/machines_fixture.rs` | named in the inventory; no reader to route |
| `DKRT_GUARD` | none outside | none |
| fx `DKRT_FXP_ROWS`, `_LIST_BUF`, `_COUNT`, `_DEFS`, `_IDS`, `_EMPTY`, `_NLOAD`, `DKRT_FXP`, `DKRT_FXP_TAB`, `DKRT_FXS+16` | `services/fx/tests/contract.rs:26-30,263,438,461,499,580,602,623,765`; `tests/table.rs:60,116,313,328`; `fxpage_checks.rs:3`; device `reload-fx.device.test.ts:221` (`DKRT_FXP_NLOAD`); `kit-persistence`, `signed-knob` (`DKRT_FXS+16`, `pf_table`); `fx-evidence.ts` | crate readers move onto the owner at F2; the device readers go through the one reader with layout contracts |
| `DKRT_SMP_RECORDS` | `shot-dn2-support.ts:140`, `shot-user-samples.device.test.ts:372` | one reader and a layout contract |
| `SHAPES` (lfo) | `lfo-fit.test.ts`, the `sharc-shapes` fixture (mention) | layout unchanged by decision 10; named so a change is seen |
| plumbing | `tests/regression/runtime/service-symbols.ts` (also `DK_SVC_OWNER` at `:75`) | the one reader's home |

### 4.4 How the ledger proves nothing was lost

At the start of each step `mise run test:ledger`; at the end `-- --after`, then `-- --diff --map FILE` with the map committed in the PR (deleted after merge). A step passes when no case disappears without a map entry that names its replacement at the same or a lower level, **and** the service's net count is at or below its budget (rule (h)), **and** the count of device cases for a feature does not rise. A moved test never changes an assertion in the same commit. Line coverage is a report, not a gate: `mise run coverage -- --lang rust --project dkrt-svc-<name>` at G4 and after each service wave; a file that moved should not show lower unit coverage than before. The coverage map (3.5) also shows which device tests become redundant once a contract covers their lines: such a test is a candidate to narrow, recorded in the map file.

## 5. The steps

**Sizes.** Each step has a size by scope, not by time: **S** = up to about 5 files and no test rewritten; **M** = one crate or one seam, up to about 20 files or up to about 20 tests rewritten; **L** = several crates, or over about 20 tests rewritten, or an SDK or device-visible surface. Times are converted at PI1 (summary).

### 5.1 Tooling (G): close the gaps first

Called G, not T0, because domain-model's T0 is the service template. All five land in PR **W0-A**, lane `mig-w0-tooling`.

| ID | Task | Acceptance |
| --- | --- | --- |
| **G1** | Confirm `patchkit objdiff` on `.dks` service objects (PATCHING.md says `.dko.json`; `build --tree` mentions `runtime\|services`). Build `lfo` twice and once after a harmless file move | `objdiff` exits 0 `identical` on the unchanged pair and on the moved pair; the command and the conversion step (if one is needed) are documented in PATCHING.md; if `.dks` is not supported, stop and ask (the fix is in `patchkit`) |
| **G2** | One command that prints `.dks` sizes per service per device (image, bss, DSP bytes, from the `dkheader` words) and compares two runs against the decision 13 budget. Owner: `dkheader` (the one header implementation); surface chosen by the lane | prints the 8 services (the seven plus `rows` if built) for each device the service targets, plus the runtime core's own object size per device and the system package size; reports the arena's free space after boot on each device (source: the `CAPACITY` command, `dk.capacity()`, `arena` total, free and largest block in the `dk:dev` run report, TESTING.md; the health page of finding 41 shows the same; whether a boot report already records it after boot is [open]: look in `tools/devtools` run reports); `--json`; `--compare BASE.json` prints deltas and exits 1 over budget; the migration's net memory growth per service must be 0 (decision 13) and the only planned runtime-core change is the M5 entry; documented in the owning doc and linked from `docs/DEVELOPMENT.md` |
| **G3** | Write "first gate full, rechecks narrow" into TESTING.md (Coverage map and Nx selection): the rule of 3.5 and the fallback before the selector exists | the rule is in TESTING.md; today it is only in memory |
| **G4** | Record baselines on a clean `main`: sizes (G2); `mise run test:ledger`; one full gate that writes a fresh coverage map; `DIGI_TRACE=<dir>/` for the named scenario set (below); `mise run coverage` per service as a report | files under `out/baselines/` (never committed); the size table and the ledger totals are quoted in the PR text; the gate's minutes fill 6.2 |
| **G5** | The inventory of direct memory reads (4.3) as a checked list: a shrinking-baseline ast-grep rule (`no-service-static-literal`) on `DKRT_` outside `service-symbols.ts` | the rule lands with its baseline of today's readers; MR1 shrinks it to zero |

Trace scenario set (device tests recorded at G4, one run per side; names from the inventory, exact ids from `test:changed --explain`): machines `machine-own-page`, `machine-rows-and-source-page`, `smp-turn`, `lifecycle`; fx `send-bus`, `kit-persistence`, `route-persistence`, `lifecycle`; lfo `lfo-shape-output`, `lfo-shape-project`; samples `samples-live`, `samples-store-live`; sequencer `sequencer`; shortcuts and project one test each [G4: pick].

### 5.2 Step blocks

Fields: scope; uses (framework pieces); proof class; tests (levels, with `+added / -deleted = net` budgets against the inventory); device targets (Nx projects); size risk (bytes, decision 13); size class and confidence; lane; after; decision. Unless stated, the unit level is `test:changed`. Device projects are the Nx names in the `project.json` files: machines `core/services/machines-rows-tests`, `core/services/machines-voice-tests`, `core/services/machines-roundtrip-tests`, `core/services/machines-ext-facts-tests`, `core/services/machines-glyph-tests`, `machines-lifecycle-tests`, `ui-native-page-tests`; `smp-turn` for dn2 and dt2 is a device test of the Nx project `digikit/shot` (`modules/machine/digikit/shot/project.json`), and `digikit/shot-peer-tests` is Syntakt only; fx `core/services/fx-routes-tests`, `core/services/fx-send-tests`, `core/services/fx-pages-tests`, `fx-lifecycle-tests`; `core/services/lfo-shape-tests`; `core/services/samples-tests`; `core/services/sequencer-tests`; `core/services/shortcuts-tests`; `core/services/project-tests`. Exact `test-device--<file>--<device>` ids come from `mise run test:changed`.

#### W0 foundations

**W0-A: G1 to G5** (above). Lane `mig-w0-tooling`, size M, high. Proof P0 and docs; no device run beyond G4's one full gate. Tests +0 / -0 = 0.

**X3 recorded results of today's number assignment.** (Lands in W0-B, before any change.)
- Scope: a table of scenarios recorded from today's code through the public paths of machines `assign` and lfo `settle`: the stored maps and module selections (`machines.types`, `lfo.shapes`), a pinned ID, a full map with an eviction, a legacy record, and the saved-project case per device (the existing `machines-roundtrip-tests` target; where the project records live is [open]). One fixture file, read by a test in each service. First commit, on unchanged code, reviewed by a different agent and shown to fail under a deliberate break named in the commit message (never committed).
- Proof P1. Tests: the recorded table replaces the hand cases of `machines tests/{assign 7, state 5, carry 3}` and the lfo registry cases where they say the same; compare first to avoid duplicates. Counts in 5.4.
- Size S, medium. Lane `mig-w0-rules`. After: G1 to G5.

**T0 the template, service-check and layer lists.**
- Scope (domain-model T0): `sdk/templates/service` (root in `src/__NAME__.rs`, `lib.rs` of mods and `pub use`, `tests/contract.rs`, all three targets, a stanza per optional file); `packages/patchkit/src/svccheck.rs` rules of service-shape 8 (root file, `lib.rs` has no function, one impl file per device in `[targets]` plus a `tests.rs`, `tests/contract.rs` for every target); `tools/nx/layercheck` lists (`LEAF_CRATES` gains `packages/dkcontrols` and `services/bitmap` as a leaf in place, a `SHARED` list for `services/rows` and `services/shared`); lint rule `no-static-in-pure-lib`.
- Existing services fail the new service-check rules, so each rule carries a **baseline list of services** that only shrinks; each service wave removes its entry.
- Proof P1 (svccheck unit tests of decision logic only; wiring is a gate command). Tests: +0 / -0. **Announce to all sessions before merging a change to `tools/nx`.**
- Size M, medium-high. Lane `mig-w0-rules`. Decisions: 23, 24, 25.

**LR the lint rules with baselines.** Scope: `no-for-test-accessor` (baseline `machines.rs:140-186` six, `assign.rs:231`), `no-target-cfg-in-neutral` (baseline `lfo.rs:16,82` and others not yet scanned), `no-module-fn-call` (baseline `slots.rs:55-60`, `native.rs:409-433`), each in the ratchet `config/test-contract-baseline.json`, shrink-only. The facet rules E1, E2, E4, E5 land with FAC1 as decision 25 says. This lands the rules earlier than decision 25's wording ("with the step that empties the baseline"), so the shrink is visible from the start; it needs Em's yes under decision 25. Proof P1. Size S, high. Lane `mig-w0-shared`.

**PC1 provider contract per `[targets]`, including the Syntakt.**
- Scope: `test-support` takes the device list from the service's `[targets]`; remove the hand filter at `services/lfo/tests/contract.rs:216`; a service with st in `[targets]` runs on the st profile as the sequencer does [open: which services list st; read at the start].
- Proof P1. Tests: +0 / -0 (cases per device, not new functions). Size M, medium-low. Lane `mig-w0-rules`. After: G1 to G5. Decision 20 (lfo on st: absent by declaration, no failing test).

**W0-B** = X3, T0, LR, PC1 (size M, lane `mig-w0-rules`). One PR; proof P1; **no device run**. The shared crate (X1, X2, X5) now lands with its first user in W1, and X4 in M-A.

**MR1 direct memory reads, consolidated.**
- Scope: `tests/regression/runtime/service-symbols.ts` as the one reader; route `machine-type.ts`, `fx-evidence.ts`, `shot-dn2-support.ts:140`, `shot-user-samples.device.test.ts:372`, `reload-fx.device.test.ts:221`; the layout contracts of 4.2 for `DKRT_ASSIGN`, the `DKRT_FXP*` set, `DKRT_SMP_RECORDS`; keep `DKRT_MF_TAB` as it is; the Python reader (D-A).
- Proof P1, then P3. Tests: +6 recorded results and reader tests / -2 duplicate decoders = +4 (paid back at M2 and F2). Device: `core/services/machines-rows-tests`, `core/services/fx-pages-tests` (`kit-persistence`, `signed-knob`), `fx-lifecycle-tests` (`reload-fx`), `core/services/samples-tests` (the shot sample tests that read `DKRT_SMP_RECORDS`), one device run each, TIA-narrowed. `service-symbols.ts` is imported widely: expect the foundation rule and the basic device check.
- Size M, medium. Lane `mig-w0-memory-reads`. After: G5. Own PR **W0-C**.

#### W1 the LFO pilot (one PR, lane `mig-w1-lfo`, based on the W0-B head)

The shared crate (X1, X2, X5) is created here, with its first user, instead of landing unused in W0.

Why LFO: smallest, best tested (about 55 tests, mostly through `Provider` and `Query`), three device tests that use the protocol only, built for dt2 and dn2. It adopts the whole shape once.

| Step | Scope | Uses | Proof | Tests (+/-/net) | Size |
| --- | --- | --- | --- | --- | --- |
| **L1** | `graph.rs` into `tiles.rs` (pure raster) and a slot store; crate constants out of `records.rs` (beside their owners) | none | **P0** (moved-lines, objdiff, ledger) | 0 | S, high |
| **X1** | the shared crate: new crate `services/shared` (`dkrt-svc-shared`, decision 19) with `StableId`, `FirmwareId`, `FirmwareIdAllocator`, `Origin`, `Slot`, `UndoLog` (service-shape 3.2 and 3.4 rows 1, 2, 5); `no_std`, no statics, no heap, no dyn; dependencies `dkrt-abi`, `dkrt-sdk`, `dkheader` only. The registries stay per service (`MachineRegistry` at M2, `ShapeRegistry` at L2b), not a generic `Registry<T>` (service-shape 3.5). Step IDs are X1 to X5 and not SH-A to SH-D, so they do not read beside the shortcuts step SH1 | the pure rule `dkrt_sdk::sticky` stays | P1 | +20 / -0 (an advance, paid back by deletions, 3.1) | M, medium |
| **X2** | test-support: `FakeCore` can fail the n-th row write or lease (confirm that `mem_rows` and `RowTable` can refuse on cue [open]); `fail_at_each_step`. Stop rule: if `FakeCore` cannot be taught cheaply, M3 and F3a fall back to a fake `RowTable` facet | `UndoLog` | P1 | +3 self tests / -0 | S, medium |
| **X5** | the `FirmwareIdAllocator` contract (4.2) in `services/shared/tests/`, run over the table recorded at X3 | X1, X3 | P1 | +17 / -0 (advance; compare with the existing machines `assign` (7) and lfo cases first) | M, medium |
| **L2a** | characterise on unchanged code: the order of the three stores (table row, `SHAPES`, graph), idempotent retire after a partial attach, `settle` outputs (reuse X3's scenario table) | none | P1 | +4 / -0 | S |
| **L2b** | `registry.rs` holds `ShapeRegistry` over `FirmwareIdAllocator`; **loud-absence fixes**: `waves.range(core).unwrap_or(RANGE)` becomes an error, the eviction is logged, the save result is checked (`lfo.rs:167,195-207`) | `FirmwareIdAllocator`, `StableId`, `ShapeId` | P1 + failure-path change (P2 on the success path); see 5.4 | +3 / -8 = -5: the lfo registry cases in `records.rs` and `state.rs` go to the X3 contract (repayment of the advance 1) | M, medium |
| **L2c** | `Shape(Slot)` install and retire as one lifecycle in one order (plan, claim, publish; the picture last; retire in reverse) | `UndoLog`, `Slot`, `Origin`, `Shapes` | P1 + failure-path change (P2 on the success path); see 5.4 | +6 / -6 = 0 (the rollback cases of `records.rs:179-183` become `fail_at_each_step`) | M, medium |
| **L2d** | `WaveWords` port seam and `FirmwareWaveWords` in `dks/src/wave_words.rs`; `lfo.rs:16-21,81-94` leaves the neutral crate; `no-target-cfg-in-neutral` baseline for lfo goes to zero; `Lfo::waves()` and `wave::set_firmware` leave the public surface | port seam | P1; assembly | +2 / -3 = -1 | S |
| **L2e** | fit the template: root `Lfo<W>` in `lfo.rs`, `lib.rs` `pub use` list of section 4.6, `tests/contract.rs` from `[targets]`; remove lfo from the service-check baseline; decision 20's `lfo` capability in `devices/syntakt.toml` if yes | the template | P1 | 0 | S |
| **PI1** | pilot exit: minutes per proof class, the G2 size delta (`UndoLog` and `FirmwareIdAllocator` instantiations), a recheck done with the TIA fallback, the actual agent working time per step, converted into time sizes for W2, and the lessons written into this plan before M-A (a stop for Em) | none | none | none | S |

- Device (one proof, P3): `core/services/lfo-shape-tests` (`lfo-shape-output`, `lfo-shape-project`) DN2 then DT2, with a `DIGI_TRACE` pair on `lfo-shape-project` (P2: shape numbers and the saved map across a reload).
- Size: `FirmwareIdAllocator` and `UndoLog` add tens of bytes to lfo [unmeasured]; decision 13.
- Tests net for the PR: lfo +15 / -17 = -2 (budget: 55 to 53); the shared-crate advance is paid back at M2 and M3.
- Gating decisions: 11, 13, 14 (order amended, D-B), 19, 20.

#### W2 machines (lane `mig-machines`, one lane: the same files)

`machines.rs` is edited by M1, M2, M3, FAC1 and the design-system plan's phase 5 (generated machine pages); M1 first, phase 5 rebases on the result.

| Step | Scope | Uses | Proof | Tests (+/-/net) | Size |
| --- | --- | --- | --- | --- | --- |
| **X4** | move `builder.rs` (`find`, `put_text`, `fail`, `Gate`) from `services/rows` to the shared crate; the imports in machines and fx change. It sits here because machines is its first changed user (lfo makes no builder calls), and it runs first so that the fx and samples lanes, which start after MC1, find the new home | none | **P0**: `moved-lines --strict`; `objdiff` identical on `machines.dks` and `fx.dks` per device (needs G1) | 0 | S, high if G1 holds |
| **M1** | split `machines.rs` (546 lines) by part | none | **P0** | 0 | S, high |
| **M2** | `MachineRegistry` over `FirmwareIdAllocator` (`registry.rs`; a folder by verb past 400 lines); `Instances`; `Machine(Slot)`; `machine_list.rs` with `Origin`; sibling-part argument lists go (`fill_rows` takes nine, `unload` seven); the six `*_for_test` accessors and `seed_for_test` go; `DKRT_ASSIGN` decision 22; `no-for-test-accessor` baseline to zero. First commit: characterise the rows written for the fixture module (`a`, `b`, `a2`) through `mem_rows::Memory` per profile | `FirmwareIdAllocator`, `StableId`, `MachineId`, `FirmwareId`, `Origin`, `Slot` | P1, P2 | +25 / -45 = -20: delete `assign 7`, `state 5`, `carry 3` (to the X3 contract) and the `_for_test` parts of `build 28`, `file 20`, `records 14` that reach internals; the rest rewrite onto verbs (couplings at `build.rs:821-1188`, `file.rs:44,279,404,437,521-697`, `records.rs:168,183,373`, `carry.rs:142`). The domain-model estimate did not price the rewrite of about 45 coupled tests [inferred] | L, medium |
| **M3** | `fill_rows` as plan, claim, publish over `UndoLog`; success output unchanged | `UndoLog`, the X2 helper | P1 | +10 / -6 = +4 (fail at each step k for each claim; the repeat case) | M, medium |
| **M4** | `ParamTurn` out of `dks/src/fw.rs`; the event decode stays in the adapter, the rule goes to the parameter model over `dkcontrols` | `dkcontrols` | P1, P2, instruction check | +8 / -8 = 0 (`Steps::turn` characterisation first) | M, medium; turn path within 0.1 % |
| **FAC1** | six facets: `SourcePageFacet`, `ParamStoreFacet`, `RowsFacet`, `VoicesFacet`, `MachineTypesFacet`, `DrawFacet` (each bound on its own); delete `call_if_bound` and the `peer-audio` cfgs; one `service!` call and `device.rs`; E1, E2, E4, E5 land | facet contract harness | P1, P3 | +12 / -45 = -33: `guard` (9 + 2), `peer_voices` `_for_test` cases, per-device cases the harness covers | L, medium; first monomorphisation measurement |
| **M5** | the click through `ModuleCallback`; draw and event through the hook-context `CoreApi` entry (decision 18 a); `no-module-fn-call` baseline to zero. **Stops and asks**: a safety path | `ModuleCallback` | P1 (fixture click and page; an unloaded callback is refused with `E_NOT_FOUND`), P3 | +6 / -4 = +2 | M, medium; draw and event: one extra core call each [open] |

- **M-A** = X4, M1, M2, M3, M4 (size L). Device proof (P3): `core/services/machines-rows-tests`, `machines-lifecycle-tests`, `ui-native-page-tests` (native-page), and `smp-turn` (`modules/machine/digikit/shot`, Nx project `digikit/shot`, dn2 and dt2) for the M4 turn path; P2 `DIGI_TRACE` pairs on `machine-rows-and-source-page`, `lifecycle`, `smp-turn`.
- **MC1 machines checkpoint** (a stop for Em, not a PR; after M-A merges; no code, no device run beyond M-A's). It reports: did the shape hold for machines; the size deltas (G2) per device; the test net against the budget; the actual agent working time and the gate minutes of M-A, against the pilot's; and what changes in the plan for fx and samples. M-B, M-C, F-A to F-C, S-A and C-A start only after Em's yes. Until then the lanes `mig-fx`, `mig-samples` and `mig-template` are not made.
- **M-B** = FAC1 (size L). Device proof: the same set on every device that has the behaviour (R6), `machines-voice-tests`, `machines-roundtrip-tests`, `machines-ext-facts-tests`, `machines-glyph-tests` for the facets they exercise. **The size and A/B measurement (service-shape 2.8) is the stop gate for S2 and F-B.**
- **M-C** = M5 (size M). Device proof: one click path (`machines-glyph-tests` or `ui-native-page-tests`, whichever the printed command names).
- Machines tests: +61 / -108 = -47 (baseline 230, budget about 183).
- Gating decisions: 13, 14, 18 (M5), 19, 22, 25.

#### W2 fx (lane `mig-fx`, one agent in sequence: F1 to F5 rewrite the same route files)

| Step | Scope | Uses | Proof | Tests (+/-/net) | Size |
| --- | --- | --- | --- | --- | --- |
| **F1** | split `builder.rs`, `dsp/mod.rs`, `routing.rs` by concept; drop the duplicate `w` table of `fxsend/layout.rs`; break the `fxpage` and `fxsend` cycle | none | P1; `objdiff` identical on the move-only commits (the table dedup and the cycle break are their own commits) | 0 | M, high |
| **FH0** | the reads of fx-host step 0: the FX encoder anchor, whether the stock FX array is p-lockable, Ascend RATE on a device (one run) | `firmware-query` | read | none | S, medium; unblocks F6's turn half |
| **F2** | `Effect(k)` handle over the four statics (layout unchanged, decision 10); the owner gains the instance; the crate tests that read `DKRT_FXP_*` and the six `fxsend` `_for_test` cases move onto the owner (the fx `contract.rs` is rewritten then survives) | `Slot` | P1, P2 | +10 / -12 = -2 | L, medium |
| **F3a** | transactional `attach` and `remove` over `UndoLog`; success outcomes as today, a failed step now leaves the state as it was (the visible refusal is B1) | `UndoLog` | P1 + failure-path change; see 5.4 | +6 / -2 = +4 | M, medium |
| **F4** | one Kit and Sound layout owner and `locate`; the three track-count literals go (`fx.ts:51`, `fxsend/layout.rs:10`, `machines/src/paramapi.rs:15`; this file is also edited by the machines lane, see section 7) | none | P1, P3 | +4 / -3 = +1 | M, medium |
| **FH1** | fx-host step 1: `FxSlotsFacet`, `FxParamStoreFacet`, `FxRoutesFacet`, `FxLinkFacet` over the current code; `fx = "none"` for st and `devdata` validate; packer refusals per (module, device); the knob-count message in `module:check` | facet contract harness | P1, P3 | +16 / -24 = -8: `table 10`, `fxpage_checks 5`, `wants 4` overlaps | L, medium |
| **F5** | routes onto `dkchain` (one spelling); TS route constants generated; the fx MINOR with the routes byte (chain P3 and P4). Limited to routes, attach points, slots and the placement decision, plus the two data fixes below; this is the first product use of `dkchain` | `dkchain` | P1, assembly (the route record fits and an unfit one is refused), P3 | +6 / -8 = -2 | L, medium-high |
| **F6** | one parameter model for machines and fx: kinds, roles, the turn (fx-host steps 2 and 4); one fx MINOR together with F5 | `dkcontrols`, `ParamSpec` | P1, P3, instruction check | +8 / -8 = 0 | L (two halves), medium-low |

- **F-A** = F1, F2, F3a, F4 (size L). Device proof: `fx-lifecycle-tests`, `fx-pages-tests` (`kit-persistence`), `fx-send-tests` (`track-send-kit`), P2 pairs on `kit-persistence`, `route-persistence`.
- **F-B** = FH1 (size L); starts after M-B's measurement. Device proof: `fx-send-tests`, `fx-routes-tests`, `fx-lifecycle-tests`.
- **F5 signal-chain change (agreed by Em, 2026-12-16).** The stock signal path is a directed acyclic graph, but `Stage` (`packages/chain/src/stage.rs`) has one `reads` bus. In `devices/digitakt-ii.toml:731-736` the `master` stage has `reads = "return"` while its own comment says it mixes the track buses and the return, so the direct tracks to master connection is missing from the data. `devices/digitone-ii.toml:680-684` has the same gap. On the Syntakt (`devices/syntakt.toml:648-663`) voice, mixer and main read one bus each in a line; whether `main` reads anything besides `mix` is [open]. Decision: in F5 a `Stage` reads a short fixed-size list of buses, checked by `Chain::build` (each bus read was written by an earlier stage, as `chain.rs:108-118` checks for one bus today), with no general graph type. The site rule at `chain.rs:137` (a site's bus is the stage's read or write bus) becomes "is one of its reads or its write". The planner's result does not change: `planner.rs` and its files never read a stage's buses, they pick sites by what the site serves.
- **F5 second data change (agreed by Em, 2026-12-16).** Attach points move inside their stage in the `[chain]` table (`attach = { route, anchor, context, budget }` on `[[chain.stage]]`), and the bus of an attach point defaults to the bus its stage writes; [signal-chain-model section 2b](signal-chain-model.md) says where each field of today's `[[chain.site]]` goes and what stays [open] (a stage with two attach points). It is the same loader and the same three device tables as the multi-bus change above, so F5 keeps its size (L) and its test budget (+6 / -8): the loader and `Chain::build` tests that cover sites are rewritten in place. Not in F5: finer modelling of the signal path, a generated diagram, any graph type. Boundary with the registries: [domain-model](../design/domain-model.md#registries-own-identity-the-chain-owns-placement).
- **F-C** = F5 and F6 (size L, two halves), and B1 if Em's yes has come. Device proof: `fx-routes-tests` (`route-persistence`, `route-popup`), `fx-pages-tests` (`signed-knob`, `kit-persistence`), the fx knob step; one repack wave.
- fx tests: +50 / -57 = -7 (baseline 110, budget about 103).
- Gating decisions: 4, 10, 13, 15 (B1), 19. Facet step 3 waits on fx-host step 0.

#### W2 samples (lane `mig-samples`)

| Step | Scope | Uses | Proof | Tests (+/-/net) | Size |
| --- | --- | --- | --- | --- | --- |
| **S1** | the nine `pool_*` exports out of `table.rs`; `Device` out of `tracks.rs`; `Track` to `Entry` (Rust internals, no SDK symbol; the rename is its own commit) | none | P1; `objdiff` identical on the move-only commits | 0 | M, high |
| **S2** | `Backing` into `SamplePoolFacet` (card and store impls); the Store `peaks_window`; the R4 status classes through `sdk/decl/runtime.toml`; the test backing leaves product code; `glue.rs` one way in | facet contract harness | P1 + failure-path change (R4 statuses); see 5.3; P3 | +14 / -20 = -6 (`store_pool 24` partly replaced by the contract; the `Backing` match cases go) | L, medium-low; closed enum to generic: measure both ways |

- **S-A** = S1, S2. S1 may run before M-B's measurement; **S2 starts after it**. Device proof: `core/services/samples-tests` (`samples-live`, `samples-store-live`) and the shot sample tests that read `DKRT_SMP_RECORDS`.
- `sdk/decl` is shared: R4 is a clean break (agreed 2026-12-15), the modules in the tree move in the same PR.
- Samples tests: +14 / -20 = -6 (baseline 110).

#### W2 template fit (lane `mig-template`): sequencer, shortcuts, project

| Step | Scope | Proof | Tests (+/-/net) | Size |
| --- | --- | --- | --- | --- |
| **SQ1** | `PassCounters::pass` returns a `Result`; `FirmwarePattern` stops returning `E_NOT_FOUND` for an absent port field (R3; `pattern.rs:28-34`); `PatternFields` gains the `Facet` suffix; `device_tracks.rs` is the model for `device.rs` | P1 + failure-path change (R3); see 5.3; P3 | +5 / -4 = +1 | M, medium |
| **SH1** | `PanelKeysFacet`: key codes of the device; an unknown device is an error; a key the device lacks is a typed `Unsupported` | P1, P3 | +4 / -8 = -4 | S, medium |
| **PJ1** | project statuses of R4 (the counter mismatch class) | P1 + failure-path change (R4 status class); see 5.3; P3 | +3 / -6 = -3 (`tests/service/*.rs` facade over `Provider`: compare with `contract.rs` first) | S, medium |
| **TC** | bring the three to the template (root file, `pub use` lists, `tests/contract.rs` from `[targets]`); remove them from the service-check baseline | P1 | 0 | S |

- **C-A** = SQ1, SH1, PJ1, TC (size M). Device proof: `core/services/sequencer-tests`, `shortcuts-tests`, `project-tests`. SQ1's R3 fix is the blocking item named in domain-model C3 for facet step 4; it does not block the machines lane.
- Conform tests: +12 / -18 = -6 (baseline 350).

#### W3 behaviour changes (each needs Em's yes; each folds into the nearest PR whose first gate has not yet run, else a standalone PR)

| Step | Change | Proof | Tests | Size | Decision |
| --- | --- | --- | --- | --- | --- |
| **B1** | the refused fx send cell fails the load with a named status, shown as unavailable (F3b; today a silent master downgrade) | P1 (a named refusal at the SDK boundary), assembly (a send cell the table refuses leaves the state as before), P3 | +2 / -0 | S | 15 |
| **B2** | the project ID-binding warning: `FirmwareIdAllocator::bindings()` persisted in the `.dkp`, a mismatch is a new `ModuleWarning` and a log line (option a) | P1, P3 | +4 / -0 | M | 21 (a) |

Device proofs: B1 `core/services/fx-send-tests` (`send-bus`, `second-send-effect`); B2 `core/services/project-tests`. B1 folds into F-C, B2 into C-A when yes arrives early.

### 5.3 Behaviour changes in W1 and W2

Five steps (and PJ1, the same class as S2) are not "same behaviour": they change what happens on a failure path. They stay in their waves; this table is for Em's approval as a list. Success paths are unchanged and are proved by the P2 trace pairs.

| Step | Today | After | Who sees it | Already agreed |
| --- | --- | --- | --- | --- |
| L2b | a missing wave range silently falls back to the constant `RANGE` (`unwrap_or`); an evicted number is silent; the save result is ignored (`lfo.rs:167,195-207`) | a range error fails the shape load with a named status; the eviction is logged; a failed save is reported | a module author or a log reader; a card user only if the firmware range read fails (not seen on the tested images [open]) | R3 loud absence, service-shape 2.10 decisions 1 and 10 |
| L2c | install and retire run in the order today's code has (L2a records it [open]) | plan, claim, publish, picture last; retire in reverse; a failed install leaves no row, no map entry and no picture | a card user after a refused shape load (no half-loaded shape) | engineering rule: a failure leaves the state as it was |
| F3a | a failed `attach` or `remove` can leave part of its work [inferred from the hand-written rollback cases] | every failing step k leaves the state as before (`fail_at_each_step`); the visible refusal stays B1 | a card user after a refused fx load | same engineering rule |
| SQ1 | `PassCounters::pass` returns 0 when the port lacks the value; `FirmwarePattern` returns `E_NOT_FOUND` for an absent field (`pattern.rs:28-34`) | a typed `Unsupported`, mapped to `E_UNSUPPORTED` at the SDK boundary | a module reading pass counters on a device that lacks them (none today [open]) | R3 and `E_UNSUPPORTED`, service-shape 2.10 decisions 1, 4, 7 |
| S2 and PJ1 | one code means several things: `E_CHANGED` (stale token, not ready, project), `E_CONTRACT` (bad argument, absent feature, version), `E_NOT_FOUND` (also "not yet known") | the R4 classes: one fixed meaning per code, a transient "not ready", `E_UNSUPPORTED`; clean break, modules in the tree move in the same PR | modules, the TS tables and the sample view (both #1220 bugs become unit tests) | R4, service-shape 2.10 decision 4 (clean break) |

Em agreed this list as a whole on 2026-12-16.

### 5.4 The roll-up: step to tests and device targets

Baseline counts are the inventory's. "net" is against the service total; the budget, not a prediction.

| Step | Unit +/-/net | Integration / contract | Device targets | Service net |
| --- | --- | --- | --- | --- |
| G1 to G5 | 0 | none | none (one full gate at G4) | 0 |
| X3 (W0-B) | the recorded table replaces cases it duplicates; net counted at X3 | the recorded results | none | 0 or below |
| T0, LR, PC1 (W0-B) | 0 | PC1: provider contract per `[targets]` | none | 0 |
| X1, X2, X5 (W1) | +37 / 0 / +37 (X1 +20, X2 +3 as helper tests, X5 +17, minus overlap with X3) | contract: the FirmwareIdAllocator contract | none | advance about +40, paid back at M2 and M3 |
| X4 (M-A) | 0 | none | none | 0 |
| MR1 | +4 | contracts: 3 layout contracts | machines-rows, fx-pages, fx-lifecycle, samples | +4 |
| L1, L2a to L2e | +15 / -17 | provider contract unchanged; assembly for L2d | lfo-shape-tests | lfo -2 |
| M1 | 0 | none | none | 0 |
| M2 to M4 | +43 / -59 | contract suite unchanged | machines-rows, machines-lifecycle, ui-native-page, shot-peer (smp-turn) | -16 |
| FAC1 | +12 / -45 | 6 facet contracts | machines-voice, -roundtrip, -ext-facts, -glyph (as printed) | -33 |
| M5 | +6 / -4 | fixture click and page | one click path | +2 |
| F1, FH0 | 0 | none | none (FH0: one read run) | 0 |
| F2, F3a, F4 | +20 / -17 | fx contract rewritten | fx-lifecycle, fx-pages, fx-send | +3 |
| FH1 | +16 / -24 | 4 facet contracts | fx-send, fx-routes, fx-lifecycle | -8 |
| F5, F6 | +14 / -16 | route record fits and refused | fx-routes, fx-pages | -2 |
| S1, S2 | +14 / -20 | SamplePoolFacet contract | samples-tests | -6 |
| SQ1, SH1, PJ1, TC | +12 / -18 | facet contracts | sequencer, shortcuts, project | -6 |
| B1, B2 | +6 / 0 | refusal and warning contracts | fx-send, project | +6 |
| **Repo** | | | | **net about -18 including the shared-crate advance** (855 to about 837) |

## 6. PR batching and the gate plan

### 6.1 The PRs

| PR | Steps | Proof classes | Lane | Device proof (P3) | First gate | Worth on its own |
| --- | --- | --- | --- | --- | --- | --- |
| W0-A | G1 to G5 | P0, docs | `mig-w0-tooling` | none | full (also G4's baseline) | gates and size compare exist for every later step |
| W0-B | X3, T0, LR, PC1 | P1 | `mig-w0-rules` | none | full | template, lint ratchet, provider contract and the recorded results of today's code each stand alone |
| W0-C | MR1 | P1, P3 | `mig-w0-memory-reads` | 4 projects, one run each | full | one reader per service static, so a layout change breaks no tool silently |
| W1 | X1, X2, X5, L1, L2a to L2e, PI1 | P0, P1, P2, P3 | `mig-w1-lfo` | `lfo-shape-tests` | full | the silent lfo failures end; one lifecycle for a shape |
| M-A | X4, M1 to M4 | P0, P1, P2, P3 | `mig-machines` | 4 projects | full | machines owners with verbs, no `*_for_test`, one rule for numbers |
| M-B | FAC1 | P1, P3 | `mig-machines` | machines set on every device that has the behaviour | full | no device cfg in the neutral crate; a missing device impl is loud |
| M-C | M5 | P1, P3 | `mig-machines` | one click path | full | module calls only through the core (a safety path) |
| F-A | F1 to F4 (with FH0 reads) | P1, P2, P3 | `mig-fx` | 3 projects | full | fx owners with verbs; failure leaves state as it was |
| F-B | FH1 | P1, P3 | `mig-fx` | 3 projects | full | fx facets; the Syntakt refusal is loud |
| F-C | F5, F6 (and B1) | P1, P3 | `mig-fx` | 2 projects plus `fx-send` for B1 | full | one route spelling; value kinds |
| S-A | S1, S2 | P1, P3 | `mig-samples` | `samples-tests` and the shot readers | full | samples statuses at one seam |
| C-A | SQ1, SH1, PJ1, TC (and B2) | P1, P3 | `mig-template` | 3 projects | full | the three services fit the template |

12 PRs (MC1 is a stop between M-A and M-B, not a PR); 10 device proofs; 12 full first gates; the first gate of W0-A and W0-B is a host gate whose device selection is the basic device check only. **Expected minutes**: `mise run test:changed --explain` prints the hit and rerun split and a minutes estimate; paste it into each PR's text and send it to Em before any device run. Placeholder: [G4] filled by G4. Anecdotal full-gate figures exist (41 to 101 minutes in handovers); G4 replaces them with a measured table.

### 6.2 The gate table, filled at G4

| PR | `--explain` minutes (first gate) | `--explain` minutes (recheck, TIA fallback) | Device runs |
| --- | --- | --- | --- |
| each of the 12 | [G4] | [G4] | see 6.1 |

### 6.3 Rules per PR

- Iterate on P1; run the device proof once on the final head; run `test:all` once; after a main merge, `test:integration`.
- A change to targets or gate rules replays `mise run test:plans` and diffs.
- The PR text quotes the selected and skipped lines of `test:all`, the ledger net, the G2 size delta, and the plan's status table row.
- Every PR updates this plan's status table (section 10) in the same PR.

## 7. Parallelism and conflicts

| Lane | Runs at once with | Branch from |
| --- | --- | --- |
| `mig-w0-tooling`, `mig-w0-rules`, `mig-w0-memory-reads` | each other | main |
| `mig-w1-lfo` | W0-C | the W0-B head (one stack, one PR) |
| `mig-machines` (M-A) | nothing else (a stop for Em follows: MC1) | main after W1 merges |
| `mig-machines` (M-B, M-C) | `mig-fx`, `mig-template`, then `mig-samples` | main after MC1 |
| `mig-fx` | machines (F-B after M-B's measurement) | main after MC1 |
| `mig-samples` | machines (S2 after M-B's measurement) | main after MC1 |
| `mig-template` | all | main after MC1 |

At most four editing lanes at once, one agent per worktree, one lane per step (`tools/devtools/lane.sh NAME [BASE]`), pruned when merged (`--prune`). A separate dev-server port per lane. Device runs batch at the PR end and respect `out/device-window`.

**Shared files that serialise work.**

| File or area | Who touches it | Rule |
| --- | --- | --- |
| `services/shared` (the shared crate) | X1, X2, X5 and L2 (W1), X4, M2, M3 (M-A), F3a | W1 merges before any adopter; later changes are announced to all sessions before they merge |
| `services/rows` | X4 (move out), machines, fx builders | X4 first in M-A, before the fx and samples lanes start |
| `sdk/decl` and generated headers | F5, F6 (fx MINOR), S2 (R4 statuses), B1 | one SDK PR at a time (the later one merges main first); samples R4 before the fx MINOR |
| `tools/nx` (layercheck, `config/gate.json`, selection) | T0, G5, harness groups | announce to all sessions before merging; no new rules in the selection layer |
| `config/test-contract-baseline.json` | every lint rule | mechanical conflicts; take the smaller count |
| `runtime/core/test-support` | PC1 (W0-B), X2 (W1), FAC1 | in that order |
| `packages/patchkit` (`svccheck.rs`, objdiff) | G1, T0, FH1 | W0 first |
| `devices/*.toml` | decision 20, FH1 (`fx` capability) | one PR at a time |
| `tests/regression/runtime/service-symbols.ts` | MR1 and every reader | W0-C first |
| `services/machines/src/machines.rs` | M1 to FAC1, design-system phase 5 | one lane; phase 5 rebases |
| `services/machines/src/paramapi.rs` | F4 (fx lane: the track-count literal at line 15), M4 and FAC1 (machines lane) | F-A merges after M-A; F4 rebases onto the M-A head and touches only the literal |

**No PR is flagged.** W0-B was flagged because the shared crate (X1, X2, X5) would have landed with no user; it now lands in W1 beside lfo, and X4 (the builder move) lands in M-A, its first changed user. Every PR in the table stands on its own.

**Merge order:** the dependency order below, with each PR queued by `gh pr merge N --merge --auto` after its device gate, the overlap check and Em's OK. Changes to shared interfaces (`tools/nx`, the ast-grep rules, the service template, `packages/test-support`) are announced to all sessions before they merge, so open lanes merge main and rerun `test:integration`.

The order: W0-A first (X4 needs G1, so W0-A merges before M-A; W0-B uses G1 to G5 too), then W0-B, and W0-C at any point after G5 (W0-C may merge before W0-B), then W1, then M-A, then the stop MC1, then M-B, M-C; F-A (after M-A: F4 edits `services/machines/src/paramapi.rs`), F-B, F-C; S-A after M-B; C-A at any point after MC1. Each PR carries its own proof.

## 8. Risks

| Risk | Mitigation |
| --- | --- |
| `objdiff` is not identical for a move, or cannot read `.dks` | G1 first; the stop rule; the fallback is a size delta of 0 plus the symbol-size table of G2, then P2 |
| A free-function-to-method rename fails `moved-lines --strict` | such a step is not a P0 step; it is P1/P2 and is named so |
| `FakeCore` cannot fail a row write on cue | X2 checks first; the fallback is a fake `RowTable` facet |
| TIA selection is late | rechecks fall back to owner-based selection; batch fixes; P1 green before any device recheck |
| The coverage map misses boot and init code (`settle`, `start_in`) | edits there select wide by design; the FirmwareIdAllocator and provider contracts carry the narrowing |
| Moved files make the map stale | the first gate of a PR is full and refreshes it |
| A test-rewrite is under-priced (about 45 coupled machines tests, about 20 fx tests) | priced in M2 and F2 (both size L, with the rewrite counted); the rule (h) budget forces deletion over restatement |
| The shared-crate advance is not paid back | PI1 and M2 check the ledger; a PR over its budget does not merge without a reason |
| Contracts pin a bug | stop rule; written up and fixed in its own commit |
| Size growth from monomorphisation (`UndoLog`, facets) | the G2 compare per step; measured at the pilot and at M-B; the stop rule |
| `DKRT_ASSIGN` has a Python reader | D-A; the recorded bytes are read by a third reader test until the Python tool is ported |
| `machines.rs` conflicts with the design-system phase 5 | M1 first, one lane, phase 5 rebases |
| Several lanes press the device at once | `out/device-window`; device runs batch at the PR end; no synthetic load |
| Flaky device tests | wait on firmware events or emulated time; never a longer timeout or a retry |
| Decision 18 (hook-context entry) is a safety path | M-C is its own PR; Em chooses a or b before it starts |
| A main merge changes the base mid-PR | merge main, then `test:integration`; the byte manifest never waives device runs |

### 8.1 Risks added 2026-12-16

| Risk | Mitigation | Carried by | Acceptance check |
| --- | --- | --- | --- |
| **Saved projects play the wrong machine** (highest impact: M2 and L2b rewrite firmware number assignment) | Before any change, record results of today's code: the stored maps and module selections (`machines.types`, `lfo.shapes`, a pinned ID, a full map with an eviction, a legacy record), and one saved project per device with a user machine. The new code must give identical numbers for every recorded result | X3 (the recorded results are its first commit, on unchanged code); required again in L2b and M2 | unit: one table-driven test over the recorded results in `services/shared/tests`, run through the public paths of both services; project case: the existing `machines-roundtrip-tests` target on each device (no new device test). The recorded results replace the hand cases of `machines tests/{assign 7, state 5, carry 3}` and the lfo registry cases in `records.rs` and `state.rs` (rule (h)); where the project recorded results live is [open] |
| **False confidence from the pilot** | A second stop for Em after M-A, before any other lane starts (section 3.1) | MC1 | MC1's report is read and answered by Em |
| **Update path, old services to new services** | A reload hands over `State` bytes and a fresh boot reads the stored settings map; the new file must read both, or refuse loudly with a version. Today (read): `State` has `VERSION` and `ACCEPTS_FROM`, and a handoff needs `ACCEPTS_FROM <= old VERSION <= VERSION`, else the new copy gets `import(None)` and starts as a first start (`runtime/core/abi/src/provider/parts.rs:170-185`; `handle.rs:479`). machines has `VERSION = 1` and `ACCEPTS_FROM = VERSION` (`services/machines/src/machines/carry.rs:15`), and `Carry::decode` refuses whole on a wrong length (`services/machines/src/carry.rs`). lfo has no `State`: it re-reads `lfo.shapes`. The stored maps carry no version: machines reads legacy bytes while its key is absent, lfo takes a shorter map and treats anything else as no map ([read], 3.2). Whether `import(None)` logs is [open] | M2, L2b | one assembly-tier test per service whose carried layout changes (bump `VERSION`, keep `ACCEPTS_FROM` at the oldest kept); none where it is unchanged, which M2 and L2b are expected to be (the allocator keeps the carry words in order) [inferred] |
| **Characterisation tests that pin wrong behaviour** | Tests land first, in their own commit, against the OLD code; a different agent reviews them; each is shown to fail under a deliberate break before the restructure starts. The break is named in the commit message and never committed | X3, L2a, the first commit of M2 and M3 | the commit message names the break; the reviewer's note is in the PR |
| **Clashes with other sessions' feature work in the same services** | Announce to all sessions which service is being restructured; one service per PR; short-lived PRs; open PRs of others on that service merge first | every service PR | the announcement before the lane starts; no open foreign PR on the service's paths |
| **Stopping halfway** | Every PR stands on its own, leaves main releasable and is worth having if nothing follows (the column in 6.1); none is flagged (6.1) | all PRs | each PR text states what it is worth if it were the last |
| **Syntakt audio is not covered by the emulator** | One short hardware check with Em after M-B, batched with the other pending hardware checks | M-B | Em's check of: a machine shot sound plays on the Syntakt and a project with it loads; the machine page turns and draws; the machine list order is unchanged; an unloaded module leaves the stock machines intact; fx is not offered on the Syntakt |

## 9. Decisions needed before each wave

Part E numbers; **blocks** means the wave cannot start without a yes. Em's approvals of 2026-12-16: AGREED as recommended: decisions 11 (amended: no `Collection` trait; identity, allocation, backing and transaction are framework), 13 (size budget stop rule), 19 (new shared crate), 20 (Syntakt lfo absent by `[targets]` with an explicit capability), 23, 24, 25 (W0 landing with shrinking baselines), D-A (read through a recorded fixture now, port later), D-B / 14 (LFO pilot first), and the failure-path behaviour changes of plan table 5.3 as a list. Still OPEN: 15 and 21 (needed before W3), 18 (before M5), 22 (after MR1), 4 and FH0 (fx). All other decisions stand as written.

| Before | Decision | Blocks |
| --- | --- | --- |
| W1 | **19** home of the shared pieces (the shared crate) | **X1, X4** |
| W0 | **23** the template is the one to copy (T0 edits the template; the two docs stay unchanged until yes) | T0's docs only |
| W0 | **24** `services/bitmap` as a leaf in place | T0's list |
| W0 | **25** the lint rules with shrinking baselines (including the early landing of LR) | **LR** |
| W0 | **13** the budget as a stop rule | G2's compare |
| W1 | **11** (amended) no `Collection` trait; framework identity, allocation, backing, transaction | **X1** |
| W0 | **20** lfo on the Syntakt: absent by `[targets]` with an explicit capability | **PC1**, L2e |
| W0 | **D-A** the Python reader of `DKRT_ASSIGN`: read through a recorded fixture in place or port with `pk_dkrt_boot.py` | MR1 (recommend: read through a recorded fixture now) |
| W1 | **14** the order amended: Part E decision 14 puts L2 in the last batch and the pure moves in four parallel PRs; this plan runs the LFO pilot first and folds pure moves into service PRs (**D-B**) | **W1** |
| after PI1 | Em's review of the pilot's measured costs | **M-A** |
| after MC1 | Em's review of the machines checkpoint | **M-B, M-C, F-A, S-A, C-A** |
| W2 machines | **22** `DKRT_ASSIGN` layout (after MR1: only our tools read it); **18** (a or b) | M2; **M5** |
| W2 fx | **4** one fx MINOR (agreed); FH0 result | F6's turn half |
| W3 | **15** the visible fx send refusal; **21** the project ID-binding warning | **B1, B2** |

## 10. Status

Parked until the review in section 11; no lane is open.

Update this table in every PR. Values: not started, in progress, in review, merged.

| Step | PR | Status |
| --- | --- | --- |
| G1 to G5 | W0-A | not started |
| X3, T0, LR, PC1 | W0-B | not started |
| X1, X2, X5 | W1 | not started |
| X4 | M-A | not started |
| MR1 | W0-C | not started |
| L1, L2a to L2e, PI1 | W1 | not started |
| M1 to M4 | M-A | not started |
| MC1 | stop for Em (after M-A) | not started |
| FAC1 | M-B | not started |
| M5 | M-C | not started |
| F1 to F4, FH0 | F-A | not started |
| FH1 | F-B | not started |
| F5, F6 | F-C | not started |
| S1, S2 | S-A | not started |
| SQ1, SH1, PJ1, TC | C-A | not started |
| B1 | F-C or standalone | not started |
| B2 | C-A or standalone | not started |

## 11. Independent review

For a reviewer who did not write these documents. The two reviews so far (2026-12-16) were briefed by the session that wrote the plan. Check claims against the code, not against these documents. Read this plan first, then [service-shape](../design/service-shape.md) and [domain-model](../design/domain-model.md).

1. **Is it worth doing?** 12 PRs and 10 device proofs, mostly to make later work easier, with few changes a user sees. Which planned feature gets cheaper, and by how much?
2. **Is there a smaller version?** For example: fix the silent lfo failures (range fallback, eviction, ignored save result) and the duplicated ID code, then stop.
3. **Is lfo the right pilot?** It is the safest service, but it does not test device facets, knob turns, page drawing, DSP voices or the Syntakt.
4. **What is speculative?** Every piece with no user today: name it, and say what it would cost to add it later instead.
5. **What does it delay?** Feature work that must wait, or be redone, while a service is restructured.
6. **Are the size, test and gate numbers right?** Most are estimates [est]; measure the cheap ones.

Outcome: go, go with a smaller scope, or drop, with the reason and the evidence. The decision is Em's. Record it in the status line at the top of this file.
