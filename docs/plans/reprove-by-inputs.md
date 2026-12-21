# Re-prove after main moves by Nx inputs

Status: done 2026-12-21 (Em approved: measure first, then delete). `overlap.mjs`, its test and `SHARED_INTERFACES` are deleted and the docs point at the gate's `--explain` list. What this proves is correctness and no hand-kept list; it does not prove shorter lists (section 9, "What is shown and what is not"). Sections 1 to 8 are the proposal as written, with the size claims corrected; section 9 has the results. Direction from Em: convention over configuration, idiomatic Nx, no new custom rules; file moves, renames and small changes are acceptable.

Marks: **[V]** verified here, **[D]** read or measured once, **[O]** open. Numbers carry one more mark: *measured* (a built lane), *bound* (a lower or upper bound from unbuilt worktrees) or *argued* (from reading the inputs, not run).

## 1. Problem

AGENTS.md step 4 and [TESTING](../TESTING.md) "Re-proving after main moves" ask for a re-proof when what landed on main since a PR's gate "overlaps" the PR. `tools/nx/overlap.mjs --gated SHA` computes it from two hand-kept notions:

- Same project: a file's owner is the deepest project root (`ownerOf`, [D] overlap.mjs:44-45 via device-owners.mjs). Two changes in one project overlap, whatever they touch.
- Shared interface: the 11 paths of `SHARED_INTERFACES` (overlap.mjs:13-25). One touch on main reaches every project the branch changes.

When either holds, every device target of every branch project is named (overlap.mjs:50-51). The rule never asks whether a named task reads a file that moved. Example [D, from the mapping run; the #1354 measurement in section 9 shows the list was not as short as this suggested]: #1349 changed only `runtime/core/build/*.dko.prov.json` and host-side `sdk/stories/*`; overlap named 196 device tasks for #1354. No device task reads a provenance sidecar (`production` in nx.json:133-140 and `NOT_BUILD_NAMES` in not-build-inputs.mjs:15 leave `*.dko.prov.json` out), and goldens under `sdk/stories/golden/` are host-side [D].

The list also has two drifts. It is a second copy of what the device task keys already say: `device-test-keys.mjs` lists the port folders, `sdk/decl`, `abi.toml` and `memory.toml` as reads of named test helpers [D], and `dist/daemons.json` carries the emulator sources by `emud-key.mjs` [D]. A new shared path needs a third edit, which nobody makes. And overlap is only documentation: no CI or queue hook calls it [D].

## 2. The rule

A device task is re-proved when its Nx key on the head with main merged differs from its key on the gated head, and the gate selected it for the branch.

Both clauses already exist as tools:

- "The gate selected it": the gate's selection from the branch's own diff against main (`test-subset --gate`; every selected task is one the branch reaches). After merging `origin/main`, the selection is recomputed on the merged head, so a task main alone reaches is not in it.
- "Its key differs": `tools/nx/task-hash.mjs --tasks A,B,...` gives each task's exact Nx hash on the checked-out head, and `cache-status.mjs` labels each selected task `hit` (that key is in the local or remote Nx cache, so a run with identical inputs passed) or `rerun`. Only successful runs are cached, so a hit is proof of the same inputs, green [D, TESTING "Merge queue" step 4 says so].

So the command is the one step 4 of "Merge queue" already prints, run in the gating lane after `git merge origin/main`:

```sh
node tools/nx/gate.mjs --tier merge --explain     # per selected task: cache hit | cache rerun, the totals, minutes of the reruns only
```

The re-prove list is the `rerun` lines. The tool asks Nx and holds no list. How Nx hashes dependencies here [D]: a task key is its own inputs plus, for `^production` inputs, the production inputs of the projects it depends on, plus the bytes on disk of the declared outputs of its `dependsOn` tasks (`dependentTasksOutputFiles`, `transitive: true` for the device runs: images, objects, daemons, `dist/bytes/*.key`). The hash of a dependency task itself is not mixed in; its outputs are. So a key needs a built lane to see a dependency change, and a source change in a crate that those builds read moves their outputs and so every key below them. The key is what the plugin computes from the task's inputs (`device-tests.mjs`, `device-test-keys.mjs`, `dependsOn` outputs), so a path becomes an interface by being an input, not by being named in a second place. Differences from today:

- An unrelated edit in the same project (a doc, a unit test, a sidecar, a host file) moves no device key, so no device task reruns. This holds only when the edit reaches no source of a task the device run depends on: a crate that every device image build depends on (`patchkit`, `patchkit-module`, `dkcontrols`) re-keys every device task, whatever the edit.
- A change to a shared path that a device task reads moves that task's key. Through the dependency tasks it also moves the key of every task that depends on them. The test of the rule is the one the ledger already believes: "same key means the same inputs (code, firmware, tool binaries, device data)" (TESTING "Merge queue").
- A missing or unhealthy remote cache reads as empty, so a lookup failure over-reproves. It never skips a proof.

`overlap.mjs` is replaced by this existing command: delete `overlap.mjs`, its test and `SHARED_INTERFACES`. The interfaces become inputs through the graph: the targets depend on the build tasks that read them (`dependsOn`: images, core objects, daemons) and key the files the tests read by import or by path (`TEST_READS`, the `reads` table in `device-test-keys.mjs`). Whatever of the 11 paths is not an input of any task is, by the same fact, no interface of any task, which section 3 checks per path.

Where this differs from the old rule, and what it does not cover:

- The old rule also ran in a lane with no cache (a fresh clone, a reviewer): the key must then come from the remote cache. [O] How often the remote cache holds the gated head's keys (the gate publishes them? `remote-cache.mjs`) decides whether a different lane gets hits or reruns everything. The safe direction is over-reproof; measure it in step 1.
- A task whose key changed only by dependency outputs (a rebuilt object that is byte-identical) does not rerun: the key hashes the output bytes, not the build task [D, task-hash `dependentTasksOutputFiles`].
- `test:integration` after any merge of main stays (AGENTS.md step 4); it is not device proof.

## 3. Conventions that make inputs right by location or name

The rule is only as good as the inputs. Each shared path of today's list is checked by one command that exists: touch the file in a scratch lane, run `node tools/nx/task-hash.mjs --details` for one device task before and after, and `--diff A B` (task-hash.mjs, [D]). A path whose touch moves no key of a task that reads it is a gap. Fix the input, never the rule.

| Today's interface | Is it an input of a device key now? | Convention or move |
| --- | --- | --- |
| `packages/emulator/` (crates, no root `project.json`; each crate is a project: engine, control, coupled, ...) | Yes, through `dist/daemons.json` ([D] device-test-keys.mjs:201-204, emud-key.mjs). A task that does not start a daemon has no emulator input, which is correct. | No move. Drop the entry. [O] Confirm a SHARC-only change moves `dsp: 'sharc'` keys only (device-tests.mjs `DAEMON_NODSP_HASH` suggests so). |
| `ports/` (no project) | Yes by explicit globs: `ports/*-*/**/*.toml` (own device only), `ports/fw/**` for tools that read them ([D] device-test-keys.mjs:62-71); the effect reaches the rest through the built image digests. | No move. A `ports/project.json` is not needed for keys; add it only if the audit finds a read the globs miss, because it changes who owns `ports/*` for the ownership selection (device-owners rules 1-2 come first, so it is safe, but it is a change to a shared path). |
| `devices/` (project `devices`) | Yes: `devices/**/*.toml` (full key) and per-device image digests (narrow key) [D]. | No move. |
| `runtime/core/abi/`, `abi.toml`, `include/` | `abi.toml` is a listed read of `synth.ts` [D]. The rest reaches tests through the core objects (`CORE_OBJECTS`) and the image digests; `include/` is also read by `hostCIntegration` in nx.json. | No move expected. Audit with the touch check; if `core/runtime` does not list `runtime/core/abi` in its `buildSources`, add the folder as an `inputs` entry of `core/runtime`'s build target (`project.json` or `modules.mjs`), the one convention for "the project reads these files". |
| `packages/runtime-abi`, `dk-session`, `test-support` | Yes: the TypeScript import closure of each test file is a key input (`ts-imports.mjs`) [D]. A helper that more than `fanOutLimit` tests import is a "foundation" and keys through the group's check ([D] config/gate.json). | No move. |
| `sdk/include`, `sdk/decl` | `sdk/decl/version.toml` and `imports/*.toml` are listed reads; headers reach tests by the objects that include them [D]. | No move. Audit as above. |

Generated files and records. One convention, by name, because an Nx input is a glob and cannot read the `@generated` marker inside a file ([D] generated-file.mjs reads the first 5 lines, only the formatter uses it):

- A file that only records how something was built or what it was judged against is no build input: provenance sidecars (done: `*.dko.prov.json`), lint and contract baselines (`config/*baseline.json`: inputs of lint tasks only), golden story renders (`sdk/stories/golden/**`: host-side). Name them with one suffix family in the existing `NOT_BUILD_NAMES` list (not-build-inputs.mjs:15) and `production` (nx.json:133-140): extend with `*.golden.*` only if the goldens are renamed; today they are a folder, so add the folder glob `**/golden/**`. Files to move or rename: none for provenance; for goldens, none (a folder glob suffices). [O] Confirm no device test reads `sdk/stories/golden/`.
- A generated file that a build consumes is a real input and stays one: when its content changes, the key must change (`runtime/core/build/gen/*`, `sdk/include/dk/*/gen/*`, `ports/bindings/*`, `packages/wire/src/gen`). Excluding them would trade a few extra reruns for a possible missed re-proof. A generator freshness check (for example `gen:modules --check`) already keeps them in step with their sources. So: no exclusion, no move.
- The `@generated` marker keeps its one job (formatter). The plan adds no reader of it.

Who must be told for each change: edits to `nx.json`, `not-build-inputs.mjs` or a project's `inputs` change cache keys of every session's lane (a key-only change is no reason to rerun, TESTING "Merge queue" step 4, but a session mid-gate sees reruns). Tell the other sessions before the PR merges, as AGENTS.md step 4 asks for shared interfaces; this plan changes none of their sources.

## 4. What is deleted, what stays

Deleted:

- `tools/nx/overlap.mjs` (105 lines) and `tools/nx/tests/overlap.test.mjs` (54 lines): 159 lines. It is a test of tooling wiring plus a list, which AGENTS.md "Rules" forbids [D].
- The "Re-proving after main moves" section of TESTING (about 8 lines) and its shared-interface list; the `overlap.mjs` line in DEVELOPMENT.md:330; the `overlap.mjs --gated` sentence in AGENTS.md step 4.
- Item 1 of [merge workflow](merge-workflow.md) (the overlap rule) becomes a pointer to this plan once done; the [test impact analysis](test-impact-analysis.md) background paragraph that quotes the overlap rule gets the same pointer. TIA is narrower still (line and file level maps); the key rule is the cheaper first step and removes most of its motivating cost, which TIA's own open question on payoff may use [O].

Stays:

- `gate.mjs --explain`, `cache-status.mjs`, `task-hash.mjs`: they are the rule.
- The ledger and `test:plans` (TESTING "Test ledger"): they prove target and selection changes. The one new item is a sample: re-prove lists per recent merge (section 5).
- `test:integration` after merging main; the merge queue; the read audit (`read-audit.mjs`): it is how a missed input shows up (section 6).

Net: about -170 lines of tooling and doc text, no new rule, no new list.

## 5. Proof

A before/after replay on recent merges, kept out of the tests:

1. Take the last 8 to 12 merges of `origin/main` (the same sampler as `test-plans.mjs`, which builds a synthetic gated head X and merged head Y per merge without a checkout, [D] test-plans.mjs:1-14).
2. For each, "before" is the `overlap.mjs --gated X --main Y` list; "after" is `cache-status` over the gate's selected tasks hashed on Y against the keys on X (`task-hash.mjs --tasks`, run once per head; a task key equal on both is a hit). A one-off script in `tools/devtools/` that prints both lists and their sizes, run by hand and not committed under `tests/`. If `test-plans.mjs` gains the lines instead, it is one sample file kind beside the plan files, replayed by `--diff` after every later change to targets or inputs; this is the cheaper way to keep the proof, but it widens `test-plans.mjs` (290 lines now). [O] Em's call.
3. The #1349/#1354 case must give a short list: no device task that reads neither a provenance sidecar nor a golden. Expected: zero to a few, which the replay prints with the input that moved (`task-hash --details --diff`).
4. A missed-input check: for each of the 11 old paths, a touch in a scratch lane moves the key of at least one device task, or the path is shown unread (step 1 of section 7).
5. A reviewer (sub-agent) reads the diff and the replay before the PR, per the reviewer rule.

No unit test of the tooling: the deleted overlap test goes; `cache-status.mjs` already holds its small decision logic with a test.

## 6. Risks, payoff, confidence

- **A missed input skips a re-proof.** Today the broad list errs wide; the key rule errs exactly as far as the inputs do. Detection, in order of strength: (1) the passive read audit of the gate (`gate-read-audit.mjs` and `read-audit.mjs`: "file: device run: read PATH, what to edit") names a file a device run read that its key does not list [D, TESTING passive read audit table]; it covers only runs that executed. (2) The touch check of section 3, run once for the old 11 paths and once per new shared path. (3) `unowned` and `quiet` paths printed by the gate. Add no new mechanism; if (1) shows a gap after the move, the fix is an input, which the same rule then honors everywhere.
- **Different lane, cold cache.** Keys not found read as rerun: more work, never less proof.
- **Keys depend on build outputs** ("outputs of dependency tasks are read as they are on disk", task-hash.mjs): `--explain` needs the lane's builds, as step 4 already assumes.
- **A key-moving change to shared inputs** (`nx.json`, `not-build-inputs.mjs`) invalidates every lane's cache once: the same cost the repo already pays on any such edit.
- **Payoff.** Proven: the rule is correct where the old one was not (#1336: the old rule named none and the keys of 13 tasks moved, bound) and it needs no list. Not proven: a shorter list. The one measurement in a built lane (#1354) gave 99 reruns of 104 selected tasks, because the dependency tasks moved (section 9). The list is as short as the dependency structure lets it be. Confidence: high that the rule is correct and cheap; low that lists shrink until the heavy shared crates are narrowed (section 9, next step); medium-low on the remote cache for cold lanes.
- **Size.** Mostly deletion plus the replay. Under a day.

## 7. Order of steps

1. **Replay and audit (no behavior change).** The one-off script and the touch check of section 3 on the 11 paths; the table of section 3 filled with results. Go or stop here: stop if the replay does not shrink the #1354 list, or if a path reaches no key but the old rule needed it.
2. **Input fixes the audit found** (the table's `inputs` additions, the golden folder glob if no task reads it): one small PR with the key-only note for other sessions. Test: `mise run test:changed`, the device-run line it prints, the replay again.
3. **Switch the docs and delete** `overlap.mjs`, its test, `SHARED_INTERFACES` and the doc sentences (AGENTS.md step 4, TESTING, DEVELOPMENT, merge-workflow, TIA pointers): a docs and deletion PR. Its proof is the replay lists in the PR text.

Steps 2 and 3 can be one PR when step 2 is empty. Each is a docs, tooling and input change with no device run of its own: the key change is the proof of itself (the replay shows the lists), and `test:all` before merge as usual.

## 8. Open questions for Em

1. The replay: a one-off script in `tools/devtools/` (not kept), or a new sample kind in `test-plans.mjs` (kept, replayed by every later change)?
2. Generated files that a build consumes (`gen/*`, `ports/bindings`) stay inputs here, so only records (provenance, baselines, goldens) are excluded. Do you want the stricter alternative: exclude consumed generated files and key their generator's sources instead? It cuts more reruns but trades safety for it, and needs every generator's inputs in the same project.
3. `ports/` as a project (`ports/project.json`): not needed by this plan. Yes or no, for ownership selection reasons of its own?
4. After the merge queue itself merges (GitHub's merge group builds `main` plus the PR), nobody runs the key check. Is CI's green plus the lane check before `--auto` enough, or should the queue's workflow run the rerun list? That is a separate plan.
5. Remote cache for cold lanes: is publishing the gate's passed keys to the remote cache as a standing part of the gate acceptable, so a reviewer's lane gets hits?

## 9. Results (2026-12-21)

Method. A one-off script, kept out of the tree (the worktrees had no builds, so every "key" number below is a *bound*, not a measurement), replays eight merged PRs of `origin/main` that had device gates (the gate selection of each PR's diff against its first parent, `test-plans.mjs`). For each: the old rule is `overlap.mjs --gated <PR head> --main <first parent>`, counting the device targets it named. The new rule is `task-hash` of the selected device tasks on the PR head (gated head) and on the merge commit, in two scratch worktrees with no builds on disk. Two readings, because keys that follow built outputs cannot be read without the builds: "key" counts tasks whose own Nx key differs (a lower bound: it sees raw inputs only, not the outputs of dependency builds); "graph" counts selected device tasks with any task in their dependency closure whose Nx hash differs (an upper bound: a rebuild with identical bytes does not rerun).

| PR | head to merge | old (targets named) | selected device tasks | new, key | new, graph |
| --- | --- | --- | --- | --- | --- |
| #1322 st-link-mode | 6dae25a65 | 66 | 23 | 23 | 27 of 27 |
| #1330 inferred-check | 7a85545c4 | 36 | 57 | 57 | 57 of 57 |
| #1325 heap-scrub | ecf7372e0 | 280 | 92 | 0 | 90 of 90 (one dependency, see below) |
| #1336 view-pool-rust | 7e367aa44 | 0 | 92 | 13 | 120 |
| #1323 trig-edit | 325d664b4 | 0 | 74 | 0 | 0 |
| #1334 menu-browser | 40e1f995a | 0 | 85 | 0 | 0 |
| #1339 zero-large | aa59b012a | 0 | 40 | 0 | 0 |
| #1341 route-fit | 9c94b5504 | 0 | 1 | 0 | 0 |

(The "selected" counts come from this checkout's gate on each PR diff; "graph" counts include the parent aggregate tasks of the Nx graph, so it can exceed "selected".) Of the last 14 merges, 11 were docs, tooling or key-only and selected no device task; #1349 (the example of section 1) selects none now.

What the table shows. All new-rule numbers are bounds (key: lower, graph: upper); the old-rule numbers are counts of what `overlap.mjs` printed.

- Where main moved something a device task reads, the new rule names it. #1322, #1330: main moved ports, images or modules and every selected task's key moved. #1336: the old rule said none (the PR and main touched different projects and none of the 11 paths) while at least 13 keys (a lower bound) moved on main's pack and image changes (`boot-restart`, `safe-mode`, `provider`, `reload`, `card-guard`): the old rule would have missed a re-proof the key rule asks for.
- The one task set the new rule is argued to drop is #1325 (the "0" is a lower bound from an unbuilt lane; the upper bound is 90 of 90): main added only `packages/test-support/src/dev/prelude.ts` (the `dk:dev` prelude), `docs/TESTING.md` and `mise-tasks.toml`; the old rule named 280 device targets because `packages/test-support/` is a shared interface. No device test imports the prelude (no `device-js` strip task or build task other than `plusdrive-format:cli` moved), and its key is unchanged. The argument that it is safe: the dropped runs read nothing that moved. `plusdrive-format:cli` moves because its inputs are broad; its output bytes (the plusdrive binary) do not depend on the prelude, so the device keys that read it stay equal in a built lane. The lane had no builds, so this is argued from the inputs, not shown [O].
- Cold or unbuilt lanes read as more reruns, never fewer (a task not found in a cache reads `rerun`).

Audit of the 11 old paths (section 3), one file touched in a scratch worktree, task-hash of 175 device tasks (the union of the replay's selections) and of the whole dependency graph of two device tasks, before and after. A comment appended to a TypeScript file is stripped from the `device-js` output, so TypeScript paths were touched with a real `export const`; the foundation row was checked on the provers by that touch.

| Old interface | Touch | Reaches a key? | Convention to add |
| --- | --- | --- | --- |
| `packages/emulator/` | `engine/src/card_additions.rs` | `digi-control:daemons` moves (guest key of the daemon); keys follow its bytes | none |
| `packages/emulator/` | `control/src/cardmirror.rs` | no device key: the guest key leaves host plumbing out on purpose (`emud-key.mjs` `guestKeyOf`), 8 keys read it directly | none |
| `ports/` | `dt2-1.17/mem.toml`, `dn2-1.12/mem.toml`, `st-1.42/mem.toml`, `fw/mem.toml` | own device only: 61 dt2, 91 dn2, 23 st; `fw/` 7 | none |
| `devices/` | `digitakt-ii.toml`, `syntakt.toml` | 55 dt2 / 23 st keys | none |
| `runtime/core/abi.toml` | append | 164 of 175 keys | none |
| `runtime/core/abi/` | `src/boot_path.rs` | build tasks of `runtime`, platform and the daemons move; 2 keys read it directly | none |
| `runtime/core/include/` | `dkrt.h` | every `build-objects` task moves; device keys follow the object bytes | none |
| `sdk/include/` | `dk/chooser/chooser.h` | 19 to 24 build tasks move; keys follow the object bytes | none |
| `sdk/decl/` | `dsp.toml` | 63 keys directly, 39 graph tasks | none |
| `packages/runtime-abi/` | `src/check.ts` | no device key: a TypeScript checker; devices see the ABI through `abi.toml` | none (drop) |
| `packages/dk-session/`, `packages/test-support/` | a real `export` in a foundation (`boot-report.ts`, `module-path.ts`) | the provers' keys (`boot-restart`, `safe-mode`) move; ordinary tests do not | none: this is the foundation rule below |

The foundation rule is a narrowing that the gate already applies to a PR's own change ([foundations](../TESTING.md#foundations): a file more than the fan-out limit of device tests import is held by the checks of the gate and by the prover runs, not by every test). The old rule re-proved every device task for a touch of `packages/test-support/` or `packages/dk-session/`; the key rule reruns the provers, the files each test imports (keyed one by one) and the foundations' host checks, which is the same proof the PR itself got. `workspace:device-keys` checks that every prover holds every foundation (passes in the lane).

No path needed an added input, so no `inputs` or glob change shipped. Open: whether to keep a sample of re-prove lists in `test-plans.mjs` (question 1): not done, the script stays out of the tree.

### What is shown and what is not

- Shown (measured in a built lane, or by the audit table): the key rule names a re-proof the old rule missed (#1336, a bound), and the 11 old paths need no added input. No list is kept.
- Not shown: that lists get shorter. The "0" for #1325 is argued, the "13" for #1336 is a lower bound, and the table's "key" column is a lower bound throughout. The "graph" column is the upper bound and is close to the whole selection for most rows.
- The size of a list follows from the dependency structure. A change to a crate that every device image build depends on (`patchkit`, including its size CLI, or `dkcontrols`) re-keys every device task. #1354 is that case: 99 reruns of 104.
- The lever that shrinks lists is narrowing those dependencies by convention (section below), not the re-prove rule.

### The #1354 case (gated head 77fd4cfac0, merged head 02766e01de)

`gate.mjs --tier merge --explain` in that lane reports 5 hits and 99 reruns of 104 selected tasks (the log lists each line twice). `task-hash --details` and `--diff` on both heads, for `core/runtime-reload-tests:test-device--reload--dn2` and its dependency closure (55 tasks), in a scratch worktree:

- The task's own raw inputs are equal on the two heads (one Nx hash). The reruns come through the tasks it depends on: all 36 `build-objects` tasks, `patchkit:cli`, `patchkit:device-images`, `patchkit:pack-verdicts`, `digi-control:daemons`, `sdk:check-generated`, the packs, `plusdrive-format:cli`. The source nodes that moved are `packages/patchkit/**`, `packages/patchkit-module/**` and `packages/dkcontrols/**` (the Rust files #1349 changed: `patchkit/src/size_cli.rs`, `patchkit-module/src/syspkg.rs`, `dkcontrols/src/{feel,input_event,lib}.rs`), which the build and daemon tasks name as sources.
- Not the cause: `Cargo.lock` (no moved node of `patchkit:cli` is the lock slice), the `*.dko.prov.json` sidecars (excluded by `NOT_BUILD_NAMES`), the goldens and `sdk/stories` (in no node of the closure), `packages/dkstories`.
- Why the device key follows them: a narrow key of a test that runs patchkit live holds `dist/bytes/patchkit-test-<device>.key`, one sha256 line per file the patchkit build read (its dependency file), and every device key holds `daemon-{build,test,guest}-<device>.key` and the image hashes. An edit of a patchkit source file moves the first for every such test, by design ("a live test follows what patchkit does", `patchkit-key.mjs`). So #1349 was not only sidecars, stories and goldens: it also edited patchkit and `dkcontrols` sources that device runs execute.
- Is it a real effect? `size_cli.rs` adds the `patchkit size` command, which no device test runs; it is in the key only because it is compiled into the `patchkit` binary and so listed by cargo's dependency file. `syspkg.rs` and `dkcontrols` are linked into the system package and the daemon: the bytes may or may not change, which only a built lane can show (the scratch worktrees have no builds). Not shown here, and the 5 hits are unexplained: their keys hold the same key files, so they were probably cached under another gated head.
- How the convention excludes the part that cannot affect a run: a command no device run uses lives as its own binary (`src/bin/<name>.rs` or its own crate), so cargo's dependency file for the `patchkit` binary does not list it and the key does not move. [O] Em's call: the move of `size_cli` is not made here. Until then the key rule over-reproves after any patchkit source edit, never under-reproves.

### Next step

Narrow the dependencies that re-key every device task: put `patchkit size` (and any command no device run uses) in its own binary, then repeat the #1354 measurement in a built lane and compare the 99 of 104. Em's decision; the evidence is the #1354 case above. `dkcontrols` sources that the system package and daemon really link stay inputs.
