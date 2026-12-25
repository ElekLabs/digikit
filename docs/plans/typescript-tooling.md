# Dev tooling in TypeScript

Status: the decision and the scope are agreed (Em, 2026-12-23); step 1a1 (`wb store`) is merged (#1473); step 1a2 (`wb log`) is in review. Owner: unassigned.

Em's rule: all dev tooling is TypeScript (or Rust where a crate already owns the concern). Python stays only for reverse
engineering (RE) and firmware analysis: `tools/coldfire`, `tools/sharc_dev`, `fw.py` and the analysis tools next to them.
This widens the decision of 2026-12-01 in [dk-dev-typescript.md](dk-dev-typescript.md) "Python lifecycle exit", which now
links here.

Rule for every step: one implementation per format and protocol. The step that adds the TypeScript owner also deletes the
Python path it replaces. Nothing runs twice, and no Python wrapper stays "for now".

## Scope

Em chose a small scope. We do the parts that break the rules today. The rest moves when someone touches it.

1. **Now, about 5 to 6 agent days.**
   - 1a. Device CLIs, and deletion of the Python upload stack.
   - 1b. Agent hooks in `.mjs`.
   - 1c. One deletion PR for non-RE Python that nothing calls.
2. **Next, about 2 days.** BenchLock: the four lock files merge into `tools/nx/bench-lock.mjs`.
3. **The rest, when touched.** Launchers, control clients, measurement tools, gate selection and patchkit scripts. Whoever
   next changes one of them ports it to its named owner (table below) in that PR, instead of editing the Python. This is the
   same rule as "platform logic moves to Rust when touched". A lint rule stops new Python (see step 3).

Payoff: the two worst duplicates go first. The upload protocol has two implementations today (Rust `packages/dkupload`
through wasm in TypeScript, and `tools/device/dkupload.py`). The agent hooks need a `.venv` that a TypeScript developer
does not have. About a quarter of the non-RE Python is never called. Confidence: high for 1a and 1b (the TypeScript pieces
exist and the Python callers are few); medium for 1c (the "uncalled" list comes from a name match, and Em checks it); medium
for step 2 (Node has no `flock`; see Design). Estimate: about a week up front, then 2 days.

Why not the full port: it was costed at 30 to 40 agent days. Most of that is measurement parity (a TypeScript matrix must
print the same numbers) and launchers that work today. The agreed scope removes the rule-breaking parts for a fraction of it.

## What exists

Line counts are `wc -l` on 2026-12-23. About 61,600 lines of non-RE Python are under `tools/` (test files excluded). By a
name-match heuristic, about 16,600 of them have no mise task, CI job, hook, JSON config, TypeScript or `.mjs` caller and no
non-test Python importer. Some may be run by hand. Step 1c lists each file.

"Callers" lists what runs the tool (mise tasks in `mise-tasks.toml`, Nx targets in `project.json`, CI, hooks) and which other
tools import it. "Moves to" is the named owner. "Step" says when.

| Tool (lines) | Callers | Moves to | Step |
| --- | --- | --- | --- |
| `device/dkupload` (1196), `dksettings` (190), `dktiming` (171), `modules_reply` (151), `dkmodule` (59), `winmidi` (283), `dkneeds` (179) | `dk:store` (mise-tasks.toml:649); `dkrun`, `dklog`, `dkprobe_run`, `devprobe`, `dkcardinfo`; `tests/digikit` | `wb store` over `packages/dk-session` and the Rust `dkupload` core (`dkupload-core.ts`); MIDI through `packages/dkmidi`; needs through Rust `dkheader` | 1a |
| `device/dklog` (1076), `dklog_kinds` (102) | `dk:log` (:627); `dkrun`, `dkprobe_run` | `wb log follow/peek/crash/level/info` over `dk-session/src/runtime-log.ts` and `log-names.ts` | 1a |
| `device/dkrun` (476) | `dk:run` (:619); `tests/digikit` | `dk:dev --port` (dk-dev-typescript.md "Later") plus `wb transfer install --restart` | 1a |
| `devtools/agent_guard` (294), `restrict_readonly_bash` (335) | `.claude/settings.json:9` (runs `.venv/bin/python`), reviewer agent | `tools/devtools/hooks/agent-guard.mjs`, `readonly-bash.mjs` | 1b |
| `devtools/benchlock` (754), `heavy_admission` (70), `portable_flock` (83), `qos` (65) | `tools/nx/bench-lock.mjs` (calls it as a process), `nx.mjs`, `resources.mjs`, `rust-env.mjs`, `coupled_ab`, `core_store`, `rt_matrix`, `fastcov`, `fx_tier` | `tools/nx/bench-lock.mjs` becomes the implementation (see Design) | 2 |
| `device/dkprobe*` (2123), `dkcardinfo` (527), `devrpc` (215), `midisniff` (157), `mmon` (110), `devprobe` (516) | `dk:probe` (:623), `device:probe` (:635); by hand | `packages/target` probe module (a noun per file) over `dk-session`; `wb probe keys`, `wb midi sniff`; audio capture is an open question | 3 (see 1a) |
| `devtools/verify_build` (425), `core_store` (481), `core_choice`, `stablebin`, `emud_key`, `newest_mtime`, `pid_dirs`, `addrnames`, `clean_runs` (334) | `emu:cores` (:71), Nx target `digi-control:daemons`, `fixture_launch.ts`, `module_cost.ts`, `prepare.rs`; Python measurement tools | `packages/test-support/src/emulator/store/` with the CLI `tools/nx/emulator-store.mjs`; `clean-runs.mjs` over `run-claim.ts` | 3 |
| `emulator/native_emu` (939), `digi_env` (632), `native_target`, `emulator_config`, `ready` (245), `runtime_fixture` | `wb:app` (:78), `emu:serve` (:95), `emu:ready` (:103), PGO, scenarios | `tools/devtools/emu.mjs` over `control-client` (`spawnDaemon`), `wb pgo`, `rust-env.mjs`; ready snapshots through the snapshot store in `test-support` | 3 |
| `control/digi_client` (705), `emu_session` (1274) | `emu:ctl` (:99); about 15 `pk_*` and `dk*` tools | `wb emu` over `packages/control-client`; `Session` in `test-support` | 3, last |
| `emulator/coupled` (1072), `coupled_matrix`, `scenario_dsl`, `native_pgo`, `pgo_workload` | `scenario:*` (:251-268), `test:quick`, `test:slow`, PGO | `wb scenario` over the Rust `coupled-run`, and `wb pgo` (exists) | 3 |
| `devtools/perf*`, `fastcov` (483), `fast_roots` (577), `rt_matrix` (1392), `sharc_cells` (478), `sharc_matrix` (805), `sharc_regionbench` (952), `coupled_ab` (663), `dual_core_check`, `fx_tier`, `xctrace_bottleneck` | `perf*` tasks (:412-428), Nx `gate-fast-roots`, AGENTS.md "performance claims" | new `packages/bench` (Run, Pair, Matrix, Report through `dkprof`) with `tools/devtools/bench.mjs` | 3, tool by tool |
| `devtools/py_select` (760), `test_outcomes` (522), `size_cap`, `nx_graph` | `tools/project.json:52-139`, reviewer agent, `lint:py`, `test:slow` | `tools/nx/` (selection, outcomes); one Nx target per RE folder runs pytest | 3, after python-test-triage |
| `patchkit/patchkit` (474), `pk_modcheck` (727), `pk_new`, `pk_dev`, `pk_toolchains` (527) | `patch:*`, `module:*` tasks (:501-613), `pages.yml:54`, `toolchain-image.yml` | the Rust `patchkit` binary (`patchkitBinary()` in `test-support/src/rig/patchkit-exec.ts`); the scripts as `.mjs` under `tools/patchkit/` | 3 |
| `patchkit/pk_harness`, `pk_dkrt*`, `pk_proof*`, `machine*`, `dsp_*` and others (about 10,000) | Python gates (`tools/gate/*`) | [python-test-triage.md](python-test-triage.md) and [scenario-port-map.md](scenario-port-map.md) own these | those plans |
| `emulator/` one-off analyses and `firmware/` format code (about 13,000) | by hand; some from `tests/` | the uncalled files go in step 1c; format code that a Rust crate owns is deleted when touched | 1c, then 3 |

`port_resolve` (1485, `patch:port`) resolves anchors in a firmware image. It is firmware analysis and stays Python. Its one
reader is `packages/dkports`. The SHARC generator (`sharc_transpile`, `sharc_rsgen`) is counted as RE; see the open questions.

## Design

Owners, named as nouns. Each has private state and verb methods; each is one implementation. Only BenchLock is built in the
agreed scope. The others are the named targets for step 3.

- **BenchLock** (`tools/nx/bench-lock.mjs`, with its decisions in a pure module `bench-lock/queue.mjs`): shared slots,
  emulator mode, exclusive timed runs, heavy-run slots, FIFO queue with the merge-gate lane first, dead-holder cleanup.
  Today `bench-lock.mjs` only decides whether to take the lock and then starts the Python process
  (`bench-lock.mjs:16`); `benchlock.py` is the real owner. The two merge into the `.mjs`: it takes over the state files
  (`<lock>.d/`, `<lock>.q/`, `.waits.jsonl`) and the environment markers (`DIGI_BENCH_SLOT=held`, `DIGI_BENCH_HOLDER`,
  `DIGI_BENCH_LOCK`). Node has no `flock`. The short critical section uses an exclusive-create gate file with a dead-pid
  check, which the sidecar files already need for dead holders. The old readers-writer compatibility (shared holders also
  hold `LOCK_SH`) is dropped: all sessions run the new code after one merge, and the PR says so. Unit tests cover the
  queue order, the nested case and dead-holder cleanup over a fake clock and fake pids (real decision logic, tested beside
  it). While Python measurement tools remain, they run `node tools/nx/bench-lock.mjs run ...` and keep no lock code of
  their own. `portable_flock.py` goes with Windows support for the lock: see the open questions.
- **EmulatorStore** (`packages/test-support/src/emulator/store/`): the daemon cache and the core library store, with the
  key and the layout in one place. Built when `verify_build` or `core_store` is next touched.
- **Launcher** (`tools/devtools/emu.mjs`, thin) over `control-client` and `test-support`. `wb emu` replaces `digi_client.py`.
- **Bench** (`packages/bench`, new): a `Run`, a `Pair`, a `Matrix`, a `Report` through `dkprof`. Decision logic (ratios,
  noise bounds, the "repeat within 0.02%" rule of AGENTS.md) is pure and unit tested; process control is passed in.
  A tool moves only when its numbers match the Python output on one quiet-machine run; otherwise it stays and says so.
- **Probe** (`packages/target/src/probe/`): capture-and-compare over a target.
- **Hooks** (`tools/devtools/hooks/`): `agent-guard.mjs` and `readonly-bash.mjs`.
- **MIDI**: only `packages/dkmidi` (Rust, `midir`). `python-rtmidi` and `winmidi` go with step 1a.

What is ported and what is only deleted:

- A tool with a task, a gate, CI or a hook calling it is ported (the decision logic only, not the output text).
- A one-off analysis nobody calls is deleted with its tests. Git history keeps it.
- A test of tooling, paths, CLI text or task wiring is not ported. A test of decision logic is ported beside its owner.
- Tests that cover a format go to the Rust or TypeScript owner if it lacks that case; otherwise they are deleted, and the
  commit names the covering test.

## Steps

Each PR deletes what it replaces and runs `mise run test:changed` (and `mise run test:ledger` before and after with
`--diff` where Python tests go). A device run only where the tool talks to a device. Each PR updates this plan's status line.

### Step 1a: device CLIs (about 4 days, three PRs)

1. **`dk:store` to `wb store`.** Design below. Merged (#1473).
2. **`dk:log` to `wb log`.** Design below. In review. `dklog.py` and `dklog_kinds.py` stay until step 1a3 (see the catch below).
   Proof: both tools on one emulator give the same facts; one device `follow`. No saved crash capture existed, so one is recorded
   from the emulator. 1.5 days.
3. **`dk:run` to `dk:dev --port`.** `dk:dev` already runs in TypeScript (`tools/devtools/dk-dev.mjs`). dk-dev-typescript.md puts
   `--port` under "Later", after real-device checks; this step takes it over, checks included. It adds `--port SUB` (build, pack, install,
   restart, follow the log through `wb log`). Then delete `tools/device/dkupload.py`, `dksettings.py`, `dktiming.py`,
   `modules_reply.py`, `dkmodule.py`, `winmidi.py`, `dkneeds.py`, `dkrun.py`, `dklog.py`, `dklog_kinds.py` and the Python-only
   tests (`tests/digikit/test_dkupload.py`, `test_dksettings.py`, `test_dktiming.py`, `test_modules_reply.py` and the
   upload_dn2 and upload_dt2 stubs). Proof: one module run on DT2, then DN2, and on the emulator. 2 days. Answer the ALSA
   question below first.

Catch: other files use the modules on that list, so they cannot all go yet (tests of the modules themselves left out):

- `dkupload.py`: `dkprobe`, `dkprobe_run`, `devprobe`, `dkcardinfo`, `dual_core_check`, `plusdrive_check`, `pk_digikit_upload`,
  `tests/control/test_runtime_load.py` and `tests/emulator/test_coupled_patched.py`.
- `dkrun.py`: `dkprobe_run` and `dual_core_check`. `dklog.py`: `dkprobe_run`.
- `dkneeds.py`: `pk_modcheck`, its needs test and `runtime/platform/dynfx/tests/test_dyn_fx.py`.
- `dklog_kinds.py`: `emu_session` and `pk_dkrt_boot`. `patchkit gen` writes this file, so the generator changes with it.
- The card, smoke and fast-roots gates list several of them as inputs (`tools/gate/*/project.json`).

Either the users move or go inside step 1a (at least one more PR, about 3 days for the probes), or the deletion list shrinks to what
they do not import. Em decides before 1a3 (open questions). Steps 1a1 and 1a2 do not wait for it.

### Step 1a, first PR: `dk:store` to `wb store`

For Em to OK before code.

- **Owners.** The store protocol stays on `DkSession` (`packages/dk-session/src/dkupload-core.ts`). The commands move to a new
  `tools/devtools/wb_store.mjs`, beside `wb_transfer.mjs`. `wb.mjs` keeps one dispatch line, as for `transferCommand`
  (`wb.mjs:1015`).
- **Before.** `wb.mjs:1017-1042` holds `store ls|put|rm`. `dk:store` (mise-tasks.toml:649) runs `tools/device/dkupload.py`.
- **After.** `storeCommand({ session, sub, rest, opts, fail })` in `wb_store.mjs` has `info`, `ls`, `modules`, `put`, `rm`,
  `clear`, `mkdir` and `mv`. `mise run dk:store` runs `wb store`, so the documented commands keep their form.
- **The target is explicit.** `wb.mjs` falls back to `--port Digitakt`, but `dkupload.py` refuses to run without a target. With the
  fallback, `dk:store -- clear` would empty the store of a connected device. Every `wb store` command therefore needs `--port`
  or `--emu` and fails without one. That is stricter than `wb store` is today.
- **What each command calls.** `info`: `info()` (`:1291`) and `capacity()` (`:1477`), with one `capacity` line per resource, which
  docs/MODULE-AUTHORING.md tells authors to read. `modules`: `loaded()` (`:1447`), because `modules()` leaves out the services.
  `clear` (`:1414`), `mkdir` (`:1397`), `rename` (`:1403`), `list` (`:1378`), `delete` (`:1411`), and `put` with `verifyFile`
  (`:1538`). `put FILE` with no path keeps its default place in the store.
- **Not in this PR.** `read`, `settings`, `remote`, `cmd`, and the options `--winmm`, `--chunk`, `--depth` and `--timing`.
  `dkupload.py` keeps them, run as a module. Step 1a3 deletes that file, so each needs a new home or a decision to drop it
  first. `remote` is documented (docs/PATCHING.md:319), and the client already has its calls (`:2033-2060`).
- **Linux.** Uploads need `--chunk 8192` there today (docs/DEVELOPMENT.md). If the ALSA question below is still open, this PR
  keeps the Python command for Linux in the docs.
- **Memory.** `put` reads the whole file, where the Python streamed it. A very large file can fail before the device is opened.
- **Deleted in this PR.** The inline commands in `wb.mjs` and the Python command of the `dk:store` task. The docs that call
  `tools.device.dkupload` for these commands (docs/PATCHING.md) change to `dk:store`.
- **Proof.** On the emulator, `info`, `ls` and `modules` from both tools on the same card show the same fields; the comparison goes in
  the PR. One device run on DT2: `put`, `ls`, `rm` of one file. Unit tests beside the code: a command without a target is refused, and
  the `info` and `modules` text over a recorded reply in `tests/fixtures/protocol/`.

### Step 1a, second PR: `dk:log` to `wb log`

Approved by Em, 2026-12-24.

- **Commands.** Those of `dklog.py`: `follow [--out --interval --once --from --level --module]`, `peek ADDR LEN`,
  `crash [--image --module...]`, `level [L] [--module N=L|default]`, and `card`, which `wb` had. `info` is dropped: `dk:log info`
  says to use `dk:store info`. The commands move to `tools/devtools/wb_log_commands.mjs` and files beside it.
- **One wording.** Event and crash text comes from `packages/dk-session` (`runtime-log.ts`, `fault.ts`, `log-names.ts`), the code
  the desktop app uses, so lines differ from the Python ones. What only the Python had is added there.
- **The target is explicit.** Every `wb log` command takes exactly one of `--port` and `--emu`, `card` included, by the rule of
  `wb store` (`wb_target.mjs`).
- **The log check.** `follow` and `crash` print the log, so they skip the automatic check (#1304). They keep the saved position,
  so that the next command does not report what they showed.
- **Follow.** Ctrl-C ends it with exit 0 and keeps the file. It stops when the device restarts or stops answering; following
  across a restart belongs to step 1a3.
- **Proof.** Unit tests for the filters, the choice between crash records, the target rule and the skipped log check; a recorded
  emulator crash as a fixture; both tools side by side on one emulator.

### Step 1b: agent hooks (about 1 day)

`agent_guard.py` and `restrict_readonly_bash.py` become `tools/devtools/hooks/agent-guard.mjs` and `readonly-bash.mjs`.
`.claude/settings.json` calls `node`, not `.venv/bin/python`, and the reviewer agent file points at the new path. Proof: replay
the cases the Python guard blocks (listed in its source and tests) through both; the decision cases then sit as unit tests
beside the `.mjs`. Not a device step. It can run beside 1a.

### Step 1c: one deletion PR (in review; list checked by Em, 2026-12-25)

A parse of every Python import, with a search in mise tasks, CI, hooks, JSON config, TypeScript, Rust, skills and guides, found 55 files (about
11,000 lines) that nothing reaches; the 16,600 above came from a name match. A closer look kept 18 of them, which a hook, the SDK kernel tests, the
patch proofs or firmware analysis need. Deleted: 17 files that only old findings name, 5 that only their own tests import, and `machinepatch.py`
with `machinebuild.py` (the eighth machine as a static patch; modules replaced it). Kept for now, because a guide names them: `palette`, `audiotone`,
`mmon`, `pk_ctxprobe`, `dspi_log`, `boot_phases`, `fast_timeline`, `xctrace_bottleneck`, `dt2fx`, `app_soak`, `pk_variant`, `pcdump_names`. Kept
with an open question: `site_firmware_scan.py` looks for firmware bytes in the built site, but nothing runs it; CI should.

The rule against new Python tools is `tools/lint/new-python.mjs`, part of `arch-rules`. It compares with the merge-base, so it has no list to keep.

### Step 2: BenchLock (about 2 days)

Merge `benchlock.py`, `heavy_admission.py`, `portable_flock.py` and `qos.py` into `tools/nx/bench-lock.mjs` and its pure
queue module (Design). Proof: unit tests over the queue; `benchlock status` output on a live lock before and after; one build
and one emulator task queued together under `DIGI_BENCH_SLOTS=1`. Tell the other sessions before it merges (shared tool), and
merge it when no timed run is going.

### Step 3: the rest, when touched

No scheduled work. Whoever changes a tool in the table ports it to its named owner in the same PR, with the proof its row
implies, and deletes the Python. One part is scheduled:

- **A lint rule fails a new Python file under `tools/`** outside `tools/coldfire`, `tools/sharc_dev` and `tools/firmware`, so the set only
  shrinks (`tools/lint/new-python.mjs`, landed with step 1c).

Close-out, when the table is empty: narrow `pyproject.toml`, `lefthook.yml`, the CI `setup-uv` steps and `mise-tasks.toml`
(`uv run --with python-rtmidi`, `lint:py`, `fmt:py`), and update AGENTS.md "Development and analysis" and docs/TOOLS.md.

## Risks and open questions

- **Large SysEx on Linux (ALSA).** PR #1290 found that `python-rtmidi` on ALSA refuses SysEx above alsa-lib's 16 KiB
  output buffer: 32 KiB upload chunks fail, 8192 works. The Rust `dkmidi` uses `midir`; whether it has the same limit is
  unverified. Proposal: the MIDI transport states its largest message, and the uploader (`dkupload-core`) uses the smaller of
  that and the protocol chunk. Check on a Linux host before step 1a3 closes. It blocks Linux use of `wb store` for big
  files, not macOS.
- **Probes block the upload deletion.** See step 1a: the probes import `dkupload.py`. Em decides whether they move inside
  step 1a or the deletion list shrinks.
- **The SHARC generator.** `sharc_transpile` and `sharc_rsgen` generate the Rust core and carry `CORE_FINGERPRINT`. They
  stay Python as RE and generator code. Em to confirm that the generator counts as RE; if not, it is a separate, large plan.
- **Audio capture for `devprobe`.** It records the device's USB audio with `sounddevice`. The workbench has `wb_audio.mjs`
  and `packages/signal` for analysis but no Node capture. It moves when touched. Options: a Rust capture command next to
  `dkmidi` (`cpal`, already used by `packages/emulator/live`); a Node addon; or drop the tool.
- **Windows.** Windows hosts count for the developer tools (Em, 2026-12-23; #1427 brought the outside fixes in). `winmidi.py`
  and `portable_flock.py` exist for Windows, so their replacements must work there too. `dkmidi` on Windows (`midir`) is untested, and
  no CI job runs on Windows. Before step 1a3 deletes `winmidi.py`, and before step 2 merges, one run on a Windows host is needed.
- **Python checks that CI and hooks call.** `lefthook.yml` runs `ruff`; `tools/project.json` runs `py_select checks` (layers,
  env-registry, generated sources). They stay until `py_select` moves in step 3, and the layer and env-registry checks need a
  TypeScript home in `tools/lint/` first. Briefs keep running the py_select checks before any gate.
- **The "uncalled" count is a heuristic.** A name match misses a tool run by hand or by a path built at run time. That is
  why Em checks the step 1c list.
- **Formats written by one tool and read by another.** Python writes `out/native/run/cores.json`, `<lock>.d/*.json`,
  `dk.profile` JSON and the PGO key. Step 2 keeps each byte layout; the proof is a diff of what it writes.

## Exit

The agreed scope is done when steps 1a, 1b, 1c and 2 have merged and the lint rule is in. The whole plan is done when the
only Python files under `tools/` are the RE folders (`tools/coldfire`, `tools/sharc_dev`, firmware analysis,
`port_resolve.py` and what they import), and the only Python tests are `tests/coldfire`, `tests/sharc` and the firmware
analysis tests.

What remains of the Python setup then, for RE only: `capstone`, `pypcode`, `networkx`; the dev group `pytest`, `ruff`,
`mypy`, `numpy`; no `python-rtmidi` or `sounddevice`; `uv` for RE sessions and the RE test targets; `.claude/settings.json`
with no `.venv` command; AGENTS.md saying that dev tooling is TypeScript or Rust and Python is for analysis.
