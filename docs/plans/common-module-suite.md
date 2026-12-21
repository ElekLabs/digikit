# Common module suite: machines and FX proven once

Status: draft for Em's review. Belongs to section 3 and step 6 of [test-structure conventions](test-structure-conventions.md) and to
Phase 7 ("a conformance suite per kind") of [extensible architecture](extensible-architecture.md). A separate file, because the matrix
is long and has its own steps; section 3 of the conventions plan links here for the two rows "machines host" and "FX routing".

Goal: one standard suite proves what is common to machines, and one what is common to FX, once, on fixture modules, through the
`machines` and `fx` services. A real module tests only what is specific to it. Evidence marks follow AGENTS.md; every cite below was
read in this lane on origin/main 30c8e32829 and no test was run.

## 1. What exists today

Three layers already carry common checks:

- **Rig conformance** (SHARC rig, no firmware): every machine and fx module in the repo runs on DT2 and DN2 through `machineSpecs()` and
  `fxSpecs()` (`packages/sharc-rig-kit/src/spec.ts:309`, `:360`). Machine groups asserted: `limits, corners, modulation, long,
  retrigger, writes` (`conformance/machine.test.ts:27`); FX groups: `signals, params, modulation, switching, long`
  (`conformance/fx.test.ts:25`). Discovery is by scan, so a new module joins with no per-module code.
- **Load conformance** (device level, `dsp: 'link'`): `tests/conformance/load.ts` loads every dynamic module once, on track 0, and calls
  `expectMachineCase` / `expectFxCase` (`services/machines/tests/lifecycle/case.ts`, `services/fx/tests/lifecycle/case.ts`).
- **Fixture suites**: `machines-lifecycle-tests` and `fx-lifecycle-tests` (fixtures `test/sine`, `test/dyn-dn2`, `test/dyn-fx-gain`;
  `services/machines/tests/lifecycle/lifecycle.device.test.ts:19`), `project-roundtrip` (one p-lock on track 1), the send and route
  tests under `services/fx/tests/{send,routes}`, pages under `services/fx/tests/pages`.

Gaps seen while reading (the sixth is why this plan exists):

1. **Built (step 1):** the `sample` group was generated (`cases.ts`, only with the `sample-pool` fixture; a module with the fixture but without `sample_records` or a sample parameter now fails the generator) but not in the hand-written
   `GROUPS` list. The lists are gone: the tests assert `machineGroups` / `fxGroups` (`conform.ts`), derived from the generated cases, and
   a generated group with no result fails. **[D]**
2. Machine cases select tracks 0 and 1 only (`conform.ts:141`); FX cases use row 0 (`conform.ts:213`). **[D]**
3. The rig has no Syntakt (`machine.ts:56` lists `dt2` and `dn2` only).
4. `demo-machine` and `demo-fx` are UI story fixtures with pass-through DSP; they are not conformance subjects.
5. `tests/fixtures/modules/machine-minimal` (conventions section 3) does not exist.
6. No test turned a knob on tracks 10 to 16. The `_dv_gloc` mask bug on the DT2 (`dispatch-dt2.s:1209`, issue 336) went unseen. The fix
   and a rig test of 16 tracks x 8 knobs are in lane `knob-tracks` (step 0 below).

Lesson of this week: PR 1325 (operator new now zeroes blocks, finding 218) broke project load tests that the merge gate left to the
full tier; the stall limit of device tests caught it. Project load and save belong in the common list, in the merge gate, not the
full tier.

## 2. Coverage matrix

Column "Level" is the lowest level that can show the behaviour (AGENTS.md levels: unit, integration = rig or assembly, e2e = device).
"Fixture" names what carries it. "Dev" is DT2 and DN2 unless said. "Exists" and "Gap" are as of today.

### 2a. Machines

| Behaviour | Level | Fixture | Exists (file:line) | Gap |
| --- | --- | --- | --- | --- |
| Every track, every knob reaches the voice | rig | `test/sine` plus a probe machine that echoes knob words | none | all 16 tracks x 8 knobs: step 0 (lane `knob-tracks`) |
| Every parameter: min, max, default, sweep, no NaN | rig | any machine, discovered | `conform.ts` groups `limits`, `corners`, `modulation` (`machine.test.ts:27`) | none; sweep resolution on tracks other than 0 and 1 follows step 0 |
| P-lock on a step (value, then back to the track value) | rig for the voice, device for the store | `test/sine` | `project-roundtrip` (track 1 only) | rig: lock applied and released on any track; device: lock on tracks 0, 8, 15 |
| Note on, note off, retrigger, velocity | rig | discovered | group `retrigger`, `writes` | none for one track; retrigger across tracks is step 0 |
| Voices and shared state (two tracks, one module) | rig | `test/sine` on two tracks | `dsp-stereo-twins.rig.test.ts`, `dsp-voice.rig.test.ts` | the same module on tracks 0 and 15: state of one must not move the other |
| Guard and disable (NaN, over-budget block, stage disabled) | rig | `dyn-guard-nan`, `dyn-dsp-hang` | `dsp-guard*.rig.test.ts`, `guard-cases.ts` | none; device report of a disabled voice is `dyn-crash` |
| Mono and stereo output | rig | `dsp-stereo-proof` | `dsp-stereo-*.rig.test.ts` | a stereo pair on a high track pair |
| Load, assign, replace, unload, reload | device | `test/sine`, `test/dyn-dn2` | `lifecycle.device.test.ts:19` (load, parameter, unload, reload) | assign to track N and replace while a project holds the old machine: step 3 |
| Sample pool and `sample` group | rig | `sample-pool` fixture | group `sample`, asserted (step 1, built) | none |
| Project save, load, restore (machine, params, p-locks) | device | `test/sine` | `project-roundtrip` (one lock, track 1) | all tracks, a lock per track, restore after reload, empty slot: step 2 |
| Pattern change keeps the machine and the voice quiet | device | `test/sine` | none | step 4 |
| Main loop stall while the module runs | device | `test/sine` | stall limit of the harness (TESTING.md "Rules for tests and the gate") catches it by accident | name it: a load and a save under a stall budget: step 2 |
| Syntakt peer voice | device | none | none | out of scope here; see question 3 |

### 2b. FX

| Behaviour | Level | Fixture | Exists (file:line) | Gap |
| --- | --- | --- | --- | --- |
| Every parameter: min, max, sweep, no NaN, bypass | rig | discovered | groups `signals, params, switching` (`fx.test.ts:25`) | none |
| Modulation and long run | rig | discovered | groups `modulation`, `long` | none |
| Every slot or row, not only row 0 | rig | `dyn-fx-gain` on each row | `conform.ts:213` row 0 | step 0 |
| Mono and stereo, bipolar and signed values | rig | `dyn-fx-gain-bipolar` | `signed-knob.device.test.ts`, rig groups | none; signed range on every row follows step 0 |
| Send bus and master routes | device (PCM) | `dyn-fx-gain-send`, `-sendonly`, `-both` | `services/fx/tests/send/*`, `routes/*` | route on every track: step 3 |
| Pages, knob to parameter, unload removes pages | device | `dyn-fx-gain` | `effect-pages*.device.test.ts` | none |
| P-lock on an fx parameter, save and restore | device | `dyn-fx-gain` | `kit-persistence.device.test.ts` (kit only); no fx p-lock restore | step 2 |
| Guard and disable | rig and device | `dyn-fx-nan`, `dyn-fx-hang` | `dsp-guard*.rig.test.ts` | none |
| Load, replace, unload, reload | device | `dyn-fx-gain`, `dyn-fx-gain-b` | `services/fx/tests/lifecycle` | replace while routed and in a saved project: step 3 |
| Project save, load, restore | device | `dyn-fx-gain` | `route-persistence.device.test.ts` (routes only) | step 2 |
| Pattern change keeps routes and parameter values | device | `dyn-fx-gain` | none | step 4 |
| Main loop stall | device | `dyn-fx-gain` | as for machines | step 2 |

## 3. The split rule

**The common suite owns:** the rows above. It runs on fixtures and, for the rig groups, on every module by discovery. Each row has
one proof at the lowest level; a device proof exists only for what the firmware shows (store, restore, routes, stalls, pages).

**A real module's own tests may assert only what differs:**

- its own DSP result: a pinned PCM or a numeric property of the signal (a filter's cutoff, an oscillator's pitch), per the "PCM pins"
  rule in TESTING.md. A change in how it sounds goes to Em.
- its own parameter list and page layout (names, ids, scaling, curves);
- its own guard facts (its state size, the stores the P4a write-set check expects) and its own rig baselines
  (`machine-baseline.toml`, `fx-baseline.toml`);
- its own sample or UI behaviour (the SHOT pool, a custom page).

**It must not re-prove:** that a knob on track N arrives, that min and max stay finite, that a p-lock applies and releases, that the
module loads, unloads or reloads, that a project holds it, that routes exist, or that a stall does not happen. Each module's device test
that does so is deleted when the common test covers it, with the replacement named in the commit (a test removal needs a named
equivalent, never a skip; conventions section 3).

**How a module stays on the suite with no per-module code:**

1. Discovery by scan: `machineSpecs()` and `fxSpecs()` build one spec from each `module.toml` and its declared parameters;
   `tests/conformance/manifests.ts` does the same for the device load. A new module is on both the day its manifest exists.
2. Case generation reads the declared parameter table, never module code: new parameters get limits, corners and sweeps for free.
3. The reports are keyed by module and device, so a module that fails shows its own cell; the rest stay green.
4. A module with its own needs declares them in the manifest (`fixtures = ["sample-pool"]` selects the `sample` group). That is the
   one extension point: no module adds a common case or removes one. A skip is a manifest field with a reason, listed in the report.
5. A check that the lists agree: a lint step that fails when a module in `modules/` is in neither the rig list nor the load list (the
   `GROUPS` list at `machine.test.ts:27` and the cases that produce a group must also match: gap 1 is this drift).

## 4. Are modules and services built for this split?

Yes for the discovery and the contract; partly for the device dispatch. **[D]** unless marked.

What supports it:

- A declared contract per kind: parameters, pages and routes are data in `module.toml`, read by one loader (`sdk/decl`). The cases need
  no module code.
- One rig for both devices over the same adapter (`core/dsp-voice`; `machine.ts:56` handles the per-device record layout), so a case
  written once runs on DT2 and DN2.
- Services expose the lifecycle verbs (`services/machines/src/assign.rs`, `build/collection.rs`; `services/fx`) that a device test can
  drive on a fixture, and the lifecycle fixtures already exist (`lifecycle/case.ts` in both services).
- Fixtures are many and cheap (`tests/fixtures/modules`, about 40 directories), including failing ones (`dyn-crash`, `dyn-fx-nan`).

What makes it hard:

- **Per-device dispatch code.** The knob location, the mask and the trigger differ in assembly: `services/machines/dks/dsp/dispatch-dt2.s`
  (`_dv_gloc:1209`, knob j of track t at halfword `0x6d + 48 t + j`) and `dispatch-dn2.s` (`_dv_mask`, voice slot v, rising edge of a
  bit). A common case that shows only "track 0 works" cannot see a bug in this code; that is gap 6. The cure is a probe case that runs
  the real dispatch on every track, not a separate test per device.
- **Raw routines that bypass the contract.** The dsp-voice adapter has a contract path and a raw path (finding 56 table, row dsp-voice;
  `dsp-stereo-gain-slot.rig.test.ts:180` calls `s.raw`). A module on the raw path is not seen by contract-level cases (guard and clamp
  are the adapter's). No shipped machine uses it: pluck, shot, analog, bd, pd and tb303 all describe themselves to the contract
  (2026-12-21, a search of their sources for the machine description). Only test fixtures use the raw path, mainly the guard's.
- **Syntakt peer voices.** The Syntakt runs its voices on a peer, not through this adapter; the rig has no Syntakt model, so the common
  rig suite cannot reach it. Its proof stays at device level (and the hardware check at milestone end).
- **`dsp: 'link'` runs no module code.** The device suites run on the link responder (TESTING.md line 97), so a device test shows
  registration, rows, pages and store, not sound. The rule "audio is the rig's" holds, which is why a dispatch bug is a rig case
  (step 0) and not a device case. Device cases that need audio say `dsp: 'sharc'` with a reason.
- **Fixtures with no DSP behaviour.** `demo-machine` and `demo-fx` pass the input through, so they cannot show a knob arriving. The
  probe machine and probe fx of step 0 give each knob a different, checkable effect on the output.

## 5. Steps (each is one PR; smallest first)

Device time is the e2e run only, in minutes on DT2 and DN2 together, estimated **[E]**, to be corrected by the first run.

| Step | Content | Payoff | Cost | Device time |
| --- | --- | --- | --- | --- |
| 0 | Machines done (issue 336): the `_dv_gloc` and frame helper masks, and the rig tests over 16 tracks (all 8 knobs on DT2, the first and last track on DN2). Open: fx rows 0 to N-1 in the same shape | closes issue 336 and makes the gap 2 class visible | the fx half, 0.5 day | none (rig) |
| 1 | **Built.** The asserted groups derive from the generated cases (no `GROUPS` list), so `sample` is asserted and a group with no result fails | ends a silent drift | 0.5 day | none |
| 2 | Project save, load, restore and stall budget for machines and fx: one device test per kind on `test/sine` and `dyn-fx-gain`, every track or row, one p-lock each; load and save run under a stall limit that is named in the test record | would have caught PR 1325 in the merge gate | 2 days | about 12 minutes **[E]**: 4 runs of about 3 minutes |
| 3 | Assign, replace and reload while a project holds the module; routes on every track | the lifecycle rows with a project and a route | 2 days | about 15 minutes **[E]** |
| 4 | Pattern change keeps machine, parameters and routes | fills the last device row | 1 day | about 6 minutes **[E]** |
| 5 | `machine-minimal` and `fx-minimal` probe fixtures (one machine or fx, one page, one parameter per knob, a distinct output effect each); retire the content-module tests the matrix now covers, each deletion naming its replacement | the split becomes real: module tests shrink to what differs; fits step 6 of the conventions plan | 3 to 4 days | the removed tests' runs go away; each new fixture runs once, about 30 minutes |
| 6 | The lint rule of section 3.5 (module in no list fails), and the doc that tells an author what a module's tests may hold | keeps new modules on the suite | 1 day | none |

Steps 1, 2 and 5 are the largest payoff for the least cost. Step 5 depends on step 0 and on the probe fixtures; the others do not.
Per AGENTS.md, each step's device proof is the printed `device proof now` line, run once at a milestone; steps 0 and 1 need none.

## 6. Decisions (Em, 2026-12-21)

1. Step 2 runs in the merge gate, narrowed by area to the machines and fx services and the runtime memory. The full tier is what missed
   the project load slowdown of PR 1325.
2. The probe machine and probe fx are new, small fixtures (step 5). `demo-machine` and `demo-fx` stay UI story fixtures.
3. Syntakt: no common rig suite for now; the hardware check at the end of the milestone covers it. A peer-voice model on the rig is a
   later plan if Syntakt gains more modules.
4. No shipped machine uses the raw path, so nothing is exempt today. A future module on the raw path needs a written reason in its
   `module.toml`; the list may only shrink. Removing the raw path is a separate decision.
5. The stall budget stays per device, the value the harness uses today.
6. A content-module test that the common suite covers is deleted once the common test proves the same thing; each deletion is listed in
   its PR.

## 7. Open items

- **Retire the raw path?** No shipped machine uses it (section 4); only test fixtures do, mainly the guard's. It is the one way past the
  guard and the clamp of the contract, kept by decision D12 of `docs/design/module-sdk.md`. Removing it would drop the adapter's raw branch
  and move those fixtures to the contract. Not decided (Em, 2026-12-21). A module that needs quick extensibility uses a prototype service
  (`extensible-architecture.md` section 4.15), not the raw path.
