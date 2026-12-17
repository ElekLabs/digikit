# Syntakt shot pages (plan, 2026-12-15)

## Status (2026-12-16)

The overlay page and the wave page (phase 2) are both built on PR #1220 (branch `feat/st-second-page`). On 2026-12-16 Em checked them on a real Syntakt: the SMP and END glyphs, the encoders and the wave page work. Not merged yet.

Goal: the shot's extra pages work on the Syntakt as on DT2 and DN2: the "controls" overlay (`DK_PAGE_STOCK_OVERLAY`) and the "SHOT WAVE" page (`DK_PAGE_WIDE_CANVAS`). Today neither shows on the Syntakt: `page_rows = 0`, and the machines service keeps native pages only where the device supports them.

## Decisions

- Milestone 1 (overlay) needs no page-vector change: it draws over the stock SRC view. Done.
- Milestone 2 (wave page) changes the stock page vector. Em approved it; built (see Status).
- Page logic stays in the machines service; the patch only gives the stock view a second page and our codes for it.

## Evidence (st 1.42)

- [read] Stock has no page-count or descriptor function. The main-screen builder 0x400351fa builds the SYN page once with `SourcePageView::ctor(vec{6}, view 0x14)` from DAT_401c8268 (count 1).
- [read] `ParameterPageView::ctor` 0x4003a472 copies the vector with exact capacity (1), stores begin/end at +0x7c/+0x80, the current page at +0x90 and the view id at +0x88.
- [read] Paging is generic in `ParameterPageView::vfunc_2` 0x4003bc74: the own key advances +0x90 modulo count; keys 0xe/0xf step when count >= 2.
- [read] Knob codes come from `SourcePageView::vfunc_47` 0x40044c54 via FUN_4007ba62 (44-byte stride, table 0x41b9fc0c) and ignore the page index. Paint 0x40030b84 is shared with `MachineParameterPageView`.
- [C] The 132-byte per-type table at 0x4022b390 (FUN_400a6598) is a mute-destination list, not a page map. [Finding 177](../findings/177-syntakt-machine-registration.md) is corrected.

## Phases

| Phase | Content | Effort | Confidence |
| --- | --- | --- | --- |
| 1 Overlay page | Built (d4e2430de, now in #1220). st anchors `cf.page.fn.source_draw` 0x40030b84, `cf.machine.fn.current_track_type` 0x40030622, `cf.page.data.native_font_operand` 0x4003a340. `source_draw` hook on st draws the overlay only on the SRC view (vtable slot-2 check). The machines-service gate already allowed overlay-only pages without page rows. Emulated st device runs green (overlay, smp-turn, smp-click). checked on a real Syntakt 2026-12-16 | done | high |
| 2 Wave page | Built on #1220 (`feat/st-second-page`); checked on a real Syntakt 2026-12-16. Plan was: patch the builder's 1-entry page vector to 2 entries in expansion memory (capacity must grow, else a heap overrun); a count cut back to 1 for stock machine types; a `source_code` hook on 0x40044c54 so page 2 has its own codes; st `machine_type` and `track_sound` anchors | 3 to 4 days, plus 2 to 3 days anchors, tests and proof | about 60% |

Payoff: the shot's full UI on Syntakt, and the generic way for later modules to add pages there. Confidence is limited by the risks below.

## Risks (phase 2)

- [read] P-lock and copy-paste on page 2 reuse the page-0 codes, because `vfunc_47` ignores the page index; the hook must cover every reader of the code.
- [infer] Other readers of the vector length may exist (save, copy, display of the page marker).
- [infer] The st reader of the machine type is unverified.

## Answer (Em, 2026-12-16)

Phase 2 was started and built. It works on a real Syntakt (SMP and END glyphs, encoders, wave page). The faults seen are listed below.

## Waveform page, all devices (Em approved 2026-12-16; built in #1220 after the design-system batch merges)

Faults seen on the Syntakt:

- "NO DETAIL" overlaps "END".
- No START line or arrow was visible in one photo at zoom x8 with START 36 and END 127 (to be reproduced in a host test).
- START can pass END (the voice is then silent).
- An off-screen marker jumps to 1/8 of the view.
- One click is 1/127 of the sample at every zoom.

Plan:

- Step 2c built (#1220): the component `sdk/include/dk/ui/components/waveform.h` with metrics, stock style, stories and goldens, host tests (`sdk/tests/ui/waveform.c`), and SHOT's page on it; the `dk_sample_view_*` draw helpers are gone. Choices against stock: START's flag at the top and END's at the bottom (stock has both on one row), the active marker a solid line and the other the stock dotted one, a clear halo round every mark, a playhead of one inverted column (step 3 below: it was 2 columns with a halo while the canvas had no working XOR), the zero line only while there is no waveform, the rail between the markers and the arrows of a marker outside the view (stock draws neither).
- Drawing moves into one shared component, `sdk/include/dk/ui/components/waveform.h`: draw only, caller-owned data, no service calls, no device knowledge, NULL style = stock. Its stock style is the Digitakt II slice editor's look (finding 207, on the design-system branch until it merges) on all three devices, because the other two have no stock waveform view.
- Detail on the Syntakt (step 2e, done): every pool backing has a window source, and the samples service keeps one window request, one job cell and one result for all clients (the key carries the client). The SampleStore backing reads the entry's card file in the job queue's task (`job_post` has one contract on every device: the stock loader worker on the Digitakt II and Digitone II, the runtime's own I/O task on the Syntakt, chosen once from the port declaration in `worker/executor.rs`), in runs of 8 sectors (a run's size does not change the CPU cost of counting; on a card each command costs about 0.5 ms before its data, finding 209), and checks the content hash the entry was loaded from (a replaced file of the same length is `E_CHANGED`). The overview of an entry the shown overview is not is the same job over the whole entry, so the UI task makes no card read; one overview serves all clients and a load feeds it only for the entry last asked for.
- Behaviour is split and has unit tests. Zoom around the active marker and scroll-with-marker are control behaviour: one owner type, `SampleViewport`, in `packages/dkcontrols`, with no service vocabulary. Fetch and retry of peaks belong to the samples domain, not dkcontrols. A C page reaches it through SDK imports that the runtime provides, built from dkcontrols (one Rust implementation). The module keeps the state in its own memory as a fixed-size opaque struct, and both sides check its size. The calls are pure, `dk_sample_viewport_<verb>(&vp, inputs) -> action`, with no callbacks and no allocation. #1220 builds this first, and the design-system session adds its other controls to it. The zoom maths leaves `sdk/include/dk/sample/view.h`.
- START and END each stop one step before the other, on both pages. The module declares this as a bound between two parameters; the machines service applies it in its turn. A p-lock turn is handled by the stock firmware and is not covered. P-locked, LFO-moved or saved values that cross stay silent, as today.
- Knob step: the page on the screen sets, while it draws, the turn scale of each of its eight encoders (`dk_machine_page_set_turn_scale(slot, raw_per_step)`, raw word per emitted step), applied on top of the role's stock curve. It is the state of that page only (16 bytes in the machines service, started over by every draw), not of tracks or rows. The stock feel (acceleration, dead zone) is the same at every zoom; only the size of a step changes. Zoomed in, a click moves about one or two pixels. The display still reads 0 to 127. Stored words and both voices already use the low byte [read]; to be proven in the emulator through saving, p-locks and LFO.
- The view scrolls with the marker at the edge.
- Playhead: the real position from the voice, not an estimate. The page reads a track's position (a sample frame and an active bit); there is no callback. The frame is a sample position, so no device detail reaches the module. Each audio host supplies it: the peer on the Syntakt (the two spare mailbox words, now `playhead_select` and `playhead`, wire version 10; the voice keeps one word in its state and exports its offset, payload ABI 4; ABI 3 payloads install as voices without a playhead; built in the playhead-feed lane), the DSP reply record on the Digitakt II and Digitone II (header word 2 of the reply record, byte +0x08). Firmware addresses it needs go into `ports/` as named anchors. A device with no implementation fails the build or answers with a logged error, never silently. On the Digitone II it follows the newest note of the track. Only modules' own voices report a position; stock sample machines are out of scope.
- Step 3 built (#1220): `lane/wave-turn` merged (turn scale of the visible page, the bound, fine-word tests; machines 0.13.3 for the whole PR, log kinds 76 and 77). SHOT's wave page sets the turn scale of START and END from `SampleViewport`'s `word_per_column` (at most 256, at least 1; the first page keeps whole units). The waveform is split into `widgets/peaks.h`, `range_markers.h` and `playhead.h` (each with its metrics, style, stories and contract story; the component is their composition and the status text) over one `dk_frame_window` (`<dk/sample/frame_window.h>`), which is also the viewport's output (`dk_sample_viewport_out.window`, 24 bytes now). The viewport header moved to `<dk/ui/controls/sample_viewport.h>`. The playhead is one pixel wide and inverted. Nothing else in SHOT reads a START or END word through its high byte except the displayed number.
- Step 2d built (#1220): `dk_playhead_position(track, &frame)` (runtime 0.18.3) and the page flag `DK_PAGE_PLAYHEAD` (machines 0.13.3). The follower `Follow` (services/machines `native_page/follow.rs`) selects the page's track when the draw hook draws a page that asks, clears it when another page draws or the view leaves the top, and redraws every 75 blocks (20 Hz of the block clock) while the voice sounds plus once after it ends. Slot rule on SHOT's page: the position word carries the pool entry the voice plays (the module's 4-bit value; SHOT publishes the entry it latched at note-on, the nearest published one when the chosen entry is empty), and the page draws the line only when that entry is the one it shows, between the markers. A sample lock on a step, a modulated SMP and the empty-slot fallback are all told apart [built, correction of #1220].
- The word (one layout: `dkrt_abi::playhead`, `sdk/dsp/contract/dk_playhead.inc`, `sdk/include/dk/host/playhead.h`, `runtime/platform/peer-audio/src/wire.h`; contract tests tie them): bit 31 active, bits 29 and 30 the generation of MAIN's selection (added by the audio host in every block or frame, also when no voice sounds), bits 25 to 28 the slot, bits 0 to 24 the frame. The track left the word: MAIN's selection word (window 3 word 3, mailbox `playhead_select`) holds the track + 1 in bits 0 to 4 and the generation in bits 29 and 30. The generation is how MAIN refuses an answer made for an earlier selection.
- Frames: 25 bits are 33,554,431 frames (11.65 minutes at 48 kHz). The Syntakt's sample heap is 64,931,840 bytes, at most 32,465,920 mono PCM16 frames, so every sample the Syntakt can hold fits [D: devices/syntakt.toml]. The Digitone II's pool range (0x0ff80000 bytes) and the Digitakt II's stock slots can hold longer samples, so the voice clamps a cursor past 33,554,430 to 33,554,431 (never wraps) and `dk_playhead_position` answers `DK_PLAYHEAD_RANGE` (-4, logged once as cause 4): the line is not drawn rather than drawn in a wrong place.
- Stale answers: two generation bits name four selections. A word made for an earlier selection leaves the link within the next block (SHARC: the block tail stamps with the generation that the block's voices ran under, and the record is read at most two blocks later; peer: the receiver stamps every frame and MAIN clears the answer at each selection) [D: read, not measured]. The owner (`Playhead`) does not rely on timing: it hands out a generation only while no word of it can still be on the link (`Selection::can_advance`), that is, it hands out three generations without a word of the current one coming back and the fourth selection waits (the track stays `pending`; `position` sends it once a word shows the current generation, so a page that asks at every redraw is served). The test `a_generation_is_never_handed_out_while_a_word_of_it_may_be_on_the_link` runs every pattern of nine selects and reads.
- A second word was not needed: the mailbox and the reply record have no spare word on the Syntakt, and the 2 bits plus the owner's rule above are exact, so the smaller change (no extra word, no extra copy) is the correct one.
- Step 4 (#1220, merged main, playhead-slot and the fine step): SHOT's wave page turns START and END in fine steps once zoomed (device tests `syntakt/wave-fine-turn` on st and `wave-fine-words` zoom on the Digitone II: the stored word gets a low byte of 85 at a zoom of 4, below a unit, and the marker moves by a column; the first page keeps whole units). The Syntakt playhead test seeds two pool entries again; it cannot pass until `lane/wave-detail` gives each entry its own peaks [O]: the overview is the entry loaded last, so the plot of entry 0 is blank.
- Redraw about 20 times a second while a note plays. The cost is being measured; the fallback is to redraw only the playhead.
- Four additive SDK surfaces: page turn scale, bound between parameters, play position, sample viewport.

## Emulator measurements (2026-12-16, throwaway lane spike-playhead, not merged)

- Redraw on the Syntakt at a nominal 20 Hz: MAIN busy share 56.7% without and 57.9% with it (+1.2 points), about 114k instructions per redraw [inferred: the redraw count itself was not observed]. Most of the cost is the firmware's whole-screen present and page paint, not the module's drawing [inferred], so redrawing only the playhead would save little. Knob latency is unchanged (21.9 ms with, 23.9 ms without; 6 to 7 samples each) [measured].
- Redraw on the Digitakt II: [open], the test ticker never fired there. Key latency: [open].
- Fine words START 0x1234 and END 0x5678: the low byte survives in the stored word and reaches the voice on the Syntakt and the Digitakt II [measured]. Digitakt II and Digitone II, `modules/machine/digikit/shot/tests/wave-fine-words.device.test.ts` (START 0x3412, END 0x5634, link DSP) [measured]: a turn of START or END keeps the low byte; a project save and load gives both words back; the playback of a p-lock turned from a fine base puts a word with the same low byte into the frame the voice reads; an LFO on START moves that word and leaves the stored word as it was. On the Digitakt II the LFO's DEST controller (CC 105) clamps the index of START, END, PLAY and SMP to 25 (the stock knobs at those places are no LFO destination there), so the test writes the destination into the audio side's mirror there; the Digitone II takes the index by CC. The Syntakt is not covered for save, p-lock and LFO [open].
- Header word 2: zero in 130 samples on each of the Digitakt II and Digitone II (idle, 8 notes, sends at 127, a CC sweep) [measured]. Refscan found no stock reader, but it cannot see a pointer held in memory [read].

## Step 2d measurements (2026-12-17, emulator, #1220 lane st-second-page)

- Wave-page redraw while a 3 s note plays, over 1.8 s windows, 8 rounds each, note on the page that does not ask (no redraw) against the wave page (redraw at 20 Hz of the block clock): MAIN instructions that were not idle, per emulated second. Syntakt 107.8 M/s without, 110.8 M/s with (+2.96 M/s, about +1.6 points of busy share, 56.8 to 58.3 %, about 150k instructions per redraw); Digitakt II 74.4 M/s without, 79.9 M/s with (+5.5 M/s, +4.1 points, 56.4 to 60.5 %, about 275k per redraw) [measured; the redraw count was not observed, 20 Hz is nominal]. The Digitakt II daemon has no cf-profile: its idle count is the status counter `idle_fast_forwarded_instructions`, the Syntakt's the profile's idle samples.
- The Digitakt II's ticker fires: the service tick reads the block clock (`dk_time_blocks`, the audio block counter anchor `cf.link.site.block_isr.counter_lit`, bound on all three ports) and the device test sees the line move on the Digitakt II and the Digitone II.
- Knob latency [O]: the trial of the spike (one detent, START, stepped in emulated time) found no change within 300 ms on either device in this lane, with a note and without one, so it is not a result; the spike's figure (unchanged, 21.9 ms with against 23.9 ms without on the Syntakt) stands.
