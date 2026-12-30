# The `machines` service by concept (plan step 3b)

Status: **built.** Agreed with Em, 2026-12-24; steps 5 and 6 decided smaller on 2026-12-26 (section 4). Steps 1 to 4 were built on 2026-12-25 (section 2.1 lists what that PR left out), the owners of section 2.1 in #1530, step 5 in the third PR. Step 6 was built on 2026-12-26, after runtime 0.21.0, in a PR of its own (section 4.1). Facts were read from PR #1220 (`feat/st-second-page`), the base. Rules: plan 4.6, [architecture rules](architecture-rules.md), [firmware wiring](firmware-wiring.md).

## Decisions (Em, 2026-12-24: yes to all three)

1. **One built file per device** (Digitakt II, Digitone II, Syntakt), as `sequencer` has. **[C] 2026-12-26: not built** (section 4, step 5): the Digitakt II and Digitone II go on sharing one file that chooses at run time.
2. **Calls into a module's page code go through the core** (plan decision 21), which checks that the module is still loaded. This adds one entry to the runtime interface. Recommended.
3. **The builder and the native pages stay where they are.** The parameter table (rest of 3d) deletes the builder, and the parameter page work replaces the pages. Restructuring them first would be thrown away.

## 1. Before steps 1 to 4

`machines` already had one owner (`Machines`, `machines.rs`) with private parts. What was wrong was around it:

- 27 public modules lay flat in `src/`; nothing showed which belonged together.
- Five import loops: owner with `records`/`apply`/`dsp`; `slots`-`records`-owner; `parking`-`unload`; `modules`-`rows`; `build`-`declared`.
- Eleven test-only methods, one fixed `TRACKS = 16`, three safe methods that read a caller's pointer.
- 16 firmware functions were skipped without a word when their address was missing (`call_if_bound`; gone with step 5).
- One file served two devices, so every device difference was a run-time check.

## 2. After

```text
services/machines/src/
  machines.rs       the owner: holds the parts, decides nothing itself
  registry.rs       the row counts and the owner of each machine row, which most parts read
  published.rs      what the MODULES reply reads, written by whoever changes a machine or voice row
  module_report.rs  the MODULES reply of one module record
  type_numbers.rs   which number each machine has; type_numbers/: carry, type_tables
  machine_list.rs   the list the user picks from; machine_list/: image_table, selection_view
  module_records/   a module's records arrive and leave: records, check, record_rules, apply, unload, parking
  voices/           what the DSP or the peer CPU plays: voice_rows, voice_ranges, voice_faults, dsp/, peer_voices/
  controls/         what the user does with keys and encoders: click_queue, held_keys, key_capture, knob_turns, row_gate
  device/           facts of the device the service is built for: device_profile, service_device, machine_tracks
  native_page/      unchanged (decision 3), with source_pages, source_knob, track_machine and, from step 5, machine_type
  declared/         what a module declared of the machines (was build/)
services/machines/dks/src/   the service over the firmware: hooks, calls, native pages
```

The owners below are the target; `MachineList` is one already, the other two are not yet (section 2.1). Agreed on 2026-12-25: two owners, `TypeNumbers` and `Voices`, and no `Controls` wrapper over the parts in `controls/` (design: `docs/design/machines-owners.md`).

| Owner | Owns | Verbs |
| --- | --- | --- |
| `TypeNumbers` | the number of each machine, what is parked, the map carried over a reload | plan, park, take back, carry |
| `MachineList` | the entries and their order | build, find, refresh |
| `Voices` | the voice rows, claims, placeholders | claim, place, release |

Parts take what they need as arguments and never import the owner; that removes the loops. Tables that assembly or tools read by address (`DKRT_MF_TAB`, `DKRT_ASSIGN`) stay at fixed places behind their owner.

### Folders, and why these (step 3)

The layout first agreed made folders import each other both ways (`tools/nx/layercheck/service-loops.mjs` counts the top-level modules). The layout above has no loop:

- **`module_records/` holds `parking` and `unload`,** not `type_numbers/`. A module's records arrive and leave here; parking keeps the place of an absent module.
- **`registry` stays at the top.** It holds the row counts and owners that most parts read.
- **`published` stays at the top and reads no voice data itself.** The voice rows come from the caller, so `voices` can publish without an import of the report.
- **No `report/` folder.** `voice_faults` keeps what the DSP reports per voice, `record_rules` is a load rule, and only `module_report` is a report: one file.
- **`voice_ranges` is in `voices/`:** it keeps the ranges a voice reads its words in.

| Before | After |
| --- | --- |
| `assign.rs` | `type_numbers.rs` |
| `declared.rs` (`Declared`) | `voices/voice_ranges.rs` (`VoiceRanges`) |
| `rows.rs` (`VoiceRows`) | `voices/voice_rows.rs` |
| `guard.rs` (`Guard`) | `voices/voice_faults.rs` (`VoiceFaults`) |
| `slots.rs` (`Slots`) | `controls/click_queue.rs` (`ClickQueue`) |
| `steps.rs` (`Steps`) | `controls/knob_turns.rs` (`KnobTurns`) |
| `paramapi.rs` | `controls/parameter_access.rs`, since replaced by `parameter_store.rs` ([parameter access](parameter-access.md)) |
| `list.rs` | `machine_list.rs` (`MachineList`) |
| `info.rs` | `machine_list/image_table.rs` |
| `validate.rs` | `module_records/record_rules.rs` |
| `modules.rs` | `module_report.rs` |

Names that assembly or tools read (`DKRT_*`), exports and log kinds do not change.

### 2.1 What the first PR leaves out

- **The owner objects `TypeNumbers` and `Voices`** (`docs/design/machines-owners.md`). Numbers and voice rows are still changed by free functions over fixed tables (`type_numbers.rs`, `voices/dsp/`, `voice_faults`). They are a step of their own: a second PR before step 5, after lane `pair-gate`, which edits the same files.
- **The machine contract and `machine-minimal`** (section 5). They move to the parameter table (Em, 2026-12-25): a module's rows exist only after its ColdFire `init` has run.
- **SHOT's device tests.** They are sorted, and none can go whole. Four pairs with the same setup become one file each, in a small PR of its own (Em, 2026-12-25).
- **Test-only methods that stay,** each behind `cfg(any(test, feature = "test-support"))`:
  - `Machines::bind_params_for_test`: `tests/file.rs` makes the owner by hand, because its stub image has no registry for a real start.
  - `Machines::register_page_for_test`: the same tests have no loaded module that registers a page.
  - `Machines::steps`: a test declares a knob's range without a commit.
  - `OpenCollection::set_args_for_test`: a test of `apply` has no commit before its attach.
- **Open:** `runtime/core/sdk/src/sticky.rs` and `sdk/src/lib.rs` still name `assign.rs` (now `type_numbers.rs`). A change there re-keys every object, so it waits for the next change of the SDK.

## 3. What differs by device

One question has two answers: which machine the page shows. `native_page/machine_type.rs` holds both behind one trait, `MachineTypeFacet` (no default method): `Asked`, where the firmware has a function for the type of the selected sound (Digitakt II, Syntakt), and `Read`, where the service reads the selected sound, the browser's or else the track's, with the copy of the stock type reader (Digitone II). Each takes only the firmware calls its own devices have, passed in, so that host tests run both over made-up pages. `dks/src/native.rs` picks one by the image table word `READER_REAL`, and each call is direct: `call_if_bound` is gone, and a port that lacks an address one of its ways calls stops the build (`[[firmware]] devices`, 3d PR B). `MachineTypeFacet` takes the page and gives a value and holds no state, so that it can move out for the filters (plan 4.6).

**The track limit is per device (#1495).** The Syntakt has 12 tracks, and only the first 8 are digital. `controls/row_gate.rs`, `controls/click_queue.rs` and `native_page/track_machine.rs` ask `device/machine_tracks.rs`, which refuses a track that can hold none of our machines. The count (16, 16 and 8) is in the service's own device table (`device/service_device.rs`, generated from the device files), not in `DeviceProfile`. Nothing of ours writes to an analog track (Em's rule).

## 4. Pull requests

The steps below, in this order, in **three PRs**: steps 1 to 4 are the first (built), the owner objects of section 2.1 the second, and steps 5 and 6 the third (Em, 2026-12-24: steps 5 and 6 together). Each step has its own commits. The full integration tests run once per PR, at its end; between steps only the tests of the changed crates run. "Same bytes" means every built file is identical, so no device run.

| Step | Content | Proof |
| --- | --- | --- |
| 1 | The hook list generated from `module.toml`; the stale README | same bytes, or layout only as in #1466 (then the machine tests run once) |
| 2 | Loops cut, `_for_test` methods gone, fields private | same bytes; host tests |
| 3 | Moves into the folders of section 2 | same bytes; moved-lines check |
| 4 | The standard service suite replaces the old contract tests and part of `state` and `file` tests; the machine contract of section 5 moved to the parameter table (section 2.1) | tests only |
| 5 | `MachineTypeFacet` with its two ways, `call_if_bound` gone, the three methods `unsafe`. **Built** | device run |
| 6 | Page calls through the core (section 4.1). **Built** | device run |

Decided with Em, 2026-12-26, against the first form of steps 5 and 6:

- **No file per device and no third build of the service.** The Digitakt II and Digitone II differ in one question, which the image word already answers at run time; a third build would add a build and a card file to hold one branch.
- **No `VoiceHostFacet`.** Where a machine's sound is made is already picked at build time: the cargo feature `peer-audio` gives that file its own parts.
- **No `SourcePagesFacet`.** The live page count already runs only where the port has the capacity anchor, and the patch installs only there.
- **Page calls through the core come later.** They add an entry to the runtime interface, so they wait for the shortcuts session's runtime 0.21.0 and do not take a version step beside it.

### 4.1 Page calls through the core (step 6, built)

- **Entry:** `CoreApi::call_module_args(owner, generation, f, args)` (`dkc_call_module_args`) is `call_module` for a callback of two or three words. The system package enters it through `call_module` with a trampoline, so the resident core is unchanged and needs no flash.
- **Record:** a page in the table keeps its module's owner and load generation (`ModuleInstance`, runtime/core/abi/src/module_callback.rs), as each parameter row's click action does; `native_page/module_content.rs` makes both calls, `draw` and `input`.
- **Gone module:** the core refuses the call, the draw hook answers "stock" and the turn goes to the stock edit. An unload still removes the pages first.
- **What a page callback gains:** it runs with its module as the running source, so its log lines carry the module's name, and calls that need a running module are answered. A fault record took only the phase from this: it named a module when the PC was in that module's code, and names the running module otherwise only since the fault record's `SITE_RUNNING`.
- **Cost:** one redraw of the `test/native-page` page on DN2 1.12 (emulator, PC probe from the entry of `dks_native_draw` to its return) takes 99,153 instructions before and 98,913 after (median): no visible cost, so no exception. `machines.dks` grows by 240 bytes on DN2 and the system package by 228.
- **Version:** none is due. No module import and no service's surface changed. The service ABI fingerprint moved (`gen_svc_abi.rs`), so service files and the system package ship together, as they do with 0.21.0.
- **Not changed:** the click action of a parameter (`dk_machine_param_on_click`) is still called directly by the service (`controls/click_queue.rs`). It is no page call.

Two fixes went ahead of these steps as PRs of their own: machine knobs are LFO destinations again (#1489, [finding 237](../findings/237-lfo-destination-list.md)), and nothing of ours writes to an analog track of the Syntakt (#1495). An LFO's depth is not scaled to a knob's range; that comes with our own LFO (Phase 4).

The test that was missing, a machine of ours on the Digitone II asserted in its sound, exists: `tests/voice/voice-path.device.test.ts` runs on every device and checks the pitch and level of `test/sine`. No saved data changes in any step: the machine numbers in saved projects come from `type_numbers`, whose tests pin them first.

## 5. Tests

- **Unit:** each part of section 2 is built on its own with plain arguments: numbers from a list of machines and a saved map, list order from entries, a press or turn from an event. No service start, no lock, no fake core where a value will do.
- **Contract:** the standard service suite for the lifecycle, and one suite for the facet that both ways run, over made-up pages: the browser's sound wins over the track's, an unknown type has a defined answer, a barred track gets nothing of ours.
- **Integration:** the service file built for each device starts, stops and reloads in the assembly tests; every hook resolves.
- **Machine contract (agreed with Em, 2026-12-24; moved to the parameter table, Em, 2026-12-25; not built), integration level:** what every machine must do on `machines`, written once and run for every machine module on every device it supports. The [common module suite](../plans/common-module-suite.md) already does this for the sound, on the SHARC rig; this adds the other half, which only device tests cover today. No firmware boots.
  - Cases: every declared knob gets its row, range, default and page place; every knob is an LFO destination; the machine is in the list once, under its label; a second load changes nothing; a refused load leaves nothing behind; unload gives back every row, voice and number; a reload keeps the machine's number.
  - Selection is by place, with no list to maintain: a module under `modules/machine/<author>/<name>/` is found and gets its own target. The expected values come from what the module declares. The cases live in `services/machines/tests/machine_contract/`.
  - The level comes from the file name (`*.integration.test.ts`) or, for Rust, from a target the existing rules can place; no hand-written level (`workspace:test-levels`).
  - The probe fixture `machine-minimal` (common module suite, step 5: one machine, one page, one parameter per knob) is built with it, as the first subject.
  - **When a device test may go:** only when the lower test runs the real code on both sides of the call. A case that runs against a fake replaces nothing. Whole files are the aim, because the boot and the image build are most of the time.
  - SHOT's device tests were sorted in step 4 (agreed with the session of the test-structure plan, 2026-12-24): none can go whole (section 2.1).
  - A module's own `tests/` holds only what is special to it (SHOT: sample picking, slices, playhead). A test there that repeats a contract case is deleted, and the PR names the case that replaces it.
- **Device:** only what the firmware shows. The existing machine tests are enough for step 5. A device test is deleted when the levels above make its assertion, so the number goes down, not up.

## 6. Size

Memory: no growth. Card: the same two files. Measured per PR; if a device's file grows by more than 1 KB, the PR says why.

## 7. Risks

- **Page calls through the core cost time** inside a drawing hook. Measured (section 4.1): not visible.
- **#1220 changes until it merges.** Its merged version was read again before step 1.
- **Other sessions** build on `machines` (workbench, sample pool). Each gets a notice before step 3, the one that moves files.

- **With a step key held** a turn locks the step, and a set changes the track's base value, the sample pick that a press opens included ([parameter access](parameter-access.md), rule 1 of `set`, agreed). A set is not refused then; only TRK, FUNC and PAGE make it answer "held". Two sessions reported the pick as a fault (2026-12-24); the agreed rule keeps it.

## 8. Not in this step

The builder and the pages (both with the parameter table), new machine features, and any analog track on the Syntakt.
