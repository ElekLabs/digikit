# Emulator counters: one provider contract

**Draft for review.** The emulator has about 67 counter groups and about 230 named counters. Most were added for one
investigation, each with its own switch, its own output and its own parser. This plan puts them behind one schema, one
provider contract and one generic exporter, so a counter is written once, read the same way everywhere, and shown in the
workbench without an environment variable. It builds on the [profiling plan](profiling.md) (section 9, the metric contract) and
the [observability plan](observability.md). Em agreed the direction; the decisions in section 5 are open.

Evidence below is read once from `origin/main` and not measured [D]. Paths are from the repository root; `E/` is
`packages/emulator/`.

## 1. Problem

### 1.1 One quantity, several owners

| Quantity | Where it is computed today | What goes wrong |
| --- | --- | --- |
| Instructions per tier | `TierCounters` in `E/sharc/src/lib.rs:672` (`status.audio.dsp_tiers`); `sharc.profile` `engine_tiers` and `counted` (`E/engine/src/sharc_profile.rs`); the sum of `tier_report` root `insns` (`E/sharc/src/fast/tier_report.rs:96`); coupled-run `dsp_instructions` (`E/coupled/src/bin/coupled_run.rs:1543`); wasm `digi_sharc_fast_report` | Five shapes that do not reconcile. `counted` is dispatch-credited and blind to chained runs (CONTROL.md [O]). The region-profile fast total misses chained runs (`coupled_run.rs:975-989`). |
| DSP host cost | `cpu.dsp_thread_*` (coupled-run), `sharc.profile.host`, `WorkerReport` (`E/sharc-peer/src/peer.rs:1115`), `dsp_tiers.worker_cpu_s`, `host.dsp.*` metrics (`packages/workbench-core/src/profile/profile-artifact.ts:111`), module-cost `host` | One source, five names. |
| ColdFire busy share | `status.load.cf.model_pct` (`E/control/src/load.rs`), the IdleGate window (`E/engine/src/engine/idle_gate.rs`), `cf.profile` path split (`E/machine/src/cfprof.rs:14`), coupled-run `cf_instructions` | Four computations from the same counters (`Status`, `E/boot/src/runtime.rs:283`). The device has HEALTH `cpu_x10`. |
| Interpreter instructions per pc | `hist` (`E/sharc/src/lib.rs`, `diag_step`), option-26 `cov` (`lib.rs:1047`), the rig's per-pc counter (`E/../sharc-rig/src/lib.rs:526`) | Three sources, and `sharc.profile` adds dispatch-credited counts into the same `pc` series. Own pc and entry pc mean different things in one series. |
| Fast-tier report | RPC `sharc.tier_report`, the stderr `cov run` text (`tier_report.rs:66`), the `emu.sharc.tier*` annotations (`packages/sharc-rig-kit/src/tier-annotations.ts`) | Three schemas. `tools/devtools/sharc_cells.py`, `fastcov.py` and `perf_calls.py` parse the text. |
| DSP frame count | `frames_sent` (`peer.rs:1150`, `:511`), `dsp_frames`, `frames`, `periods`, `frames_completed` | Five names for one count. |
| Idle names | `idle_skip`, `idle_skipped`, `idle_fast_forwarded`, "idle skip" (cf.profile path) | Same word, different quantities (DSP replay, CF fast-forward). |
| Host clocks | `Instant` ns (region profile, link timing), `cntvct` ticks (`SHARC_FAST_TIME`, `SHARC_TIER_TIME`), `thread_cpu_ns` (cf.profile) | Per-root and per-tier host cost cannot be added. |

### 1.2 Tools scrape stderr

The fast-tier report is printed as `cov run ...` lines when the engine drops (`E/sharc/src/fast/tier_report.rs:66`).
`sharc_cells.py` (`tools/devtools/sharc_cells.py:60-150`), `fastcov.py` and `perf_calls.py` parse that text. A format change
breaks three tools silently. The same data is already available as the RPC JSON.

### 1.3 Detail hides behind switches

About eight switches turn on counting or timing: `SHARC_FAST_COV`, `SHARC_FAST_LOG`, `SHARC_FAST_HIST`, `SHARC_FAST_TIME`,
`SHARC_TIER_TIME`, `SHARC_PROFILE_PREFIX`, `DN2_PROFILE_LINK`, `DIGI_SPIKE_LOG`. Some must be set before the daemon starts
(`SHARC_TIER_TIME`). Their results leave as stderr tables printed at drop (`SHARC_FAST_TIME`, top 60 roots), as TSV files, or in
a tool's own report. No workbench pane shows the fast-tier report (`apps/desktop/ui/src/profile/ProfilePanel.tsx` reads
`cf.profile` and `sharc.profile` only). The report reaches a person through `wb profile report` and `module:cost` text.

### 1.4 Gaps that investigations rebuilt by hand

| Need | What is nearby | What is missing |
| --- | --- | --- |
| Tier tag per pc | `hist` and region counts merged by `sharc.profile` | A separate tier-tagged series; exact fast and block per-pc counts (INSTRUMENTATION.md "Missing for later") |
| Chased-entry outcomes | `Slot.chased`, the `CHASE_TRIAL` rule (`E/sharc/src/fast/mod.rs:1808`) | Count of chased entries added, kept, dropped; `unprofitable` (`FastStats`, `fast/mod.rs:360`) mixes causes |
| Decode against execute | `code_verifies`, `interp_appended`, `Mem::dec_gen` (`E/sharc-rt/src/mem.rs:93`) | Decode-cache hit, miss and decode ns (the sites are in `E/sharc-rt/src/rt/bnd.rs:552-600`) |
| Host cost per root | `SHARC_FAST_TIME` ticks (`fast/mod.rs:1523-1583`), region `wall_ns` (`E/sharc-stats/src/lib.rs:94`) | An RPC read of either; chained runs are untimed; build and compile ns per root |
| Host cost per tier | `TierTime` (`E/sharc/src/lib.rs:136`) | Anything in `status` or `dk.profile`; the clock cannot start on a running daemon |
| Glue by call kind | decline classes, exit kinds | Count and time of Ctx setup, `verify_code`, alt-variant tries, chained against entry calls, deferral |
| Toll by owner | CF spans on a device (`modules/tool/digikit/debug/src/c/debug.c:789`), `cf.profile` paths | An emulator-side owner split of host time; DSP `module_tiers` is `null` |

### 1.5 Cost when off

- `glue::set_cov(self.cov)` is a thread-local write on every fast `run_inner` call, with coverage off (`fast/mod.rs:1431`).
- `cf-profile` is compiled into every workbench daemon. On, it reads `thread_cpu_ns` (a syscall) around every path call,
  including every `step_once` single step (`E/boot/src/runtime.rs:1097-1192`). The profile distorts what it measures, and no
  overhead metric exists (`na_reason` "not measured").
- `sharc.profile` on costs a HashMap entry per interpreted instruction and two `Instant::now` per dispatch.
- The worker reads `thread_cpu_ns` every 150 frames always (`peer.rs:1364`); each `status` poll reads `controller_cpu_ns`.

### 1.6 A check that cannot fail

coupled-run writes `region_profile.reconciliation.ok` as a constant true; the failing branch is `if false`
(`coupled_run.rs:975-989`). Reconciliation is the very property the five tier shapes lack.

### 1.7 Emulator logic in shared code

Inventory section (f), ten items: `packages/dkprof` names `emu.cf.insn` and `host.dsp.cpu` (`profile.rs:3,35,194`,
`report.rs:537,782`) and states the budget in emulator units (`budget.rs:4,28`); `profile-artifact.ts:100-205` builds
`host.dsp.*`, `sharc.insn.*`, `path.*` and `emu.cf.insn`; `module-cost.ts:105-195` and `profile-core.ts:257-285` read
emulator RPC answers; `tier-annotations.ts` lives in the rig kit; `dkupload-core.ts:141` documents emulator units in the
device session; `ProfilePanel.tsx:294,379,456` and `recorder.ts` call `cf.profile` and `sharc.profile` inside the
recorder that serves devices. Details are in 4.8.

## 2. Principles

1. **Locality.** A counter lives with the code it measures. One owner per quantity. Every other reader reads from the owner or is deleted.
2. **Visibility.** A useful counter is visible in the CLI and the workbench with no special environment variable and no custom run.
3. **Emulator things stay with the emulator.** `dkprof`, the debug module and `dk-session` serve the emulator and the real device. `dk.profile` carries emulator data only as opaque, namespaced rows.
4. **Capture once, query later.** One capture per build, stored, then queried. Nobody reruns the emulator to ask a new question of the same build.
5. **Cost tiers.** Cheap counters are always on. Detail switches at runtime and costs near nothing when off.
6. **The hot path stays plain.** An increment is a plain field add. No dynamic dispatch, no lock, no allocation per increment.
7. **No framework beyond one schema, one provider contract and one generic exporter.**

## 3. Prior art

| System | What we take | What we leave |
| --- | --- | --- |
| LLVM `STATISTIC` | A counter is a static next to the code, registered by name, printed generically | Process-global registration; we want owned state |
| Linux tracepoints and perf events | Always-compiled hooks that cost a patched branch when off; one read interface for all events | Kernel ABI machinery |
| QEMU trace backends | Events declared in one file per subsystem, backend chosen at build time | Per-event code generation |
| OpenTelemetry | Instruments with a unit and a kind; an exporter that knows no instrument | Wire protocols, views, aggregation temporality |
| Perfetto trace processor | Capture to a file once, then query it with a generic engine | A SQL engine; our queries are fixed reports |
| JFR | Events always cheap, detail by a runtime switch (settings), one file per recording | Event streaming and the JVM |

The device side already follows this shape. The debug module owns the spans (`debug.c`, `PROFILE_STATE` 0x1e and
`PROFILE_READ` 0x1f), the runtime's span sink counts into it, `dk-session` reads one generic table, and `dk.profile/1`
stores it (`packages/dkprof/src/profile.rs`). Cost is "loaded or not" and "started or not" (profiling.md section 9: OFF, OVERVIEW,
SELECTED, BOUNDED). Metrics carry unit, window and `na_reason`. The emulator side does not: each counter has its own
accessor, its own RPC or env var, and its own consumer. This plan gives the emulator the same three parts and keeps the
two sides apart.

## 4. Design

### 4.1 Counter descriptor (in `dkprof`)

A descriptor says what a counter is. It is target-agnostic, so it lives in `packages/dkprof` beside `profile.rs`.

| Field | Values |
| --- | --- |
| `name` | dotted, namespaced by provider (`emu.sharc.fast.calls`) |
| `unit` | `insn`, `ns`, `ticks`, `frames`, `calls`, `bytes`, `ratio`, ... Declared by the provider, never inferred from the target |
| `kind` | `counter` (monotonic), `gauge`, `histogram` (fixed buckets), `table` (rows keyed by address, with named fields) |
| `scope` | `any` (a device can produce it) or `emulator` |
| `cost` | `always` or `detail` (see 4.4) |
| `provider` | provider id (`emu.sharc`, `emu.fast`, `emu.peer`, `emu.cf`, `emu.idle`, `dev.spans`) |
| `window` | `since_start` or `since_enable` (cleared when detail turns on or on `reset`) |
| `group` | display group inside the provider, for the generic panel |

A snapshot is `{schema: "dk.counters/1", provider, epoch, rows}`. A scalar row is `{name, value}` (or `{name, na_reason}`; N/A
is never zero). A table row is `{name, addr?, fields}` and stored as an annotation row of `dk.profile/1`, which already has that
shape. `epoch` counts resets, so a reader knows two snapshots are comparable. The schema carries its version; see section 7.

### 4.2 Provider contract

```text
trait CounterProvider {
    fn describe(&self) -> &'static [Descriptor];     // static, no allocation
    fn snapshot(&self, detail: DetailLevel, out: &mut Snapshot);
}
```

`snapshot` runs off the hot path: on a status poll, on a request, or at capture. It reads plain fields the owner already
increments. It may take the owner's lock briefly. It never resets state; `reset` is a separate owner method.

| Provider | Owner crate | Counters |
| --- | --- | --- |
| `emu.sharc` | `E/sharc` | tiers (`TierCounters`), interpreter per-pc, model stats, idle-skip detail |
| `emu.fast` | `E/sharc/src/fast` | `FastStats`, per-root slots, declines, exits, chased entries, glue |
| `emu.peer` | `E/sharc-peer` | DSP thread host cost (`WorkerReport`), link timing, frames |
| `emu.cf` | `E/boot`, `E/machine` | path counters (`Status`), `cf.profile` paths and samples, peer CPU |
| `emu.idle` | `E/engine` | IdleGate: time slept, wake causes |
| `dev.spans` | `modules/tool/digikit/debug` | spans, DSP rows (`PROFILE_STATE`, `PROFILE_DSP`), read by `dk-session` |

**Providers are compiled in** and gated by cargo features, so the browser build links only what it needs
(`emu.sharc`, `emu.fast`, `emu.cf` for wasm). There is no runtime plugin loading on the emulator, for three reasons.
The counters read private plain fields of hot structs, so a plugin would need a stable layout or an accessor per field on
the hot path (principle 6). The wasm build cannot load code. And the emulator is built from one tree, so a loader adds a
failure mode and no flexibility. The device side stays loadable: the debug module is a loadable `.dkm`, and its spans appear
when it is on the card. The generic exporter treats both the same, a provider with descriptors and a snapshot.

### 4.3 One owner per quantity

| Quantity | Owner (stays) | The others become |
| --- | --- | --- |
| Instructions per tier | `TierCounters` (`E/sharc/src/lib.rs:672`) | `sharc.profile.counted` is renamed `dispatch_credited` and documented as a ranking, not a total. `dsp_instructions` and `digi_sharc_fast_report` read the snapshot. The sum of root `insns` stays as a per-root table, not a total. |
| DSP host cost | `WorkerReport` (`peer.rs:1115`), as provider `emu.peer` | `cpu.dsp_thread_*`, `sharc.profile.host`, `dsp_tiers.worker_cpu_s` and `host.dsp.*` become reads of one snapshot row set; module-cost keeps only its own derived rate. |
| ColdFire busy share | `Status` counters (`runtime.rs:283`) | `status.load` and IdleGate read the same two counters through one helper owned by `E/control/src/load.rs`; coupled-run `cf_instructions` reads the snapshot; `cf.profile` keeps host time, not shares. |
| Interpreter per pc | `hist`, as table `emu.sharc.interp.pc` | Option-26 `cov` stays an out-of-scope generator input (4.4). `sharc.profile` stops adding interpreter counts to dispatch counts (4.9, `pc.interp`). The rig keeps its own exact counter; it is a model, not the engine. |
| Fast-tier report | `FastEngine::tier_report` | The stderr `cov run` text is deleted. `sharc_cells`, `fastcov`, `perf_calls` read the snapshot. `tierAnnotations` reads the snapshot rows. |
| DSP frames | `Link.frames_sent` (`peer.rs:1150`) | `dsp_frames`, `frames`, `periods`, `frames_completed` read it or are named for what differs (completed against sent). |
| Idle names | Per owner: `idle_skipped` (DSP replay) and `idle_fast_forwarded` (CF) | Other spellings are renamed; the CF `cf.profile` path keeps its name `idle_skip` as a path id, documented. |
| Host clock | One tick source for new per-root and per-tier timing (`cntvct` where present, else `Instant`), stated in the descriptor `unit` | `SHARC_FAST_TIME` and region `wall_ns` convert at the edge; the unit is explicit. |
| Declines | Per-root `SlotCov.declined` | `FastStats.declined[5]` becomes the sum of the per-root table in the snapshot, so the two scopes agree. |

### 4.4 Cost classes and one detail switch

- **`always`**: a plain `u64` field increment, or a read at snapshot time. Nothing allocates. Examples: `TierCounters`, `FastStats`, per-root `calls` and `insns` (they drive back-off, so they cannot be switched off), `Status`.
- **`detail`**: bumped only when a per-provider flag is set. The flag is read once per unit of work, not per instruction. Examples: declines and exits with reasons, interpreter per-pc, per-root host ticks, tier time, cf.profile host time, link timing.

One switch controls all `detail` counters: the control request `counters.detail {enable, providers?, reset?}`, plus one
environment variable, `DIGI_COUNTERS=detail[,provider...]`, read at start for headless tools (coupled-run, `sharc_cells`).
It replaces `SHARC_FAST_COV`, `SHARC_FAST_TIME`, `SHARC_TIER_TIME`, `SHARC_FAST_HIST`, `SHARC_FAST_LOG` and the
`cf.profile`/`sharc.profile` enable flags for counting (those requests stay for the pc samplers until phase 4). Turning
detail on at run time clears `since_enable` windows and bumps `epoch`. `TierTime` and cf.profile timing must start on a
running daemon: the flag is a field of the engine, not a constructor argument.

Detail-off cost target: one predictable branch per unit of work (per fast call, per dispatch, per path call) and nothing
per instruction. The two known offenders are fixed in phase 1: `glue::set_cov` is set when detail changes, not per
`run_inner` call (`fast/mod.rs:1431`), and cf.profile reads the clock around a path call only while detail is on, with the
single-step path timed in batches rather than per step.

**Out of scope** (debug probes, not performance counters; they stay as they are): `SHARC_WWATCH`, `SHARC_PCDUMP*`,
`SHARC_REPLY_INFLIGHT*`, `SHARC_IRQ_PROBE`, `SHARC_UNINIT*`, `SHARC_CODE_LOG`, `SHARC_LIVE_AOT_CAPTURE_*`, `SHARC_FAST_DUMP*`,
`SHARC_FAST_TL`, `SHARC_CYCMIX*`, `SHARC_PROFILE_PREFIX` (option-26 generator maps), `DIGI_WRITE_WATCH*`, `DIGI_READ_WATCH`,
`DIGI_FLUSH_CHECK`, `DIGI_STACK_WATCH*`, `DIGI_CARD_TRACE`, `DIGI_USB_TRACE*`, `DIGI_CF_MIX_OUT`, `DIGI_TRACE`, the
instruction spans (`--span`), the PC probe and `late_send`. Each is a debugging tool with its own output.

### 4.5 Exposure

- **`counters.snapshot {providers?, detail?}`** (new request): returns every provider's `describe()` once (cached by schema
  version) and its snapshot. It waits for frames in flight only for providers that need it (the DSP worker), as
  `sharc.tier_report` does today.
- **`status`** keeps a small always-on summary for the status bar: the tier split of the last window, host cost per audio
  second, CF and DSP load. It stays under about a dozen fields; anything more belongs to the snapshot.
- coupled-run and the tools read the same snapshot through `packages/control-client`: no stderr parsing, no second JSON
  shape. The coupled-run report embeds a snapshot (`counters`) and keeps its gates, spans and PCM sections, which are not
  counters.
- The old requests (`sharc.tier_report`, the `engine_tiers` part of `sharc.profile`) become thin views over the snapshot
  until phase 4 removes them.

### 4.6 Capture and compare

An emulator-owned command captures the standard state set with detail on: stock and runtime fixtures on DT2 and DN2, a
Pluck scenario and an ASCEND scenario (the scenarios named in [testing](../TESTING.md)). One capture is one `dk.profile/1` per
state, grouped into a capture set (`*.captures.json`, the format `wb profile report` already reads). The set is stored under
`out/counters/<commit>/<core-key>/`, keyed by source revision and the core library key, so a capture for a build is made
once and then queried.

- **Generic part** (dkprof, no interpretation): run identity, clock, `raw` pc series, metrics, and the `emu.*` snapshot rows
  as `metrics` (scalars) and `annotations` (tables). dkprof stores and diffs rows by `(series, addr, field)` and reports
  ratios and changes. It knows no series.
- **Emulator part** (reports): tiers, roots, gaps, and the toll by owner, using address maps to credit host time and
  instructions to modules, `runtime` and `firmware`. These reports know the `emu.*` names.

A comparison of two captures is a diff of rows, with the B/A ratio gate of AGENTS.md (`sharc_cells` counts) as its first
consumer. The existing timing A/B (`tools/devtools/coupled_ab.py`) stays the final check for performance claims; a capture
set does not measure wall time on a busy host.

### 4.7 Views

**CLI.** Existing commands are `wb profile record|report|spans|calibrate`. Proposed names (to confirm):

| Command | What it does |
| --- | --- |
| `wb stats [--provider ID] [--group G] [--format json]` | Generic. Lists whatever providers the connected target has (emulator providers, or the device's spans), grouped, with unit and window. Works on a device with no emulator code. |
| `wb emu stats` | Same as `wb stats` against the emulator, with detail switched on or off by flag. |
| `wb emu capture [--set standard]` | Section 4.6. |
| `wb emu report FILE` | Emulator analysis: tier split, roots, declines, exits, gaps, toll by owner. |
| `wb emu compare A B` | Row diff with ratios; exit code for a ratio limit. |

`wb profile report` keeps printing annotation series as tables and does not learn the new names.

**Workbench.** A new generic **Counters** panel renders any provider by group from `describe()` and `snapshot()`: a table per
group with name, value, unit and window, a detail toggle, and N/A with its reason. Emulator internals appear on the
Emulator page; the spans of the debug module appear on a device. Emulator-only analysis views (the fast-tier root, decline
and exit tables, the toll by owner) sit on top and read the same snapshot. The **Profile pane stays target-agnostic**: it
shows spans, per-pc counts and the DSP rows, and the emulator sections it has today ("Main CPU profile", "DSP per block
(emulator)") move to the Emulator page in phase 4.

### 4.8 Clean-up of shared code

Each item moves emulator logic out of code that a device also uses. A pure move merges on static proof (4.10).

| # | Today (owner file:line) | Becomes |
| --- | --- | --- |
| 1 | `packages/dkprof/src/profile.rs:3,35,45,138,194` names `emu.cf.insn`, "emulator" as producer, `insn (EMUCLK)`; `report.rs:537,782` hard-code `emu.cf.insn`, `host.dsp.cpu` | Docs and fixtures use a neutral clock name (`example.clock`); `Dsp.unit` and the clock source are declared by the producer. The names live in the emulator reports. |
| 2 | `packages/dkprof/src/budget.rs:4,28`; `calibrate.rs:50,819` special-case `unit == insn` | The budget model takes "model units per real cycle" from the factor file; the `insn` special case becomes a field of the calibration case ("model: emulator"). |
| 3 | `packages/workbench-core/src/profile/profile-artifact.ts:100-205` (`hostMetrics`, `host.dsp.*`, `sharc.insn.*`, `path.*`, `emu.cf.insn`, `runId('emu')`, `CfAnswer`, `SharcAnswer`), including #1049's `hostMetrics` | One emulator profile producer in an emulator package (`packages/emulator-profile`, name to confirm) that turns a counters snapshot into metrics and annotations. `profile-artifact.ts` keeps the generic builder. The device branch that fills N/A for `dev-` runs goes with it (a device simply emits nothing). |
| 4 | `packages/workbench-core/src/profile/module-cost.ts:105-195` and `profile-core.ts:257-285` read `engine_tiers`, `host.dsp.*` and `sharc.profile` | Read the emulator producer's rows; module-cost's emulator part calls the emulator package. |
| 5 | `packages/sharc-rig-kit/src/tier-annotations.ts` (`tierAnnotations`, `tierSeries`, an N/A `emu.sharc.tier` on every non-emulator profile) | Moves to the emulator package. The rig kit stops naming `emu.*`. A non-emulator profile gets no N/A row. |
| 6 | `packages/dk-session/src/dkupload-core.ts:141` and `emu-clock.ts` document emulator units in the device session | The `DspStats` doc states "unit is declared by the producer". `emu-clock.ts` moves to the emulator host code. |
| 7 | `apps/desktop/ui/src/profile/ProfilePanel.tsx:294,379,456` and `recorder.ts` call `cf.profile` and `sharc.profile` and branch on `target.kind === 'emulator'` | The pane reads providers through the Counters model; emulator sections move to the Emulator page; the recorder drives device spans only. |
| 8 | `apps/desktop/ui/src/.../utilization-history.ts:68` branches on `target.kind` to choose `status.load` or HEALTH | Both are providers of a "load" group; the history reads the group. |
| 9 | `PROFILE_DSP` returns `EMUCLK` counts on the emulator and cycles on a device (`debug.c:1069`, `runtime/core/link/src/stats.rs`) | The reply declares its unit; consumers read it instead of branching on the target. This is the only debug-module change. |
| 10 | `raw` series `idle_pc`, `exit_pc` and metric families `path.*`, `peer.*`, `sharc.insn.*` share one namespace | All move under `emu.`; `dkprof report` prints a scope marker from the descriptor. |

### 4.9 New counters that fill the gaps

| Counter | Provider | Cost | Notes |
| --- | --- | --- | --- |
| `pc.interp`: interpreter instructions per own pc, tier-tagged series | `emu.sharc` | detail | Replaces the merge into `pc`; hash cost per instruction as `hist` today, off by default |
| `pc.fast`, `pc.block`: exact instructions per entry pc by tier | `emu.sharc` | detail | Per dispatch, no per-instruction work |
| chased entries: trials, kept, dropped (by reason) | `emu.fast` | always | Three plain counters at the existing decision site |
| `unprofitable` split by cause | `emu.fast` | always | Replaces the mixed field |
| decode cache: hits, misses, decode ns | `emu.sharc` | hits and misses always, ns detail | Sites at `rt/bnd.rs:552-600`; the miss path is already cold |
| per-root host ticks, including chained runs and build ns | `emu.fast` | detail | Two tick reads per call, as `SHARC_FAST_TIME` |
| host time per tier | `emu.sharc` | detail | `TierTime`, startable at run time |
| glue by call kind: count (always), ticks (detail) for Ctx setup, `verify_code`, alt tries, chained against entry, deferral | `emu.fast` | counts always, ticks detail | Kind is an enum index into a small array |
| IdleGate: time slept, wake causes | `emu.idle` | always | Plain fields updated on the existing transitions |
| toll by owner (host ns and instructions per module, `runtime`, `firmware`) | `emu.cf`, analysis in `wb emu report` | detail | Computed at report time from address maps; no new hot-path counter |
| overhead: detail-on against detail-off, as a metric | each provider | n/a | Filled by the capture command from its own paired run, replacing "not measured" |

### 4.10 Proof

Moves and renames prove statically (`node tools/nx/moved-lines.mjs --strict`, the ledger before and after). A counter that
changes owner must give the same value before and after: the capture set of one fixed scenario is taken on `main` and on
the branch and compared by `wb emu compare`, with `DIGI_TRACE` on both sides for the refactor proof in AGENTS.md. New
counters have a unit test beside the provider.

## 5. Decisions

Each is a recommendation, for Em to confirm.

| # | Decision | Recommendation, for Em to confirm |
| --- | --- | --- |
| D1 | Add `counters.snapshot` and keep `status` small, or grow `status` | A new snapshot request. `status` is polled and must stay cheap; the snapshot is read on demand. |
| D2 | Env vars: keep as aliases for one release, or drop | Drop outright. There are no external users, and aliases keep two switches alive. Tools and docs move in the same PR. |
| D3 | A new Counters panel, or a section in the Profile pane | A new generic panel. The Profile pane stays target-agnostic and does not grow emulator groups. |
| D4 | Order of phases | Phase 1, 2, 3, 4, as in section 6. Phase 3 can start on the snapshot of phase 1 if phase 2 slips. |

## 6. Phases

Each phase is its own PR. Estimates are agent hours.

| Phase | Scope | Hours |
| --- | --- | --- |
| 1 | Schema and contract in `dkprof`; providers on the existing owners; `counters.snapshot` and `counters.detail`; one owner per quantity (4.3); the new counters (4.9); the two cost-when-off fixes; the `reconciliation.ok` fix; tools read the snapshot; env vars dropped; the stderr text deleted | 8 to 11 |
| 2 | `wb emu capture`, the capture-set store under `out/counters/`, `wb emu compare`, `wb emu report` on the emulator package | 4 to 6 |
| 3 | `wb stats` and `wb emu stats`; the generic Counters panel and the emulator analysis views | 3 to 5 |
| 4 | Clean-up of section 4.8; the old `sharc.tier_report` and `engine_tiers` views removed; the emulator sections leave the Profile pane | 2 to 3 |

Total 17 to 25 agent hours. Payoff and proof per phase:

| Phase | Payoff | Proof |
| --- | --- | --- |
| 1 | Three tools stop parsing text; five tier shapes become one; a hot-path cost on every fast call goes away; reconciliation can fail | No behaviour change. Counter values before and after on one scenario equal (`wb emu compare` of captures from `main` and the branch); `sharc_cells` B/A instruction ratio at most 1.001 with detail off; unit tests of the contract; moves on static proof. |
| 2 | An investigation asks the stored capture, not the emulator | Capture of the standard set twice on one build gives equal counter tables (timing fields excepted); the diff of a capture against itself is empty. |
| 3 | The fast-tier report becomes visible without a switch | Workbench fixture tests with fakes (AGENTS.md: apps take their Host as an argument); one by-eye run of the panel is no proof. |
| 4 | Shared code names no emulator; the device path stays clean | Static proof for moves; `check:layers`; the device-literals baseline updated by `--write`; `wb profile report` output unchanged on an old capture. |

Device proof, if the selection asks for it, is batched at the end of a milestone, not per phase.

## 7. Risks and open questions

| Risk | Handling |
| --- | --- |
| Hot-path cost | Measure detail-off overhead with `sharc_cells` counts; B/A at most 1.001 against the current `main`. Then one paired `coupled_ab.py` run as the final check. A detail counter that needs more than one branch per unit of work is rejected. |
| Browser build size | Providers are cargo features. Measure the wasm size before and after phase 1; the browser links `emu.sharc`, `emu.fast` and `emu.cf` only, and does not link the snapshot request. If the descriptor tables cost more than a small constant, they are generated from one list at build time. |
| Schema versioning | `dk.counters/1` carries its version; a reader ignores unknown names and records a skipped row in `loss`, as annotations do now. Adding a counter is not a version change. A rename is: the descriptor keeps the old name as `alias` for one capture generation so stored captures still compare. |
| Test placement (AGENTS.md) | The contract is tested with unit tests: descriptors are well formed, `snapshot` of a fake provider round-trips, N/A is not zero, `reset` bumps `epoch`. No tests of wiring, CLI text, task names or generated freshness. Provider counters get one unit test each at the owner. The gates (`moved-lines`, `check:layers`) cover moves. |
| Snapshot cost on a busy poll | `snapshot` is on demand; `status` summary reads plain fields only. |
| Two different windows | Every row carries its window and `epoch`; a diff across epochs refuses. |
| Open: where the emulator profile producer lives | A new package or inside `packages/emulator`. Recommend a new package so the TypeScript side has one owner and workbench-core can drop its imports. For Em. |
| Open: Syntakt peer CPU | Its counters (`PeerCpuReport`) fit `emu.cf`. Confirm they join in phase 1 or later. |
| Open: calibration | `dk.calibration/1` pairs device cycles with emulator instructions by case id; the capture set can feed it. Whether it replaces the per-case emulator window is for a later plan. |
