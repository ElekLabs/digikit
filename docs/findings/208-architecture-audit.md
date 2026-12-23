# Architecture audit: coupling, cohesion, locality, duplication and naming

A read of the services, the runtime, the SDK and the host packages at `cdf915b1ff` (2026-12-17), made for the [extensible architecture plan](../plans/extensible-architecture.md). It is the evidence behind the plan's work list. Line numbers are from that commit.

Marks, for source code here: **[V]** read or measured twice, by an agent and again by the author; **[D]** read or measured once; **[O]** open. Nothing was run on an emulator or device.

## 1. Locality: how many places a change touches

| Change | Places today | Mark |
| --- | --- | --- |
| A change inside one service (#1235, #1242) | 17 to 22 files, nearly all in that service | [V] |
| A declaration several parts read: actions and key bindings (#1222) | 155 files in about 35 areas | [V] |
| A new kind of sound module: filters (#689, never merged) | 171 files, build objects included | [V] |
| A new module kind, lists only | about 12 hand-edited files | [D] |
| A parameter on a machine | 5: the builder call, `[uses]`, the DSP word order, the glyph, and the ID header for a new machine | [D] |
| A firmware value for a service | the port declaration, its `users` list, the manifest once per device, the extern, the trait and its fake | [V] for `sequencer` |
| An SDK call | the import file, `order.toml`, the export in `builder.rs`, and a version in up to three files | [D] |

Between services: of the commits with hand-written service changes, 15 of 194 in November and 10 of 150 in December touched three or more services [V]. Counting every file gives a far higher number, which is wrong: it comes from build objects that used to be committed.

Between services and flashed code: 11 of 48 service commits from 10 to 17 December also changed flashed code, down from 37 of 140 in the second half of November [V].

`machines` is the hotspot, with 50 commits in December against 11 for the next busiest service [V].

## 2. Import loops inside services

Measured over `crate::` paths between top-level modules, tests excluded [V]. The "loop" is the largest set of modules that all depend on each other.

| Service | Two-way imports | Largest loop |
| --- | --- | --- |
| fx | `builder`/`wants`, `dsp`/`fx`, `fxpage`/`fxsend` | 8 of 12 modules |
| lfo | `graph`/`records`, `lfo`/`records`, `records`/`shapes`, `records`/`validate` | 8 of 9 |
| machines | `apply`/`machines`, `build`/`declared`, `machines`/`records`, `modules`/`rows`, `parking`/`unload` | 6 of 28 |
| samples | `events`/`peakwin`, `store_pool`/`table`, `table`/`tracks`, `tracks`/`writes` | 4 of 11 |
| project, sequencer, shortcuts | none | none |

**[C]** The table counts the largest loop. The tool that holds the ratchet (`tools/nx/layercheck/service-loops.mjs`, baseline `config/service-loops-baseline.json`) counts every module that lies on a cycle of any length, so its numbers are larger where a service has more than one loop or a loop of three or more: `fx` 8 of 11, `lfo` 8 of 9, `machines` 11 of 30, `samples` 8 of 11, `sequencer` 2 of 30 (the table said none), and 0 for `bitmap`, `project`, `rows` and `shortcuts`. The tool reads each `use` tree (groups, nesting, renames, `super::`) and leaves `#[cfg(test)]` modules out; its first version missed grouped imports, and reading them added edges to `machines` but no module to a loop of any service [V]. It also reads `#[path]` modules, a `super::` inside an inline `mod`, `'"'` and raw strings, a `#[cfg(test)] mod x;` anywhere (and `pub(crate)` or other attributes on an inline one) and paths with no `use`; that left `sequencer` at 2 of 30 (one edge, from a `#[cfg(test)] pub(crate) mod fake`) and `fx` at 11 modules (`test_lock` is a test module) [V]. Not read: a path a `macro_rules!` builds from its arguments.

In `lfo` the cause was the crate's constants, which sat in `records.rs:26-40`; the split into `shape`, `shape_table` and the other parts took the loop away: `lfo` is 0 of 10 now (the 8 of 9 above is the count before the split) [C]. In `machines` it is the owner file, which its own parts import.

## 3. Files that hold several concepts

All [D]. "Move" means it can be proved without a device. "Owner" means it needs a new type.

| File | What it mixes | Where it should go | Kind |
| --- | --- | --- | --- |
| `fx/src/builder.rs` (695 lines) | record types 34-92, sizing 106-156, collection 158-337, gate wrappers 343-470, lowering 472-547, route flags 549-590, commit 611-694 | one file each, as `machines/src/build/` already has | move |
| `fx/src/dsp/mod.rs` (578) | table reads 16-55, queries and setters 57-185, clear 187-231, checks 243-325, claim and release 327-383, publishing 385-459, table check 466-516, guard 518-575 | one file each; the setters at 97-143 change rows from outside | move, then owner |
| `fx/src/routing.rs` (504) | text lines 74-137, the UI trait 36-72, routing 155-423 | text and popups apart from routing | move |
| `fx/src/fxpage/apply.rs:14-123` | one function: text, codes, kit values, list, send, glyph | an `Effect` owner | owner |
| `fx/src/fxsend/apply.rs:30-138` | route decision, saved amounts, cell choice, row lease, list | `Effect::set_route` and the placement decision | owner |
| `machines/src/apply.rs:59-283` | `fill_rows`: machines, parameters, pages | the shared `DeclaredUnits` | owner |
| `machines/src/machines.rs` (546) | test helpers 138-290, provider 350-487, ticker, status | split by part | move |
| `machines/src/slots.rs:255-284` | click functions beside `Slots` | `clicks` | move |
| `machines/src/unload.rs:20-64` | placeholder rows | `parking` | move |
| `samples/src/table.rs` (543), `peakwin.rs` (515), `tracks.rs` (456) | pool table, peak windows and streaming under one owner | one folder each | move |
| `project/src/engine/mod.rs` (422) | a second owner, stages, the tick | `project_service`, `stage` | move |
| `lfo/src/graph.rs` | drawing 22-95, storage 97-182 | `tiles`, `picture_store` | move |
| `rows/src/lib.rs` (234), `bitmap/src/lib.rs` (175) | code in `lib.rs` | named files | move |

## 4. Long argument lists

67 service functions take six or more arguments besides `self`, and 17 take eight or more [V, by script]. The largest:

- `PeakWindows::window`, 13 (`samples/src/peakwin.rs:446`); `Samples::peaks_window`, 11 (`samples.rs:105`); `Backing::peaks`, 10 (`backing.rs:54`). One request type covers all three.
- `PageTable::register`, 11 (`machines/src/native_page/table.rs:71`).
- `fill_rows`, 9 (`machines/src/apply.rs:59`); `write_knob_row`, 9 (`fx/src/fxpage/tick.rs:99`); `lower_param_row` and `lower_fx_param_row`, 9 (`rows/src/lib.rs:41`, `:121`). A parameter type covers these.
- `page_add_fx_param`, 8, twice (`fx/src/builder.rs:248`, `:434`).

## 5. Failure handling

**Silent today**

- A refused FX send, two paths: no free send (`fx/src/fxsend/apply.rs:79`, which has no `else`) and a refused row (`:126-133`) [V].
- A full shortcut queue drops the call (`shortcuts/src/shortcuts.rs:68-76`) [V].
- An LFO number taken over is not logged (`lfo/src/lfo.rs:202`) [V]. The other two fallbacks in that function are not faults: `start_in` refuses a missing table, and a failed save is retried at the next boot.
- `call_if_bound` (`machines/dks/src/guard.rs:6`) makes a missing firmware function a no-op [V].
- A missing pass counter reads as 0 (`sequencer/src/pass_counters.rs:34`) [V]. Any error reading a step list becomes "no list" (`sequencer.rs:100`) [V].
- Pool events are posted with the result ignored (`samples/dks/src/glue.rs:21`, `:143`, `:149`) [V]. Whether one can be lost in practice is [O].
- An unknown device means "samples are not in the store" (`samples/src/files.rs:9-14`) [D].

**Loads that do not undo themselves.** The loader calls `detach` after a refusal, so these matter only where `detach` misses something [O].

- `fill_rows` writes parameters, pages and machines with no undo, and leaves `steps` and `glyphs` set (`machines/src/apply.rs:128`, `:222`, `:273`) [D].
- `fx` and `machines` commits can leave earlier units declared when a later one fails (`fx/src/builder.rs:657-675`, `machines/src/build/commit.rs:81-96`) [D].
- `lfo` can return an error after publishing (`lfo/src/records.rs:186-195`), and ignores a failed restore (`:182`) [V].
- `clear_fx_rows` forgets live values before the step that can fail (`fx/src/dsp/mod.rs:223-226`) [D].

**Calls into module code that bypass the core:** clicks (`machines/src/slots.rs:56-60`) and page draw and input (`machines/dks/src/native.rs:323-346`) [V].

## 6. Naming and consistency

All [D].

| Today | Better |
| --- | --- |
| `fxpage`, `fxsend` | `effect_pages`, `send_cells` |
| `machines`: `info`, `slots`, `modules`, `list`, `steps`, `check`, `paramapi`, `registry` | `registry_words`, `clicks`, `module_machines`, `machine_list`, `parameter_ranges`, `load_check`, `parameter_access`, `row_owners` |
| `rows` in both `fx` and `machines` | `effect_rows`, `voice_rows` |
| `fx`: `rule`, `wants`, `slots` (an empty file) | `effect_rule`, `row_wants`, delete |
| `project`: `engine`, `Project<H>` beside `ProjectService` | one owner, named once |
| `samples`: two types named `Req` | `PoolRequest`, `PeakRequest` |
| `sequencer`: `Silence`, `Taken`, `Change` | `SkipMask`, `ClaimRefused`, `StepGate` |
| `CFx`, `CPage`, `CParam`, `CMachine`, `DKRT_MF_*` | the words written out |

- **Verbs.** Taking something: add, claim, register, bind, put, publish, open, hold. Giving it back: release, remove, free, forget, clear, unbind, retract, detach, drop.
- **Files in `dks/src`.** The exports are in `builder.rs` in three services, `glue` in two and `exports.rs` in one.
- **Errors.** `Status` in `sequencer` and `shortcuts`, plain integers in `samples` and `project`, both in `lfo`.
- **Duplicate constant.** `MAX_STEPS` and `STEPS`, both 128, in `sequencer`.

## 7. Duplication

| What | Where | How alike | Mark |
| --- | --- | --- | --- |
| Sizing a module's declarations | `fx/src/builder.rs:108-156`, `machines/src/build/collection_size.rs` | the same two functions with different names | [V] |
| Glyph drawing glue | `dks/src/glyph.rs` in both, 65 and 67 lines | about 10 lines differ | [V] |
| Collected pages and parameters | `fx/src/builder.rs:47-66`, `machines/src/build/collection.rs:25-58` | same idea, different fields | [V] |
| Commit phases | `fx/src/builder.rs:619-694`, `machines/src/build/commit.rs:12-101` | same steps | [D] |
| Claiming and publishing DSP rows | `fx/src/dsp/mod.rs:327-459`, `machines/src/dsp/claim.rs:12-185` | same skeleton, different layouts | [D] |
| Giving rows back | `fx/src/fxpage/tick.rs:137-144`, `machines/src/unload.rs:98-112` | same loop | [D] |
| Saving and loading the number map | `machines/src/assign.rs`, `lfo/src/lfo.rs:96-128` | about 20 lines. The rule itself is shared | [V] |
| The same again for filters | `filter.rs` in #689 | a third copy | [V] |
| `copy_text` | `fx/src/fxpage/record.rs:29`, `machines/src/registry.rs:67` | identical | [D] |
| Text length scans | `project/dks`, `samples/src/files.rs`, `dkrt_abi::mem` | three versions | [D] |
| Route names | SDK, record flags, `fx` twice, saved setting, describe word, `chain`, host packages | eight or more | [D] |

Alike but not duplicates: the guard counters in `machines` and `fx`, settings keys, the port file builder and reader.

## 8. The runtime

- `CoreApi` has 52 methods [V]. `link_drain`, `table_put` and `table_row` have no service caller [V]. `table_row` is the only lookup of a row by key, so it may be wanted.
- Methods with one service behind them [V]: `fx` has `link_set`, `link_confirmed`, `link_errors`, `link_forget`, `pool_claim`, `pool_release`, `reload_when_possible`. `project` has `irq_restore`, `selection_add`, `settings_changed`, `settings_overlay_set`, `store_find`. `samples` has `job_post`, `job_cancel`, `link_submit`, `link_result`, `storage_stat_head`. `machines` has `legacy_state` and `legacy_state_clear`.
- `Payloads` has no shipped user, only fixtures. `ProcessorPart` has one, `machines` [V].
- Module kinds are named in the core: `abi/src/dsp.rs`, `abi/src/keys.rs:18-20`, `package/dsp/mod.rs`, `report.rs:72-86` [D]. #1043 reworks the DSP loader.
- A page canvas exists in `core/ui` and in `machines`, tied together by a conformance test [D].
- A service hears only about modules that need it. An optional need counts when the service is present (`lifecycle/src/graph.rs`, `services_of`) [V]. Only a hard need makes the loader look for a service on the card (`loader/plan.rs:50-67`) [V].
- Resource pools are declared by `machines` (5), `fx` (5) and `lfo` (1). `sequencer`, `shortcuts` and `samples` limit tracks, binding slots and pool entries with counts of their own, and `project` declares nothing [V]. `shortcuts` does declare its use of one row of `key_subscribers`.
- Run-time claims on a pool exist (`pool_claim`, `pool_release`), used only by `fx` [V].
- No shipped service imports another [V]. Seven fixture modules import a service, and no fixture service does [V].
- `fx` and `machines` each build one ColdFire object for DT2 and DN2 and choose the device at run time (`dks/module.toml`) [V]. `sequencer` builds one per device.

## 9. The SDK

Most calls follow `dk_<service>_<noun>_<verb>`, open with `dk_x_open(ctx, &out)` and return 0 or a negative `DK_E_*`. These do not [D]:

- **Names.** Verb before noun: `dk_machine_add_page`, `dk_fx_add_page`, `dk_fx_set_routes`, `dk_fx_set_mix`. Named for the page: `dk_machine_page_add_param`, `dk_fx_page_add_param`. No service in the name: `dk_selected_track`, `dk_device_track_count`, `dk_alloc`, `dk_log`, `dk_sink_set`, `dk_intro_take`, `dk_record_add` and others in `runtime.toml`.
- **Opening.** `dk_machine_add` and `dk_fx_add` return a handle. `dk_ui_view_open` returns one too, while `dk_ui_menu_open` means "show". `dk_project_*`, `dk_job_*` and `dk_io_*` have none.
- **Errors.** Builders return a placeholder and report at the end of `init`, so every `void` setter fails silently. `dk_ui_menu_new` returns NULL. Six `dk_ui_*` calls return -1. Separate lists exist for parameters, samples, jobs, I/O, the chooser and data.
- **Callbacks.** `host_cmd_fn` has no `arg`. In `files_event_fn` it is last and in `intro_frame_fn` second. The action callbacks are not in `handles.toml`.
- **Untyped pointers.** `dk_ui_menu_new`, `dk_ui_view_open`, `dk_ui_text_input`, `dk_ui_choice`, most `dk_project_*` reads, the sink setters.
- **Who serves a call.** 103 imports were served by the runtime image when `sdk-versioning-by-service.md` counted them, the rest by services. Since then much of the runtime loads from the card. Which calls now run in flashed code is [O].

**Parameters.** Machines use whole knob steps with raw = step × 256. Effects use decimals. Settings fields, menu values and workbench settings each have their own form.

**Callers of `dk_machine_param_get` and `_set`:** `modules/machine/digikit/shot/src/module.c:113` and `:129`, for the sample picker, and the fixture `native-page` (get only) [V].

**What `shot` needs beyond a plain table** [D]: click handlers with an argument, two canvas pages with draw and input functions, one parameter on two pages, a local knob, latched and tune-role parameters, a row template, a per-device tune knob, and code in `init` and `fini`.

## 10. Host packages

- **Device files.** General readers in `packages/devices`, `packages/test-support/src/emulator/device-data.ts`, `packages/patchkit-firmware/src/devdata.rs` and `packages/emulator/device-profile` [D].
- **Module-kind rules.** "Needs no DSP" is written out in `apps/web/src/data/shipped.mjs:15`, `tools/devtools/sdk_hashes.mjs:52`, `tools/nx/module-manifests.mjs:48` and `tools/nx/device-tests.mjs:508` [V]. Kind lists are in `packages/workbench-core/src/modules/module-path.ts:5-14`, `tools/patchkit/pk_new.py:30-36`, `apps/web/src/data/modules.ts:144` and `packages/patchkit-module/src/module.rs:994-1004`.
- **Reaching inside another package** [V]: `test-support` imports source files of `workbench-core`, `dk-session` and `runtime-abi` by path in five places.
- **A source file importing from UI:** `workbench-core/src/transfer/env.ts:18` [D].
- **Device names in code:** 11 comparisons in `packages/sharc-rig-kit/src` [V], outside the lint.
- **Firmware layouts in tests:** `tests/regression/runtime/fx-track-ui.ts:52-69`, `fx-pages-ui.ts:32` [D].
- **Large files** [D]: `patchkit-gen/src/devgen.rs` 3,888 lines, `patchkit-contract/src/sdkgen.rs` 3,231, `patchkit-apply/src/apply.rs` 3,053, `patchkit-module/src/dkm.rs` 2,695, `module.rs` 2,502, `fwgen.rs` 2,467, `dk-session/src/dkupload-core.ts` 2,396.
- **The upload protocol** has a Rust implementation and a TypeScript one. How far they differ is [O].
- **Sound as they are:** the ten patchkit crates' dependencies, generated files in two languages, `dkports` as the one port reader, `module-path.ts`.

## 11. Not read closely

`machines/src/native_page` and `peer_voices`, most of `project/src/engine`, `samples/src/store_pool`, the bodies of the largest runtime files, the platform C code, the emulator, `tools/` below its top level, and most tool modules.

## 12. A fault in the method

On macOS, `git grep -E` does not support `\b` and returns nothing instead of an error. Two "no match" results in the first draft were wrong for that reason, including "no module calls `dk_machine_param_get`". Every "no caller" claim here was repeated with `git grep -P`, after checking that the pattern finds a known use.
