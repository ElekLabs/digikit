# 220: a second SRC page on the Syntakt (st 1.42)

Measurement step before building the wave page (plan `docs/plans/syntakt-pages.md`, phase 2). Static reading of the st-1.42 MAIN decompile and disassembly, plus one bounded emulator run (section "Emulator run"). Marks: **[D]** read or measured once here; **[O]** open; nothing is **[V]** (a second check against image bytes is still to do).

## Result

- **[D]** One `SourcePageView` object serves every track: `MainScreenView` builds it once (`0x400351fa`, `SourcePageView::ctor(vec, 0x14)` at `0x400356dc`; on the live object the pointer is at `MainScreenView+0xc0`, measured). It is not rebuilt per track, so the page count of a SHOT track must be set **live**, not at build time.
- **[D]** The page vector has four readers of count (`end - begin`, `+0x80 - +0x7c`) and none of the entries for this view class: set-page clamp, page dots, key paging, destructor (frees `+0x7c` only). `SourcePageView::vfunc_47` ignores the page index and the entries. So a count of 2 on SHOT and 1 elsewhere is safe if the count is a pointer write on a vector whose capacity is 2.
- **[D]** Every code of a knob comes from `vfunc_47` (slot 47, offset `0xbc`) with the knob index 0..8. The turn, the held-trig p-lock, the value readout and the knob draw all call it. Two paths bypass it and read the machine row (`0x41b9fc0c`) directly: multi-track edit (`FUN_40038dae`, slot 28) and the page-name flash (`FUN_40031de6`).

## The vector and the view (ParameterPageView layout, st-1.42)

| Offset | Content | Writers |
| --- | --- | --- |
| `+0x7c` | begin of the page vector (4-byte entries) | ctor `0x4003a472` only |
| `+0x80` | end | ctor only |
| `+0x84` | end of storage | ctor only |
| `+0x88` | view id (`0x14` for SRC) | ctor |
| `+0x90` | current page | set-page `0x400378fa`, key paging `0x4003bc74` (`0x4003c524`) |

The ctor allocates `count * 4` bytes (exact capacity) from the input vector. The builder passes `FUN_4017dbfe(&vec, 0x401c8268, 1)`: `moveq 1,D1` at `0x400356be` (`7201`). Entries of the SRC view are never read: patching that immediate to `2` makes the ctor allocate a 2-entry vector (the second entry is the next word in flash, unread).

## Q1: every reader of count and `+0x90` on this view

| Reader | Address | What it does with count / page | With count 2 on SHOT, 1 elsewhere |
| --- | --- | --- | --- |
| `ParameterPageView::vfunc_4` (page paint, called by the SRC paint `0x40030b84`) | `0x4003a244` (`0x4003a380`..`0x4003a3a0`) | draws the dots (`FUN_4003a1c2`, x `0x7d`..`0x7f`) when count > 1, with `+0x90` as the lit dot | dots appear only on SHOT: the page indicator is free |
| `ParameterPageView::vfunc_2` (keys) | `0x4003bc74` | line 192: arrows 0xe/0xf step through set-page only when count >= 2 (`7 < end - begin`); line 232: the own key (view id) does `+0x90 = (+0x90 + 1) % count` and calls slot 19 and slot 20 | the SRC key toggles pages on SHOT, stays on stock tracks |
| set-page (slot 32) | `0x400378fa` | clamps the index to `count - 1` (negative to 0), stores `+0x90`, jumps to slot 20 | clamp keeps `+0x90` valid whenever count is right |
| get-page (slot 33) | `0x400378f0` | returns `+0x90` | caller `MainScreenView::vfunc_2` (`0xe/0xf` with a modifier) does get +/- 1 then set |
| destructor | `0x4017c146` | frees `+0x7c` | no dependence on capacity |
| `FUN_40037d9e` (page row of other views) | `0x40037d9e` | reads the entry at `+0x90` | slot 47 of Amp, Filter, Fx, Lfo, Master, ParametersSeqNote; **not** of `SourcePageView` |

No other reader of `+0x7c`/`+0x80`/`+0x84`/`+0x90` exists in the class family (grep over the vtables of `ParameterPageView`, `MachineParameterPageView`, `SourcePageView` and the decompile of all callers of slots 32 and 33). Copy/paste, save and restore do not touch the page: the page lives only in the view object, which is the only copy. **[O]** an indirect reader of `view+0x90` by a name-less field offset in an unrelated function cannot be excluded by grep; the emulator run below shows no such effect in the keys exercised.

Hazard: a page of 1 on a stock track after leaving SHOT. Count is a pointer write at several sites; `+0x90` must be clamped to 0 when the count drops to 1, otherwise only the key paging corrects it (`(1+1)%1 = 0` is safe, the dot paint is skipped for count 1, and `vfunc_47` ignores `+0x90`, so nothing reads past the end of the vector).

## Q2: where a knob's parameter code is read

All paths through the view read the code through `vfunc_47` (`0x40044c54` for SRC):

- turn: `ParameterPageView::vfunc_17` `0x4003b870` line 36: `vfunc_47(view, knob)` then the vtable calls at `+0x58`, `+0x5c`, `+0x60`, `+0x64` and `+0x9c`, all with the code; held-trig p-lock is among them, keyed by the code;
- key down: `0x4003bc74` (three sites, lines 49, 164, 272) for the encoder-click and the shift paths;
- paint: `ParameterPageView::vfunc_4` for each of the 8 knob cells and `FUN_40037b3c` for the ninth;
- value readout: `FUN_40039160(view, code, &flag)`, code-based (slot 21, `0x54`).

So a hook on `0x40044c54` that returns page-2 codes when `view+0x90 == 1` (and the track is a module machine) covers turn, p-lock, display, draw. The two bypasses:

- `FUN_40038dae` (slot 28, `0x70`) is the multi-track edit: for each selected track it maps the knob to a code via the **machine row of that track** (`FUN_4007ba62`), index = knob. Page 2 would write page-0 codes on the other selected tracks. Hook it too, or leave multi-track edit on page 2 as a known limit.
- `FUN_40031de6` (via `MainScreenView::vfunc_18`, `0x4003665c`) walks the 9 codes of the row to decide which page indicator lights for a changed parameter. Page-2 parameters will not light SRC. Cosmetic.

LFO destination and MIDI CC do not use the page: the LFO destination is chosen in `ModDestListView`, and a CC maps a code, not a view slot. Their rows come from the parameter table (finding 177). **[O]** not read for the new codes; the codes must be valid rows in the 521-row table copy (the `0x1f8` bounds in `vfunc_17` and `vfunc_4` are the same ones SHOT page 1 already passes).

## Q3: rebuilt on track change?

No. One `SourcePageView` for all tracks (a `std::shared_ptr` in the main screen; the same pointer after a track change, measured). Count therefore has to change with the track. The key moments are:

- **builder** `0x400356be`: patch the immediate to 2 so the ctor allocates a 2-entry vector (one byte); this gives the capacity, nothing else;
- **a refresh helper** that sets `+0x80 = +0x7c + 4 * (module machine ? 2 : 1)` and clamps `+0x90`, run at the three sites that read count: the SRC paint (`0x40030b84`, our existing `source_draw` site), the SRC key (`0x4004488e`, the `source_key` anchor, a thunk), and `vfunc_47` itself. A track switch repaints at once, and the keys that read count always come after a paint or run the refresh first.

There is no track-change observer worth hooking: the view reads the current track on demand (`vfunc_47` uses `FUN_40044bbe` and the project state).

## Q4: emulator run (st, SHOT on track 3, one fresh daemon, 71 s)

A temporary device test (not committed; it replaced `smp-turn.device.test.ts` in this lane, restored afterwards) found the view by scanning the main screen object for the `SourcePageView` vptr (`0x401ca37c`), then poked `end` (`+0x80`) from `begin + 4` to `begin + 8` (a 4-byte overrun of the 4-byte allocation; the vector was `beg 0x447d3f40, end +4, cap +4, id 0x14, page 0`, so capacity is exactly 1 as read). No fault (`expectNoFault`). Results, pixel counts are lit pixels at x 125..127 (the dot column), frames taken after a stable frame:

| Step | `+0x90` | Dot pixels | Note |
| --- | --- | --- | --- |
| count 1, page 0 | 0 | 5 | baseline |
| poke count 2 | 0 | 5 | no repaint until the next event |
| SRC key | 1 | 15 | **[D]** the key pages; two dots drawn (+10 px) |
| plain turn on SMP, page 1 | 1 | | SMP 0 to 1: the **page-0 code** moves on page 1 (`vfunc_47` ignores the page) |
| turn with the step key held, page 1 | 1 | | SMP stays 1: the p-lock path runs as on page 0 |
| SRC key | 0 | 15 | pages back, dots stay |
| turn with the step key held, page 0 (control) | 0 | | SMP stays 1 |
| SRC key, TRIG 1 (stock track, count still 2) | 1 | 15 | **[D]** same view object, no rebuild; the page is not reset by a track change |
| poke count back to 1 with `+0x90 == 1`, repaint | 1 | 5 | **[D]** dots vanish, no fault, `+0x90` left stale |
| SRC key at count 1 | 1 | 5 | **[D]** the key does nothing; `+0x90` stays stale at 1 |

What it shows: the count is a plain pointer difference, paging, dots and p-lock work with a count of 2 and no other change; the codes do not follow the page (the hook is needed); `+0x90` is not cleaned when the count drops, so `sync_pages` must clamp it. It does not show the wave page itself, the hardware look, or that no unknown reader of `+0x90` exists (**[O]**).

## Proposed hook sites (st-1.42)

| Site | Address | Kind | Content |
| --- | --- | --- | --- |
| builder page count | `0x400356be` (`moveq 1,D1`, bytes `72 01`) | byte patch | `72 02`: the ctor allocates a vector of 2 (capacity for the live count); anchor by the hash of the builder `0x400351fa` plus offset, or a pattern anchor on `moveq 1; move.l D1,-(SP); move.l #0x401c8268,D0` |
| count refresh | one helper `sync_pages(view)` | service code | `end = begin + 4 * pages(track)`, `+0x90 = min(+0x90, pages - 1)`; `pages` is 2 for a module machine with a page-2 declaration, else 1 |
| refresh call 1 | SRC paint `0x40030b84` (`cf.page.fn.source_draw`) | hook (exists) | call `sync_pages` before the stock paint, so the dots and the page are right on the same frame |
| refresh call 2 | SRC key `0x4004488e` (`cf.page.fn.source_key`) | hook (exists) | call `sync_pages` before the stock keys |
| page-2 codes | `SourcePageView::vfunc_47` `0x40044c54` (new anchor `cf.page.fn.source_code`) | hook | return the page-2 code for knob `k` when `view+0x90 == 1`, else fall through; also call `sync_pages` |
| knob turn | `0x40030070` (`cf.page.fn.source_turn`, exists, finding 199) | hook (exists) | read `view+0x90` to pick the page's row of the module's declaration for the service-owned turn |
| multi-track edit | `0x40038dae` (slot 28, new anchor) | optional hook | page-2 code of the other track; or accept the limit |

The page-name flash `FUN_40031de6` needs no hook.

Nothing changes for stock tracks: count 1 keeps the dots off, the key paging off (count < 2) and `vfunc_47` falls through.

## Revised estimate

- Builder patch, `sync_pages`, `vfunc_47` hook, anchors on st-1.42: 1 to 1.5 days (the three existing hooks `source_draw`, `source_key`, `source_turn` already carry a view pointer; the new ones are small, pure-register hooks).
- Page 2 declaration and per-track page count in the machines service (all devices: a DT2/DN2 module already has its own page mechanism, so the work is the Syntakt adapter and the shared declaration of "page 2 knob codes"): 1 day.
- Wave page draw over the stock grid for page 2 (the `DK_PAGE_WIDE_CANVAS` draw on the SRC view, the stock grid under it painted first): 0.5 to 1 day; the existing `source_draw` overlay site draws after the stock paint.
- Tests (assembly: count refresh, code hook; one device run for page key, p-lock, track switch): 1 to 1.5 days.

Total 3.5 to 5 days (down from 5 to 7 in the plan). Confidence **about 75%** (up from about 60%): the vector has no entry readers, the view is a singleton with four count readers all safe at a pointer write, and every code path used by the page reads through one slot. What remains open: the multi-track edit bypass, indirect readers of `+0x90` not found by grep **[O]**, and the hardware look at the dots and the key paging, which the emulator run (above) covers in the emulator only.

## Risks

1. **[D]** Count is a pointer; the capacity is fixed at build time by the builder immediate. A stale image or a different builder layout on another st version fails the anchor, not silently.
2. **[D]** Multi-track edit on page 2 writes page-0 codes to the other tracks unless `0x40038dae` is hooked.
3. **[O]** Whether holding the SRC key or some mode (such as soundlock) reads the page of the view at a moment the track changed and `sync_pages` has not run yet (between key and paint): one frame at most; `vfunc_47` also runs the sync.
4. **[O]** Hardware: the dots and the paging key on a real Syntakt.

## Built (branch feat/st-second-page)

The design above is implemented; nothing has run on the emulator or the device yet (device tests are written, not run).

- **Owner and rule:** `SourcePages` (`services/machines/src/source_pages.rs`): `count(type)` (1 plus each native page after the first the type has), `sync(type, cursor)` (sets the count, clamps the page) and `code(type, page, knob)` (`None` on the stock page and where the type has no such page). It reads the same `PageTable` as the page-row devices, so one module declaration gives the same pages and codes on every device (host test `one_declaration_gives_the_same_pages_and_codes_on_every_flow`). The contract stays the two native pages every device has (`PAGES`; `ck_native` refuses more, so a module that declares more fails its build on every device).
- **Firmware side** (`services/machines/dks/src/source_pages.rs`, `hooks-pages.s`): the hooks exist only where the port has the anchors, so the path is selected by the port, not by a device name: `cf.page.site.source_pages.capacity` (the count byte of `moveq 1,D1` at 0x400356be, written from `SourcePages::CAPACITY` by a one-byte patch), `cf.page.fn.source_code` (`vfunc_47` 0x40044c54, now also st) and `cf.page.fn.source_multi_code` (0x40038dae, hook `cf.page.hook.source_multi`). `sync` runs from the draw hook, the key hook and the code hook.
- **Multi-track edit [D]:** `FUN_40038dae(view, track, code_of_first_track, knob)` returns the code for `track`; the hook answers the page's code of that track's own machine type (`cf.project.fn.track_type`), and 0 (no code) for a track whose type has no such page, so the edit never writes a first-page parameter of another track. **[D]** code 0 is the firmware's own skip: the caller is the multi-track loop `FUN_4003b016` (slot 23, over the 12 tracks); after its slot-28 call (`movea.l (0x70,A0),A0`, `beq.b LAB_4003b082` at 0x4003b0ee) a returned 0 goes to the next track, and the single-track turn (`ParameterPageView::vfunc_17`, 0x4003b870) returns at once on a 0 code. A code 0 never reaches a parameter write. `SourceKnob::multi_code` (`services/machines/src/source_knob.rs`) makes the decision (unit test).
- **Page-name flash `FUN_40031de6`:** not hooked; page-two parameters light no SRC indicator **[O]** (cosmetic).
- **LFO and MIDI CC [D]:** the wave page binds parameters the first page holds too (`ck_native` refuses a binding to a parameter the machine does not own), so its codes are existing rows of the parameter table and the LFO destination list and CC mapping need no change. The guessed gesture did not reach the Syntakt's LFO (CC 105 and 109 are the Digitakt II and Digitone II numbers: START took one value for 8 s of emulated time); its own LFO numbers, destination list and written word are not in `devices/syntakt.toml`, so it needs the destination path of `ModDestListView` (finding 177) before a test can run **[O]**; no test is kept for it.
- Device tests: `modules/machine/digikit/shot/tests/syntakt/second-page.device.test.ts`. **[O]** The multi-track edit has no test: no key gesture of the Syntakt reached it in the emulator (on the wave page with SHOT on tracks 3 and 4 a turn alone writes START of the selected track; a turn under TRK held + TRIG 4, TRIG 3 + TRIG 4 held, FUNC + TRIG 4 held, or TRK then TRIG 4 tapped writes no base word on either track, the held-key turn being the p-lock path); the selection mask (Project+0x15e2, written through a virtual setter with no direct caller) is set by a gesture not found yet. The per-track code lookup is covered by the `SourceKnob` unit tests (`services/machines/src/source_knob/tests.rs`).
