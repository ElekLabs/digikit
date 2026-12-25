# The pattern page of the trig keys: one project-settings value (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** read from the bytes and seen on the emulator here (2026-12-18, DT2, DN2 and ST), **[D]** read once from disassembly, **[O]** open. Addresses are DT2 1.17 unless named.
Why it matters: mantra's device page draws the 16 steps the trig keys show (docs/plans/sequencer-change.md 12.8), and the service answers `dk_sequencer_page` from this value.

## Result

- **The page is one number for all tracks, kept in the project's settings, not in a view [V].** `PatternGridView::vfunc_18` (finding 205 section 1) takes the step as `page * 16 + key`; the page comes from `FUN_4004ad58(*(view + 0x80))` (DN2 `FUN_40046d9e`, ST `FUN_40020172`; one hash, `e1cb57c1...`, on all three, declared `cf.page.fn.view_page`). It is the sibling of `cf.page.fn.view_track` (`FUN_4004abb8`): both call vtable slot 0x28 (`Value<projectSettings_t>::vfunc_10`) of the object they are given and read a word of the record it returns, +8 the selected track and +0x18 the page. The object is the project's settings (`cf.project.fn.settings`: project + 0x30), so it outlives every view. The record is at `*(settings + 0x10)`; the Project pointer is the variable the singleton getter reads (DT2 0x44f370a0, DN2 0x446488d0, ST 0x444e23f4; `cf.project.value.project_ptr`). DT2: project 0x45139c40, settings 0x45139c70, record 0x4293681a (a long at an odd-numbered even address; the firmware reads it unaligned). DN2: project 0x4484bbf0, record 0x42432a61.
- **PAGE changes it only in grid recording [V].** With RECORD off, PAGE, LEFT and RIGHT left it alone on DT2 and DN2 (length 48, so three pages). With RECORD on, each PAGE press stepped it 0, 1, 2, 0 (it wraps), on DT2 and DN2. LEFT and RIGHT did not move it in the same state (the arrow cases of `PatternGridView::vfunc_2`, codes 0xd and 0xf, clamp at the ends and need a state this run did not reach **[O]**).
- **The setter is `FUN_4004e2d8(settings, page)` [V].** A page below 1 is 0; a page at or past `ceil(length / 16)` of the selected track is 0 (the length is `FUN_4003f328(project, track)`, which asks the step list first: `FUN_4003eae6` on the track record +0x2c, then `FUN_40054a6c` or `FUN_4003eb16` **[D]**, the step-list count when there is one). It runs on a change of track, on the PAGE and arrow keys of `PatternGridView::vfunc_2`, and from `FUN_4005b3bc`, `FUN_4005b4b8` and `FUN_4005b542`. A change of track runs it with the page now: page 2 with the length 16, then TRIG 2 in TRK, made the page 0 on DN2 (DT2: page 1 stayed on a track of the same length, 48); a page that still exists is kept [V].
- **ST behaves the same [V].** Its pattern is in mode 1, so the length of a track is its own length word, not the pattern's (the length word written here was not the one used). On track 12 (the selected one at start in the emulator because auto-NO pressed TRIG 12, [213](213-euclid-freeze-and-trig-setters.md) section 8; one page) PAGE left the page at 0; after TRK + TRIG 2 (a track with more pages) PAGE stepped it 1, 2, and TRK + TRIG 1 kept page 2. DN2: the reader, setter and project variable are the same functions by hash; ST's are at the addresses below.
- **A shorter track does not move the page by itself [V].** After the pattern length was written as 16 with the page at 2, the value stayed 2 (DN2) until a key or a track change set it again; the keys then show steps past the length, which the stock draws as past-length (layer 1). `dk_sequencer_page` reports the raw value.
- **The page does not follow the playhead [V].** With the page at 1 and the transport playing for 6 emulated seconds on a 48-step pattern (DT2 and DN2, RECORD on) the value stayed 1. The stock has no setting that makes it follow **[D]** (no other writer of +0x18 was found: `FUN_4004e2d8` is the only store).
- **The value is not tied to grid recording or to a view [V].** It was read from guest memory with no view of the pattern open and with a module page on top; the module page (mantra) returns 0 for PAGE and the press reached the firmware (`key-capture.device.test.ts`, "PAGE under the knob page...").

## Per device

| Item | DT2 1.17 | DN2 1.12 | ST 1.42 | Mark |
| --- | --- | --- | --- | --- |
| Reader of the page (`cf.page.fn.view_page`) | 0x4004ad58 | 0x40046d9e | 0x40020172 | **[V]** |
| Reader of the track (`cf.page.fn.view_track`) | 0x4004abb8 | 0x40046bfe | 0x4001ff74 | **[V]** |
| Setter `FUN_4004e2d8` (same strict hash on all three) | 0x4004e2d8 | 0x40049a96 | 0x40022a10 | **[D]** |
| Project pointer variable | 0x44f370a0 | 0x446488d0 | 0x444e23f4 | **[V]** |


## How the service reads it

`dk_sequencer_page` calls `cf.project.fn.singleton`, `cf.project.fn.settings` and `cf.page.fn.view_page` (plain reads, UI task) and returns the word. No state is kept in the service. `dk_sequencer_position` is `cf.sequencer.value.current_step[track] % length` (the step-list reduction of finding 196 section 5), and `E_STATE` while `cf.project.fn.transport_state` says stopped.
