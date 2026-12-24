# The `machines` service by concept (plan step 3b)

Status: agreed with Em, 2026-12-24, all three recommendations. **Built: steps 1 to 4** of section 4 (the generated hook list, the import loops cut, the folders and names, the standard service suite); section 2.1 lists what this PR leaves out. Steps 5 and 6 are not built. Facts were read from PR #1220 (`feat/st-second-page`), the base. Rules: plan 4.6, [architecture rules](architecture-rules.md), [firmware wiring](firmware-wiring.md).

## Decisions (Em, 2026-12-24: yes to all three)

1. **One built file per device** (Digitakt II, Digitone II, Syntakt), as `sequencer` has. Today the first two share a file that chooses at run time. Recommended.
2. **Calls into a module's page code go through the core** (plan decision 21), which checks that the module is still loaded. This adds one entry to the runtime interface. Recommended.
3. **The builder and the native pages stay where they are.** The parameter table (rest of 3d) deletes the builder, and the parameter page work replaces the pages. Restructuring them first would be thrown away.

## 1. Today

`machines` already has one owner (`Machines`, `machines.rs`) with private parts. What is wrong is around it:

- 27 public modules lie flat in `src/`; nothing shows which belong together.
- Five import loops: owner with `records`/`apply`/`dsp`; `slots`-`records`-owner; `parking`-`unload`; `modules`-`rows`; `build`-`declared`.
- Eleven test-only methods, one fixed `TRACKS = 16`, three safe methods that read a caller's pointer.
- 16 firmware functions are skipped without a word when their address is missing (`call_if_bound`).
- One file serves two devices, so every device difference is a run-time check.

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
  controls/         what the user does with keys and encoders: click_queue, held_keys, key_capture, knob_turns, parameter_access, row_gate
  device/           facts of the device the service is built for: device_profile, service_device, machine_tracks
  native_page/      unchanged (decision 3), with source_pages, source_knob, track_machine
  build/            unchanged (decision 3)
services/machines/dks/src/
  device/           step 5: the per-device part, one implementation picked once
    dt2.rs  dn2.rs  st.rs
```

The owners below are the target; `MachineList` is one already, the other three are not yet (section 2.1).

| Owner | Owns | Verbs |
| --- | --- | --- |
| `TypeNumbers` | the number of each machine, the map carried over a reload | plan, carry |
| `MachineList` | the entries and their order | build, find, refresh |
| `Voices` | the voice rows, claims, placeholders, faults | claim, place, release |
| `Controls` | queued presses, held keys, knob turns | press, turn, drain |

Parts take what they need as arguments and never import the owner; that removes the loops. Tables that assembly or tools read by address (`DKRT_MF_TAB`, `DKRT_VROWS`, `DKRT_ASSIGN`) stay at fixed places behind their owner.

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
| `paramapi.rs` | `controls/parameter_access.rs` |
| `list.rs` | `machine_list.rs` (`MachineList`) |
| `info.rs` | `machine_list/image_table.rs` |
| `validate.rs` | `module_records/record_rules.rs` |
| `modules.rs` | `module_report.rs` |

Names that assembly or tools read (`DKRT_*`), exports and log kinds do not change.

### 2.1 What the first PR leaves out

- **The owner objects `TypeNumbers`, `Voices` and `Controls`.** Numbers and voice rows are still changed by free functions over fixed tables (`type_numbers.rs`, `voices/dsp/`, `voice_faults`). They are a step of their own: a second PR before step 5, after lane `pair-gate`, which edits the same files.
- **The machine contract and `machine-minimal`** (section 5). They move to the parameter table (Em, 2026-12-25): a module's rows exist only after its ColdFire `init` has run.
- **SHOT's device tests.** They are sorted, and none can go whole. Four pairs with the same setup become one file each, in a small PR of its own (Em, 2026-12-25).
- **Test-only methods that stay,** each behind `cfg(any(test, feature = "test-support"))`:
  - `Machines::bind_params_for_test`: `tests/file.rs` makes the owner by hand, because its stub image has no registry for a real start.
  - `Machines::register_page_for_test`: the same tests have no loaded module that registers a page.
  - `Machines::steps`: a test declares a knob's range without a commit.
  - `Builder::set_args_for_test`: a test of `apply` has no commit before its attach.
- **Open:** `runtime/core/sdk/src/sticky.rs` and `sdk/src/lib.rs` still name `assign.rs` (now `type_numbers.rs`). A change there re-keys every object, so it waits for the next change of the SDK.

## 3. What differs by device

One trait per question, no default methods, so a device without an answer does not compile:

```rust
/// The machine type of the sound selected on the machine page: the browser's sound, or else the track's.
pub trait MachineTypeFacet { fn machine_type(page: &MachinePage) -> MachineType; }

/// The pages of a machine beyond the first, where the device has room for them.
pub trait SourcePagesFacet { fn capacity(page: &MachinePage) -> u32; }

/// Where a machine's sound is made: the DSP, or the peer CPU.
pub trait VoiceHostFacet { type Host: VoiceHost; }
```

`dks/src/device/<device>.rs` implements them; `lib.rs` picks one by the build's device feature. Then `call_if_bound` goes: a function every device has is called directly, one that only some have lives in that device's file, and a missing address stops the build (3d PR B). The 19 firmware names that nothing uses leave the manifest.

**The fixed 16 tracks are wrong on the Syntakt (found 2026-12-24, read, not run).** `paramapi.rs` refuses a track above 15 when a module sets a knob. The Syntakt has 12 tracks, and only the first 8 are digital, so a module that names track 8 to 11 would reach the sound of an analog track. No module does: SHOT names the clicked track, which plays SHOT and so is digital. `DeviceProfile` gets `machine_tracks` (16, 16 and 8; from `[digikit] tracks`, or `[adapter.peer_audio] digital_tracks` where the device file has it), `target` takes it as an argument, and a host test on every device's profile checks the first refused track. Nothing of ours writes to an analog track (Em's rule).

**Files of step 5.** The questions are traits in `services/machines/src/` (`machine_type_facet.rs`, `source_pages_facet.rs`, `voice_host_facet.rs`), beside the code that asks. The answers are in `services/machines/dks/src/device/{dt2,dn2,st}.rs`, one file per device with all its answers; `device.rs` picks one by the build's feature. `MachineTypeFacet` is written so that it can move out for the filters without a change to its callers: it takes the page and gives a value, and holds no state. How and when it moves: plan 4.6.

## 4. Pull requests

The steps below, in this order, in **three PRs**: steps 1 to 4 are the first (built), the owner objects of section 2.1 the second, and steps 5 and 6 the third (Em, 2026-12-24: steps 5 and 6 together). Each step has its own commits. The full integration tests run once per PR, at its end; between steps only the tests of the changed crates run. "Same bytes" means every built file is identical, so no device run.

| Step | Content | Proof |
| --- | --- | --- |
| 1 | The hook list generated from `module.toml`; the stale README | same bytes, or layout only as in #1466 (then the machine tests run once) |
| 2 | Loops cut, `_for_test` methods gone, fields private | same bytes; host tests |
| 3 | Moves into the folders of section 2 | same bytes; moved-lines check |
| 4 | The standard service suite replaces the old contract tests and part of `state` and `file` tests; the machine contract of section 5 moved to the parameter table (section 2.1) | tests only |
| 5 | One file per device, the facets, `call_if_bound` gone, tracks from the device profile, the three methods `unsafe` | device run |
| 6 | Page calls through the core | device run, shared with 5 |

**Before step 1, a small PR of its own: module knobs are LFO destinations again** (Em, 2026-12-24: by default, machine knobs only; [finding 237](../findings/237-lfo-destination-list.md), issue #1464).

- `services/machines/src/apply.rs` sets the row's destination word itself, right after `lower_param_row`. Effect and send rows, `services/rows` and the flashed image do not change.
- The value comes from the device profile: all LFOs of the device. No template decides it any more.
- Values stay safe without new code: an LFO adds to the raw word and ignores the knob's range, but the voice adapter clamps every word to the machine's declared range before the machine reads it (`MODULE-AUTHORING.md`), and the Syntakt's voice host does too. Only ColdFire code that reads the live word itself (SHOT's drawing and sample picker) is checked.
- Not scaled: the LFO's depth is in raw knob units, as for stock knobs. On a knob of 0 to 15 a full-depth LFO therefore sits at the ends most of the time. Scaling the depth to a knob's range would be ours to add, and is not part of this fix.
- Tests: a host test that every knob kind on every device has the word; the SHOT case on the Digitakt II is enabled again; one Digitone II case with an on/off knob. Device run: the machine tests on both, listed first.

Step 5 also adds the missing test: a machine of ours on the Digitone II, asserted in its sound. Steps 5 and 6 share one device run at the end: about 20 tests on three devices, listed exactly before it starts. No saved data changes in any step: the machine numbers in saved projects come from `type_numbers`, whose tests pin them first.

## 5. Tests

- **Unit:** each part of section 2 is built on its own with plain arguments: numbers from a list of machines and a saved map, list order from entries, a press or turn from an event. No service start, no lock, no fake core where a value will do.
- **Contract:** the standard service suite for the lifecycle, and one suite per facet that all three device implementations run, over made-up page memory: the browser's sound wins over the track's, an unknown type has a defined answer, capacity 0 means one page.
- **Integration:** the service file built for each device starts, stops and reloads in the assembly tests; every hook resolves.
- **Machine contract (agreed with Em, 2026-12-24; moved to the parameter table, Em, 2026-12-25; not built), integration level:** what every machine must do on `machines`, written once and run for every machine module on every device it supports. The [common module suite](../plans/common-module-suite.md) already does this for the sound, on the SHARC rig; this adds the other half, which only device tests cover today. No firmware boots.
  - Cases: every declared knob gets its row, range, default and page place; every knob is an LFO destination; the machine is in the list once, under its label; a second load changes nothing; a refused load leaves nothing behind; unload gives back every row, voice and number; a reload keeps the machine's number.
  - Selection is by place, with no list to maintain: a module under `modules/machine/<author>/<name>/` is found and gets its own target. The expected values come from what the module declares. The cases live in `services/machines/tests/machine_contract/`.
  - The level comes from the file name (`*.integration.test.ts`) or, for Rust, from a target the existing rules can place; no hand-written level (`workspace:test-levels`).
  - The probe fixture `machine-minimal` (common module suite, step 5: one machine, one page, one parameter per knob) is built with it, as the first subject.
  - **When a device test may go:** only when the lower test runs the real code on both sides of the call. A case that runs against a fake replaces nothing. Whole files are the aim, because the boot and the image build are most of the time.
  - SHOT's device tests were sorted in step 4 (agreed with the session of the test-structure plan, 2026-12-24): none can go whole (section 2.1).
  - A module's own `tests/` holds only what is special to it (SHOT: sample picking, slices, playhead). A test there that repeats a contract case is deleted, and the PR names the case that replaces it.
- **Device:** only what the firmware shows. The existing machine tests are enough for steps 5 and 6; the one new test is the Digitone II sound. A device test is deleted when the levels above make its assertion, so the number goes down, not up.

## 6. Size

Memory: no growth. Card: three files instead of two; each should be smaller than today's shared one, because it holds one device's code. Measured per PR; if a device's file grows by more than 1 KB, the PR says why.

## 7. Risks

- **Page calls through the core cost time** inside a drawing hook. Step 6 measures a full page redraw before and after; if it is visible, the exception is written down instead.
- **#1220 changes until it merges.** Its merged version is read again before step 1.
- **Other sessions** build on `machines` (workbench, sample pool). Each gets a notice before step 3, the one that moves files.

- **Known fault, fixed after the moves in a PR of its own:** with a step key held, a turn locks the step, but a press on the same knob (and the sample pick it opens) changes the track's own value. Two sessions reported it (2026-12-24). `HeldKeys` in `controls/` gets the one rule for both, `slots` and the parameter setter ask it. It changes behaviour, so Em sees it first.

## 8. Not in this step

The builder and the pages (both with the parameter table), new machine features, and any analog track on the Syntakt.
