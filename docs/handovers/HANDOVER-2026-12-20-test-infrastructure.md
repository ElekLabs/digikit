# Handover 2026-12-20: test infrastructure

Follows [the 2026-12-17 handover](HANDOVER-2026-12-17-test-infrastructure.md), which still describes the merge queue, the foundations rule, the coverage map, impact analysis in shadow mode and the waits rules. This one records what changed since and what is open. Plans: [test structure conventions](../plans/test-structure-conventions.md), [SDK surface selection](../plans/sdk-surface-selection.md), [test impact analysis](../plans/test-impact-analysis.md), [deterministic waits](../plans/event-driven-device-test-audit.md) and its [ledger](../plans/ledgers/device-test-waits.md), [typed log events](../plans/typed-log-events.md), [one-to-one declarations](../plans/one-to-one-declarations.md) (step 8b inventory).

## What changed (merged)

- **Selection, false dependencies removed:**
  - lockfiles keyed per project's own dependency slice (#1309): an app-only crate bump selects no device runs instead of 19 plus 240;
  - `fx-live` out of the card cache key (#1312): 170 runs → 2;
  - the runtime version in one place (#1320, view-pool session): a version bump selects 11 test files instead of 82.
- **SDK per surface** (#1317): generated headers in `sdk/include/dk/<surface>/gen/`, shared ones in `dk/shared/gen/`; `ui.h` in `dk/ui/`, `query.h` and `wire.h` in `dk/runtime/`. Shipped bytes proven identical. Old branches: `node tools/devtools/sdk-surface-rewrite.mjs` then `patchkit gen`. The selection mapping (surface → users → their tests) is not built yet.
- **Typed log events, phase 1** (#1295): log kinds are `.proto` in `sdk/proto/dk/log/`, generated output unchanged, an id baseline refuses renumbering.
- **Deterministic waits:** batch B (#1306): `setTrackMachine` (set-up through dk-session `setMachine`, not the panel), the chooser's cursor and confirm waits, the LFO sampled inside the emulator (`mem.cf.sample`). Its 35-task overlap proof ran on main after the merge and passed.
- **Correctness:**
  - a host test no longer overwrites the shared `dist/syspkg/runtime/system.dksp`; package writes are atomic; a card image is verified before it is cached (#1331);
  - the machines artifact test declares the sine pack it reads (#1309);
  - a Syntakt `current_slot_byte` and project views, plus a host guard that the three device files carry the same `[ui]` keys (#1297).
- **Speed and load:**
  - device files parsed once per change in the Nx plugin (#1314);
  - `lane.sh --idle` stops the Nx daemons of idle lanes, and the lane-worker agent stops its daemon when done (#1311);
  - `test:fresh` runs its targets in one batch (#1285).
- **Tests:**
  - fan-out and fresh-proof plumbing tests deleted (#1307);
  - the core-key test no longer spawns git (#1318);
  - tooling decision tests run over fakes (#1335, queued).
- **Tools:**
  - `mise run test:fanout` (#1302) ranks files by device runs selected against runs that execute them, weighted by churn;
  - `mise run test:fresh -- PROJECT:TARGET...` re-proves named targets.

## Decisions (Em)

- Set up state directly (a session set-up call or a fixture); drive the UI only where the UI is the subject.
- No tests of tooling, task wiring, paths or selection plumbing; only non-trivial decision logic. A PR lists every test it adds.
- A reviewer sub-agent on the whole diff before a PR and at milestones.
- Convention over configuration: layout and naming carry selection where they expose a real dependency. The helper split and the device-file split were measured and did not narrow selection; their branches are parked (`refactor/split-test-helpers`, `refactor/split-device-files`) and the plan records why.
- Nx daemons stay on in lanes (without one, a graph build costs about 34 s of CPU); idle ones are stopped.

## Measured

- The two kinds of device test a change selects: tests that do not depend on it (fixed by removing false dependencies) and tests that run its code (narrowed only by impact analysis or trusted through contract tests).
- `test:fanout` on the #1260 map: 472 over-coupled files (mostly generated SDK), 41 central and hot (e.g. `services/machines/src/machines.rs`).
- Nx graph build without the daemon: about 34 s CPU; device-file parsing was about 21 % of it before #1314.

## Open follow-ups

| Item | Next step |
| --- | --- |
| Device data selected per table | Split out of #1296 (which keeps impact analysis in TS and `patchkit size` placed bytes) and parked on branch `chore/test-tooling-cleanups`: its review found false greens (views used by iteration or computed names, incomplete reader detection). Make it fail safe (wide whenever unsure) before it returns |
| SDK surface selection mapping | The UI-surface mapping is built and parked on branch `ui-surface-selection` (it saves little while system-package rebuilds select the boot set). Next: a package-bytes rule that selects the viewers when only UI-surface code rebuilt the package and every story is unchanged; needs its own design and review. Other surfaces: build the mapping on #1317's layout ([plan](../plans/sdk-surface-selection.md), section 8 "Status") |
| Fresh coverage map | One full gate with coverage at a recent head, then read the shadow numbers and switch narrowing on |
| Impact analysis on harness code | Host coverage of foundation helpers per device test (#1322 changed 27 Syntakt targets, the gate selected 3) |
| Contract tests M1 to M7 | [step 8b inventory](../plans/one-to-one-declarations.md); first the boot summary reader and the module-call phase rules |
| Set-up commands and the fixture card | Debug-module set-up commands (parameter, track and kit slot, locked trig, project load) and a recipe-built fixture card for the ~20 card-rig `pickSine`/`selectSine` callers |
| Rename `tia` | `tia:explain` → `test:why`, `tools/nx/tia/` → `tools/nx/impact/` (Em agreed) |
| Waits | Batch 4; shortcuts dn2 (project menu on top before it accepts NO); relay-chain panel focus; the new events after typed log events phase 2 |
| Typed log events | Phase 2 (TS typed args), phase 3 (tests), phase 4 (typed senders) |
| Fixture `[uses]` freshness | A host check that every fixture's declared usage matches `module:check`, so a record-size change fails before the full tier (#1330 regenerated 31 modules) |
| `module:check` failures | test/dsp-facts, test/step-beacon, test/sharc-probe (patchkit "register section: read past the end"), test/cal-kernels (pool full), test/local-count-user(-b) (patchkit binary missing), digikit/shot `test_smp_is_latched` under module:check only |
| Unreproduced flake | `tools/nx/tests/layercheck.test.mjs:515` hit 5 s under load; spawns nothing, 3 ms alone |
| Nx plugin cost | pack-inputs include scan and the ts-imports parse (about 12 % and 13 % of the graph build) |
