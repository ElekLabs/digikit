# Handover 2026-12-17: test infrastructure

State of the test-infrastructure work (merge queue, selection, caching, coverage and impact analysis, deterministic waits, typed log events). Earlier state: [test architecture](HANDOVER-2026-12-01-test-architecture.md). Plans: [merge workflow](../plans/merge-workflow.md), [test impact analysis](../plans/test-impact-analysis.md), [deterministic waits](../plans/event-driven-device-test-audit.md) with its [ledger](../plans/ledgers/device-test-waits.md), [typed log events](../plans/typed-log-events.md), [CI integration](../plans/ci-integration.md) (parked).

## What it is now

- **Merging**: GitHub's merge queue (ruleset "main: queue"). Sessions queue their own PRs with `gh pr merge N --auto` after the device gate and Em's OK; there is no keeper or merge slot. After main moves, `node tools/nx/overlap.mjs --gated <sha>` names what to re-prove; after merging main, rerun `mise run test:integration` (AGENTS.md step 4).
- **Selection**: each `test-subset` call writes its own `nx affected` explain file (#1258), so concurrent sessions can no longer read each other's selection.
- **Cache keys** (#1275): a device test's narrow key holds the driver files it imports, file by file. Foundations (files imported by more than 25 device tests: `rig/ui.ts`, `card/`, most of dk-session) stay out of normal keys, but the designated provers (the basic device check and the harness canary) key on every foundation, so a foundation change reruns them for real. A foundation change that alters behaviour names the tests it affects and proves them with `mise run test:fresh -- PROJECT:TARGET...`, never a raw `--skip-nx-cache` (TESTING.md "Foundations").
- **`test:changed`** runs the new `changed` level: the `test` level plus the affected `test-host-c` targets (#1281). `mise run test` and CI are unchanged.
- **Coverage map**: built from full-gate recordings (`DIGI_GATE_COVERAGE`) with `tools/devtools/coverage_map.ts`, per lane under `out/coverage-map/<lane>`. #1274 checks each snapshot against its own host directory's plan; #1279 fixed the rustc wrapper so the lines build's symbol names match the shipped objects. Before #1279 no Rust code (runtime or services) was in any map. A module without a line table marks its tests `incomplete` (always selected).
- **Impact analysis (TIA)** in shadow mode (#1277): `tools/nx/tia/`. On a recheck the gate computes the narrowed device set beside the normal selection and records the difference in `selection.json`; nothing is skipped. `mise run tia:explain -- --base SHA` shows the selection with reasons. Rules: file level; the basic check always runs; unmapped, stale, new and select-wide files keep Nx's selection; a rebuilt committed object counts as its changed source; type-only TypeScript edits (identical stripped JS) select nothing.
- **Deterministic waits**: every device-test wait ends on a firmware event or an exact readback, never a settle, a proxy or a fixed duration (TESTING.md; lint `tools/lint/rules/device-wait-ends-on-state.yml` and `tools/nx/fixed-waits.mjs`, both ratchets that only shrink). Batch 1 (#1272) converted the shared helpers: `rt.ui` waits take `{ view: name }`, `{ stack }`, `{ event }` or `{ state }`; named views live in `[ui.views]` of each device file (the View sub-object vtable the stack holds, not the primary). The rig uses the view observer where digikit/debug is loaded and the memory readback otherwise; card rigs use the readback. Batch 2 (#1282) converted relay-chain and fault-trace.

## Decisions (Em)

- Impact analysis: keep the select-wide classes; shadow mode on every recheck; no scheduled full run on Em's machine. The safety net is a full device run on the first few narrowed merges and at milestones.
- Screen waits: the observer where the test can load the debug module; the memory readback only for no-module and stock-firmware tests.
- Typed log events: `.proto` as the schema, keeping the 5-word ring record; typed C, Rust and TS generated; the conversion first, before new kinds (all seven decisions in the plan, section 7).
- A change to shared device data is proven on every device the data covers (TESTING.md).
- No emulator speed project for now: queueing (69% of gate task time) and selection breadth are the levers.

## Measured

- Device-test time (load 17 to 40): SHARC dominates the full-DSP tests, the ColdFire interpreter the rest; gate wait for a heavy slot was 342 of 499 task-minutes of the basic check.
- Waits audit: 768 waits, 533 to change. Of the 231 unresolved fixed durations: 70 readback, 65 existing event, 66 need a new event (7 distinct, see the ledger), 21 workload.
- Coverage after #1279 on #1260's data (397 tests): runtime/core in 393 tests, machines in 106, incomplete 21 → 6. The map found 3 tests #1260's hand-picked proof missed.

## Open follow-ups

| Item | Next step |
| --- | --- |
| Fresh coverage map | Record one full gate with coverage at a recent head; read the shadow numbers before narrowing anything |
| TIA policy: incidental runs | Tests that boot a service without depending on it (e.g. 7 runs for `fxpage/tick.rs`); Em decides whether they count |
| TIA helper coverage | Host coverage of foundation helpers per device test, and splitting the device-file select-wide rule per table |
| `tools/nx/tia/*.mjs` to `.ts` | Drops the hand-written `map-files.d.mts` (#1278) |
| Waits batch 3 and 4 | Top files by count, then the rest ([plan](../plans/event-driven-device-test-audit.md)) |
| fault-trace voice-hang keys | The chooser cursor is not readable in the hang session; dump the MachineSelectionView object there |
| LFO sampling | Sample inside the emulator at 12 ms emulated spacing and fetch once (needs a sampler facility); keeps the fit's time base |
| relay-chain panel focus | No readable state; a candidate for a new event |
| Typed log events, phase 1 | The converter from `log.toml` to `.proto` with byte-identical generated output |
| New wait events | The 7 from the ledger, after phase 1, typed from the start |
| #1283 (clippy cache) | Owned by the Sample transfer session; 4 review findings accepted; re-review (1) and (2) on its new head |
| Waits ledger rows | Classified by a scan; each batch confirms its own rows |
