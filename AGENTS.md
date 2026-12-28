# digikit: agent instructions

Reverse engineering and emulation of the Elektron Digitakt II and Digitone II, with a ColdFire MCF5441x CPU and SHARC+ DSP, for desktop and browser (Wasm).

Use **DT2 OS 1.17** and **DN2 OS 1.12** for analysis, patches, tests and reported addresses. DN2 1.11 remains a patch port for patchkit; the health proof runs on DN2 1.12 and DT2 1.17. Analysis and reported addresses stay on 1.17/1.12. DT2 1.16 and older images are references only: resolve their addresses on the current image before use. Patchkit anchors resolve by hash through `ports/`.

Start with [README.md](README.md) for setup and the newest `docs/handovers/HANDOVER-*.md` for current work. Detailed guides: [principles](docs/PRINCIPLES.md), [engineering](docs/ENGINEERING.md), [layout](docs/LAYOUT.md), [testing](docs/TESTING.md), [regression acceptance](tests/regression/README.md), [instrumentation](docs/INSTRUMENTATION.md), and [findings index](docs/FINDINGS.md).

## Directory map

```text
apps/
  desktop/          Native workbench app and UI
  web/              Browser app and module gallery
packages/
  emulator/         ColdFire/SHARC engines and control daemon
  patchkit/         Firmware patching and module packaging
  chain/            Signal path of a device and the pure decision of where an effect goes (crate dkchain)
  control-client/   TypeScript daemon socket client
  devices/          TypeScript registry of devices/*.toml
  dkcontrols/       How a knob turns: curves and per-knob motion state
  dkglyph/          Glyph authoring, checks and preview
  dkprof/           Profiles: the dk.profile artifact and its aggregates
  dkstories/        Renders the SDK component stories on the host
  runtime-abi/      Compares the runtime's interface between two commits
  target/           The layer between a test or the workbench and one connected target
  patchkit-*/       The parts of patchkit: firmware, object, contract, build, module, apply, gen, wasm
  workbench-core/   Code shared by the site and the desktop app (src, ui) and the NodeHost
  dk-session/       TypeScript SysEx session layer
  test-support/     Shared test fixtures and helpers
  dkupload/         Rust upload protocol
  dkports/          Port lockfile types and the one Rust reader of ports/
  dkpatchrecord/    The patch record DKPR of a patched image: its format and the one reader (below patchkit; the emulator's boot reads it)
  dkbs/             Boot screen format, player and authoring CLI
  dksample/         WAV, native sample format and hashing
  dkdecl/           The declaration folder sdk/decl/ and its one Rust loader
  dkheader/         Header table of a .dks/.dkm (the one implementation of the format) and the needs inferred from a file
  sharc-rig/        SHARC-only call harness on the generated native core (Rust)
  sharc-rig-kit/    TypeScript kit on the rig: machine and effect rigs, conformance cases and report
  signal/           Pure audio analysis on sample arrays (level, onset, tone, pitch, FFT, WAV); see its README
  (others)          Not listed here; look in the folder
runtime/            Runtime core, platform modules and digikit menu
services/           Service crates and their loadable .dks modules
modules/            Content modules by kind and module ID (kind/author/name)
sdk/                Module contracts and headers
  sdk/decl/         The module contract: one TOML file per concern, imports per provider (read by one loader per language)
devices/            Device profiles
ports/              Firmware ports, declarations (fw/) and generated bindings (bindings/)
tests/              Python and native tests by owner
  regression/       TypeScript device acceptance tests
tools/              Analysis, build and development tools
docs/               Guides, findings, plans and handovers
firmware/           Ignored firmware inputs
out/                Ignored generated artifacts and run outputs
```

## Core rules

- Preserve user work and follow session instructions for branches and commits. Commit verified work at useful breaking points; changes to `main` go through a PR.
- Commit messages follow Conventional Commits ([commits](docs/COMMITS.md)); the commit-msg hook and CI check them.
- Never commit firmware or derived material: `firmware/*.syx`, `out/`, `apps/web/.local`, card images, or users' sample audio.
- Never name, copy or quote the vendor DSP toolchain or its files. Cite public manuals listed in [SHARC sources](docs/sharc/SOURCES.md).
- Put results in `docs/findings/`, one topic per file, indexed from `docs/FINDINGS.md`; handovers describe ongoing work. Marks: **[V]** verified here, **[D]** measured or read once, **[O]** open, **[C]** corrects an earlier claim. Before marking [V], a second agent must check against image bytes. An empty caller list does not prove dead code.
- Before work likely to take more than a day, state payoff and confidence; recommend stopping when they are weak.
- Device facts come from `devices/*.toml` ([device data](docs/design/device-data.md)); code branches on `[capabilities]`, never on a device name. The ast-grep rule `tools/lint/rules/no-device-branch.yml` fails a new branch in product code.
- Use static evidence first. Bound emulator runs with `--limit` or `--seconds`. Stop only your own PIDs or run directories; never use `pkill` or `killall` on emulators.
- For performance claims, give the ceiling first, then one paired A/B using `tools/devtools/coupled_ab.py`. Host instruction ratios (`cpu.dsp_thread_insns_per_audio_s`, `sharc_matrix` `insn_ratios_B_over_A`) repeat within 0.02% on a busy host: use them to judge path-length changes, and keep the paired timing A/B as the final check. `tools/devtools/sharc_cells.py` produces these counts, parity and exit tables for two binaries. A generated-core or transpiler change is compared by giving each label its library: build the B library with `verify_build cores` from the B gen dir (or point at one) and pass `--env B:DIGI_SHARC_CORE_LIB_<DEV>=PATH` to `coupled_ab.py`, `sharc_cells.py` or `sharc_matrix.py run`; without it both labels load the same stored core and the tool prints "both labels use core <key>".

## Design rules

The short form of [engineering](docs/ENGINEERING.md); read it before you design or review a change that adds behaviour or state.

- Each piece of state and each lifecycle has one owner, named as a noun, with private state and verb methods. Name the owners before you write code.
- Operations are safe to repeat, and a failure leaves the state as it was.
- Fix the model, not the symptom: no compensating flags, retries or caller-side special cases.
- One implementation per format and rule. Generalise at the second real use, and remove the path you replace.
- Keep decisions in plain code with effects passed in, so that host tests run them over fakes.
- Measure before you explain a bug or optimise. Report what is verified and what is not.
- Stop and ask when a design choice is open, or when a change affects sound, a public contract or the safety of a device or user data.

## Checks

Tests come in three levels, split at the firmware line ([testing](docs/TESTING.md) "Test levels"):

| Level | Rule | Command |
| --- | --- | --- |
| `test` | Unit: no built artifact beyond the code under test, no firmware, no emulator | `mise run test` (with lint, format and types) |
| `integration` | Real built artifacts across a seam (assembly, wasm, the SHARC rig), no firmware | `mise run test:integration` |
| `e2e` | Boots firmware on the emulator; `dsp: 'link'` by default, `sharc` only with a reason, `zero` for no-DSP behaviour | `mise run test:e2e` |

Four steps, no judging which tests to run:

1. **Iterating:** `mise run test:changed`. It runs the affected lint, type and format tasks and the changed projects' own quick tests and contract suites, leaving the other affected ones to CI (`mise run test` runs them all; a one-line pass, or the failures), and prints the merge gate's primary-device command (only under 10 runs; preflighted, not run). Fix what it reports. Its `rig preflight` line must show 0 problems. Its `integration` line names the affected integration tests it did not run (information); run its command at a milestone.
2. **Named device runs:** while the code changes, run at most 9 named device tests. A by-eye `dk:dev` check is no proof.
3. **Device gate:** finish the code, merge main, push, green CI; then `mise run test:all` once ([testing](docs/TESTING.md) "A big device run"). After a failure rerun the failed tests, fix, then one last gate. Quote its selected and skipped lines in the PR. `test:plan` runs nothing; `test:full` only when Em asks.
4. **Merging:** `main` takes merges only through GitHub's merge queue; there is no merge slot. Once the device gate is green and Em has
   approved, run `gh pr merge N --auto` (no merge method: the queue sets it) and check it entered the queue:
   `gh api graphql -f query='query{repository(owner:"ElekLabs",name:"digikit"){pullRequest(number:N){isInMergeQueue}}}'`. If main
   moved since the gate, merge `origin/main` into the branch and, in the lane that ran the gate, run `node tools/nx/gate.mjs --tier merge --explain --reprove-from`
   (the gate records its exit status in `outcome.json` beside `selection.json`; the option takes the newest passed device gate that is an ancestor of HEAD,
   or `--reprove-from <commit>` for one named commit that has a passed gate record, never the PR's merge base): its `cache rerun` lines are the device tasks to re-prove, the `cache hit` and `reproved by the gate` lines need nothing ([testing](docs/TESTING.md) "Merge queue"
   step 4). What decides is the task's Nx key as the gate computes it: the task's own inputs, the production inputs of the projects it
   depends on, and the bytes of the outputs of the tasks it depends on (images, objects, daemons, patchkit). So a source change in a crate
   that every image build reads (patchkit, dkcontrols) re-keys every device task. A lane with a cold cache, or without the builds, lists
   every task as rerun;
   after merging main into the branch, rerun `mise run test:integration`. Before merging a change to a shared interface
   (runtime ABI or version, SDK headers or `sdk/decl`, ports or device data, `packages/dk-session`, `packages/test-support`, the emulator),
   tell the other sessions. Design: [merge workflow](docs/plans/merge-workflow.md).

The per-work targets for a single project are in [testing](docs/TESTING.md) "Which check for which change".

Rules:

- Name at most 9 device tests; no `test:all` while iterating, no test directories, no `--all-affected`, no `--skip-nx-cache` to rerun a failure. When a selection is wider than the change can reach, fix the project inputs and edges instead. `tools/devtools/hooks/agent-guard.mjs` blocks the common mistakes. A run of more device test files than `fanOutLimit` (25) needs Em: `--wide` asks Em for a click in every session. Before you ask, narrow the shared input that the gate names; a selection wider than the change can reach is a bug.
- While another session or an audit has the machine (`out/device-window` exists), run only `node tools/nx/gate.mjs --level test`.
- Do not repeat passed checks without a new change or an unresolved concern.
- An "undeclared artifact" error means fix the test's record (modules, aliases, sources), never the test.
- Code moves and renames merge on static proof: the moved-lines check (`node tools/nx/moved-lines.mjs --strict`) plus the ledger (`mise run test:ledger` before and after, then `--diff`). A change to targets or gate rules also replays `mise run test:plans` and diffs ([testing](docs/TESTING.md) "Test ledger").
- Before/after device proof of a refactor records `DIGI_TRACE=<dir>/` on both sides and compares with `node tools/devtools/trace_compare.mjs BEFORE_DIR AFTER_DIR`.
- Each assertion sits at the lowest level that can see it. A device test asserts only what the firmware or hardware shows, and its record names that reason.
- A device-test wait ends on a firmware event or an authoritative readback of the exact state; never on a settle, a proxy or a duration ([testing](docs/TESTING.md) "Rules for tests and the gate"). A flaky test is fixed to wait on an event, never given a longer timeout or a retry.
- Tests test our behaviour: never tooling, task wiring, layout, CLI text, generated-file freshness, constants or data against themselves, or third-party behaviour. Such checks are gate commands.
- A PCM pin is set from a numeric report of the captured signal, never from a hash alone; a change in how a module sounds goes to Em.
- Before changing `cache: true` or a target's inputs, read [testing](docs/TESTING.md) "Nx cache".
- When you work in an area, put its device tests beside the code they prove: a topic folder in that project's `tests/` with its own small `project.json` (example: `packages/emulator/tests/daemon`). Move what a host or assembly test can prove down a level first, with the same assertions and real code on both sides of the call. Keep every reference that selects the test today (`runtime-areas.json`, the basic device check) pointing at the new path. If it doesn't fit your PR, leave it and say so in the PR.

The full rules (selection, keys, device test records, helpers, fixtures, fakes) are in [testing](docs/TESTING.md) "Rules for tests and the gate".

## Development and analysis

Iterate with `dk:dev` ([testing](docs/TESTING.md) "Fast iteration"; it runs DSP mode `link`, no DSP code: `--dsp sharc --why TEXT` only for audio, a word the DSP writes, or DSP crash or timing), and debug one device test with `dk:dev --test FILE` (kept daemon), not with harness runs or fresh boots; run the harness once for the proof. Respect the layers in docs/ARCHITECTURE.md; `mise run check:layers`. Prefer existing tooling and shared helpers over custom runners or wrappers. Use fast unit tests for logic and integration tests for real boundaries. New host/device scenarios use TypeScript/Vitest; analysis, decompilation and devtools use Python. Avoid unrelated refactors.

Code layout: one file per concept, named after the noun it owns (`queue.rs` holds `Queue`; its methods are the verbs). `lib.rs` and `mod.rs` hold only the module doc, `mod` lines and `pub use` exports. When one type's behaviour grows, split it by behaviour into a folder of `impl` blocks (`queue/push.rs`, `queue/drain.rs`). A type two owners share gets its own file named after it; no `types.rs`, `utils.rs`, `common.rs`, `helpers.rs` or `misc.rs`. State is private: no `pub` fields; other code changes state through the owner's methods (`pub(crate)` inside a crate). Unit tests sit beside the code (`#[cfg(test)] mod tests;` with `<file>/tests.rs`); crate-wide tests go in `tests/`. A file over about 400 lines usually holds two concepts. Split a type into a folder of verb files only past about 400 lines, and name each file after the methods it holds. C follows the same rule: one `.c` and `.h` pair per concept.

A PR that adds or changes a tool a developer runs documents its use in the tool's owning doc (commands that work from a clean checkout, expected output) and links it from docs/DEVELOPMENT.md.

The desktop UI and the site keep no module-level state: they build an app object at startup and take the Host, `KeyValue`, `BlobStore`, `WorkerFactory` and `WasmSource` as arguments, so a test gives fakes ([DEVELOPMENT.md](docs/DEVELOPMENT.md) "Host and EmuRpc", "The app object", "WorkerFactory"). oxlint fails `invoke` outside `tauri-host.ts` and `localStorage`, `indexedDB` or `new Worker` outside `storage.ts`, `blob-store.ts` and `workers.ts`. Code below the apps (`packages/`, `modules/`, `tests/regression/`, `tools/`) imports no app: oxlint fails an import of `apps/`, `@digi/web` or `@digi/desktop`.

The emulator hosts (`digi-emud`, `coupled-run`, the app) hold no generated SHARC core: each device's core is a library from the shared store, named by `DIGI_SHARC_CORE_LIB_DN2` / `_DT2`. Every launcher (`native_emu.py`, `coupled.py`, `sharc_cells.py`, `verify_build daemons`, Vitest `coreLibEnv`) provides them; for a hand-run host use `uv run python -m tools.devtools.verify_build cores [--env-out FILE]`. Hosts build into the no-core target dir (`node tools/nx/rust-env.mjs -- cargo ...`); use `--gen` only for what links `sharc-gen` (`sharc-core-lib`, unit tests of `sharc-peer` and `sharc-native`, `sharc-rig`, the browser core). A DT2 run reads the region lists with the `_2` suffix (`SHARC_FAST_REGIONS_2`). Details: [emulator README](packages/emulator/README.md) "Core libraries".

Run Python tools from the repository root as `uv run python -m tools.<owner>.<module>`. Import through `tools`; never modify `sys.path`. Child tools use `[sys.executable, "-m", ...]` with `env=tools.python_env()`. Find tasks with `mise tasks` and options with `mise run TASK -- --help`.

Use existing database helpers before one-off queries: `tools/coldfire/cf.py` and `tools/sharc_dev/sharc.py`. Read dumps first. Ghidra uses one JVM per project and language `68000:BE:32:ColdfireEMAC`; check apparent missing callers with `tools/coldfire/refscan.py`.

SHARC instruction semantics belong only in `tools/sharc_dev/sharc_core/`; trace/run tools are drivers. Changes there or in `tools/sharc_dev/sharc_transpile/`, `tools/sharc_dev/sharc_transpile_infer.py`, or `tools/sharc_dev/sharc_rsgen.py` change `CORE_FINGERPRINT` and require costly regeneration. Back up each generated directory, regenerate DN2 and DT2 using `out/native/{dn2,dt2}-audio/gen/PROVENANCE.txt`, and regenerate the shared core with `mise run gen:core`.

Builds and benchmarks use `tools/devtools/benchlock.py`. `coupled_ab.py`, `native_pgo.py`, `sharc_regionbench.py`, `pk_modcheck` and the scenario runner already take the lock, and SHARC emulator tasks and cargo builds take it themselves (`tools/nx/bench-lock.mjs`); do not wrap them again. Builds share N slots (`DIGI_BENCH_SLOTS`, default 4; [testing](docs/TESTING.md) "Benchlock slots"). Launcher outputs in `out/native/target/*/pgo-use` are reserved; experiments use another `DIGI_EMU_PGO_VARIANT`.

## Sub-agents and reports

One agent per step with a self-contained brief: branch, files, exact checks, and named device targets (change -> test), never tags. Resume an agent only for a one-line follow-up; after a rebase or a review round start a fresh agent. Project agents live in `.claude/agents/` (`lane-worker` for implementation lanes, `coder`, `scout`, `reviewer`).

Report contract, at most 200 words: Result (one line); Commits (hashes); Checks (target: pass/fail); Device runs (targets, minutes); Open items. Details belong in commit messages and the PR text. A reviewer reports ranked findings with `file:line` and a failure scenario, at most about 300 words.

Read failures, not logs: use the gate's failure summary or the failing task's error block; never print a whole Nx terminal output or run log.

Wait on firmware events (`packages/dk-session/src/runtime-events.ts`) or emulated time. A flaky timing test is fixed to wait on an event, never given a longer timeout or a retry.

## Worktrees

A new lane per branch is the normal way for parallel native edits or long measurements (`tools/devtools/lane.sh NAME [BASE]`); small edits and reading stay in the main tree. kache supplies compiled crates, so a lane rebuilds only what it changes (patchkit at a built commit takes about 25 s). Lanes share artifacts and the virtualenv: do not change Python dependencies there. Use a separate dev-server port per lane.
Each lane builds into its own `dist/native-target/`. Keep one cargo target per lane; run `cargo check` before a long build. `tools/devtools/lane.sh --prune` removes merged, clean, unused lanes at once, with their `out/runs/lanes/NAME` and Herdr space (`--dry-run` first).
