# DIGIKIT menu on the device: build plan

Status: 2026-12-25. Merged: steps 1 to 4 (#1286, #1294, #1334, #1365), step 5 part 1 (#1398: the RIGHT panel, INFO as label/value rows, `ScrollView`, the component catalogue, the A/B tool), the text-page fix (#1400, step 7), step 8 (PR B, #1421), and their prerequisites: the parameter page and `dk_focus` from the system package (#1374), grouped list headers (#1371), the contract coverage gaps (#1372), the browser stock comparison fixes (#1392), the host-proven device selection (#1395) and the `dk_focus` chord push (#1396). Merged since: #1405 (STE doc comments for the ui headers) and #1406 (stock scroll and sample browser findings 233 and 234). Merged since: #1469 (step 10, shared UI code in the system package). Merged since: #1491 (the chooser screen and the sample texts and rules, steps 8b and 9). Built, not merged, three PRs in this order: the PR that finishes the menu (step 5 part 2 and step 6, with ABOUT, the DIGIKIT root, HEALTH and MEMORY as views, and step 11, mantra on the shared parameter page); step 18; then one PR with the SDK clean-up (steps 13 and 15) and the track and project managers on the design system (Em, 2026-12-25: clean-up and managers are one PR). The runtime 0.21.0 changes are not in it. Steps 12 and 16 are dropped. Section 4 lists each remaining step with its owner, files, design, checks, seam tests, order and status. Design source: [design-system](../design/design-system.md) "DIGIKIT menu redesign" and sections 16 and 17; Em's answers are recorded in section 2.

Facts: the menu is `runtime/apps/digikit-menu` (C screens over our components; the rules are Rust in `dkrt-menu-list`). SETTINGS > DIGIKIT opens our own root view with ABOUT, HEALTH, MEMORY, MODULES and SHORTCUTS; MODULES is the browser view, and the stock list, the stock INFO page and the stock text pages are gone. It calls `dkrt_scan` / `dkrt_fit`. The approved screens are the `menu-*` stories (`sdk/stories/scenarios/`). Dialogs stay the stock ones.

## 1. Goal and out of scope

Goal: MODULES becomes our own list: stock preset-browser layout (tall selected block with scrolling name, status word at the left and kind tag at the right; compact rows with check, name and short tag), a LEFT panel (SORT, FILTER, later SEARCH), a multi-select FILTER check list, a filter bar at the foot, INFO as label/value rows, and APPLY n CHANGES? kept.

Out of scope: tags ([module-tags](module-tags.md), later), icons, services as rows, SEARCH, ABOUT/HEALTH/MEMORY restyle (their look stays stock; their behaviour is the text-page fix, step 7, merged), stock dialogs (stay stock until their own A/B), Syntakt.

## 2. Principles and decisions (Em)

**Standing rules (Em, restated 2026-12-23).** Every step follows them. A reviewer checks them before Em sees a PR.

- Composable, unit-testable code. One implementation per format and rule (DRY). Separation of concerns. Single responsibility: one owner per state, named as a noun, with private state and verb methods.
- Use the established patterns and conventions of the repo: immediate mode, size-first structs, imports served from the package, plain code with effects passed in.
- No foot-guns: a module that forgets a step or passes a wrong value gets the right behaviour or a loud refusal, never a silent wrong one.
- Test pyramid: unit first, integration for seams, the fewest device runs. Use contract tests on the common code paths instead of fanning out device tests. A device test asserts only what the firmware or hardware shows.

**Decisions of 2026-12-22 and 2026-12-23.**

- **Catalogue rule.** Screens use the components of the catalogue (design-system section 17) and never another component's internals. A new look is a new component or a style, with an owner and a story.
- **Host-proven UI paths.** A UI change that the host stories and key-script scenarios prove selects no device runs. Changed goldens or a changed canvas provider select only the viewers. One device test per seam (imports, view lifetime, firmware key routing). Implemented by #1395.
- **No basic device check for a host-proven-only change.** If only host-proven paths changed, the PR needs no basic device check.
- **Immediate mode and `cbSize`.** A component keeps no pointer to module data. The module gives its data on every call in a size-first bundle (`dk_focus_sources`). Every struct that crosses an interface starts with a `uint32_t size`, set by one constructor and read by `dk_ui_style_load`. One source per kind: a second list on a page is refused loudly.
- **Panels and INFO go into `dk_focus` in PR B.** The menu's left panel, its right panel and the INFO page become `dk_focus` components. There is no separate follow-up.
- **Text pages through a package-registered service.** The system package registers `ui.text_page`; core/ui calls it. One `ScrollView` copy lives in the package. No package means no page, with a logged refusal (`UI_OPEN_TEXT_PAGE`); never a stock list with a hidden cursor.
- **Doc comments in Simplified Technical English (STE).** Every SDK header symbol gets a doc comment in short active sentences. `sdk:docs:check` counts what is missing.
- **Milestone reviews.** Em reviews at milestones, not per PR. A reviewer sub-agent reads each whole diff before the PR opens. Findings left open go in the PR body.
- **Components step 2 (2026-12-23).** One PR after PR B moves ten components into the package (step 10).
- **Chooser screen design (2026-12-23).** Approved with O1 to O6 (step 9).

**Earlier decisions.**

- **Kind source (2026-12-17).** A header IDENTITY entry (type, category, author, version) written by `patchkit pack` from `module.toml`; kind, category and author are read from it, not inferred. The menu shows and filters by category (one table: category to tag and words); type stays internal for runtime and loader. Proposal, not a decision: old files fall back to inference for one release.
- **Category dictionary (option a).** The category table lives in `sdk/decl` and is generated for Rust, C and TS.
- **Services are dependencies, not rows (2026-12-17).** A service is never listed and SERVICE leaves the filter. A module whose hard service need is unmet is hidden from the MODULES list, from the scan's `SCAN_NEED_UNMET` flag and only when the services listing is complete (#1286); there is no NEEDS SERVICE status word. A service present on the card counts as available. Open follow-up: an "unknown" service status needs an ABI change.
- **Sort keys:** NAME, KIND, LOADED (no SIZE).
- **Layout (2026-12-17):** the stock preset-browser layout, no bank or slot. Selected block: big name (scrolls, a digikit choice; stock hard-cuts), status word at the top left (LOADED, LOAD, UNLOAD pending, NEEDS UPDATE, TOO BIG), short right-aligned text kind tag (SYN, FX, TOOL, LFO; icons are out of scope). Compact rows: check, name (cut; only the selected block scrolls), short tag. Size is not in the list; it is on INFO.
- **Filter:** multi-select check list, active filter shown by the bar at the foot; hidden pending rows stay pending and count in APPLY n CHANGES? (the bar shows `+n HIDDEN`).
- **Loading:** check list with APPLY n CHANGES? kept; the RIGHT panel keeps LOAD/UNLOAD for one immediate action.
- **Capacity:** measured through the existing fit rule (`runtime/core/fit`: `fits_now` / `take` over CAPACITY pools, the set checked with the other ticked modules): one owner, no duplicate.
- **Scan cap: 128** (replaces the old cap of 32).
- **List model location (option b, 2026-12-19):** the list model links inside the system package with a small hand-written header; the screen moves to Rust once components are package imports.
- **NEEDS UPDATE** status: later, from the stale-module check.

## 3. Owners

| Owner | State | Verbs | Home |
| --- | --- | --- | --- |
| Module catalogue | One entry per module: id, kind, category, author, version, size, needs, compat, loaded, unmet-service flag, fit verdict | refresh, entry(i), fits(i) | runtime (extend `dkrt_scan` / `dkrt_fit`; Rust) |
| Selection set | ticked rows, pending changes, saved selection | toggle, count_changes, apply, drop | menu app (`g_sel_of`, `changes` today); keep, isolate |
| Module list model | filter mask, sort key, visible index map, cursor | set_filter, set_sort, rebuild, hidden_pending_count, visible(i) | system package (option b), pure functions over the catalogue |
| Browser view | scroll state, drawn via `dk_browser_list`, `dk_selection_block`, `dk_scroll_text` | draw, advance(ms) | menu app on `dk_ui_view_open` |
| Panels | left/right panel state, filter check list | open, navigate, choose | SDK `side_panel`, `check_list`; menu supplies items |
| Key router | the section 15 table of the design-system plan | route(event) | view pool (Rust, shortcuts session); menu supplies `input` |

The list model is plain code with effects passed in, so host tests run it over a fake catalogue.

## 4. Steps

### 4a. Done

| Step | What | PR | Proof that stays |
| --- | --- | --- | --- |
| 1 | Catalogue: kind, category, author, unmet flag, fit text (module IDENTITY, scan, CardListing; runtime 0.19.0) | #1286 | unit over fixture headers; integration packed round trip; device `menu`, `fits-*` |
| 2 | List model and selection set (`dkrt-menu-list`; scan cap 128) | #1294 | unit in `dkui-host`; device `menu`, `apply-live` |
| 3 | Browser view on our components, behind a debug switch (BROWSER row, debug module only) | #1334 | stories as goldens; integration view lifetime; device `menu-browser` (dn2) |
| 4 | LEFT panel, FILTER check list, filter bar, empty message; one draw function `browser_screen.c` | #1365 | unit `dkrt-menu-list`; host `browser_view.rs`; stories `menu-proposed-*` |
| 5, part 1 | RIGHT panel (LOAD or UNLOAD, INFO), INFO rows (`info.rs`, `info_screen.c`), `ScrollView`, catalogue (section 17), A/B tool `tools/devtools/menu-ab.mjs` | #1398 | unit, host, key-script stories `info-page-scenario-*`; A/B on dt2 |
| 7 | Text-page fix: `ui.text_page` hook, seven `dkrt_ui_text_*` exports, finding 232 (resident minor 10) | #1400 | unit slot lifetime; device `core-only`, `reload-menus`, `ui` (dn2) |
| 5, part 2 | MODULES opens the browser view; the stock list, the stock INFO page and their duplicate formatting are gone. ABOUT, HEALTH, MEMORY and the DIGIKIT root are views too (logo, value rows, gauges). Rules in `dkrt-menu-list` (`Selection`, `ApplyRun`, `about`, `health`, `memory`, `root`) | this PR | unit; host `menu.rs`, `browser_view.rs`; stories `menu-*`; device `apply-live`, `reload-menus`, `zero/menu` |
| 6 | Key routing: the views take their own keys and leave the rest to the view pool's key default (an unused TRIG stops, transport, TRK, FUNC and TEMPO pass); while an apply runs the list's keys are held | this PR | host `menu.rs` `every_screen_takes_its_own_keys_and_leaves_the_rest`; the default itself: `dkrt-ui-views` |
| (prerequisites) | Parameter page and `dk_focus` from the package (0.20.2); grouped list headers; coverage gaps; stock bearing fix; host-proven selection; chord push (0.20.3) | #1374, #1371, #1372, #1392, #1395, #1396 | stories and goldens |

### 4b. Remaining, in order

Steps 8 to 10 are merged; steps 11, 13, 15 and 18 are built and wait to merge (see the status at the top). Open: step 14 (partly done) and step 17. Steps 12 and 16 are dropped.

**Step 8. PR B: the list component served from the package.**

| Field | Content |
| --- | --- |
| Goal | One list owner: `dk_focus` serves a LIST component to modules, and the menu's list, side panels and INFO page all run through one `Focus`. |
| Owner | This session (lane `list-component`). |
| Files | `runtime/core/focus/src/{list.rs, component.rs, focus.rs, state.rs, c_api.rs, verbs.rs, host.rs}`; `packages/dkcontrols` (`Control::key_code`, `Rows`, `Sources`); `sdk/include/dk/ui/controls/focus.h`; `sdk/include/dk/ui/components/browser_list.h` (size-first structs, draw bodies leave); `runtime/apps/ui-components/src/browser_list.c`; `sdk/decl/imports/runtime.toml` and `package/imports.rs`; `runtime/core/menu-list/src/{browser.rs, capi.rs}`; `runtime/apps/digikit-menu/src/{browser_view.c, browser_screen.c, info_screen.c, shortcuts_draw.c}`; `column_row.h` (mark column). |
| Design | [design-system](../design/design-system.md) sections 16 and 17. The list design is Em-approved 2026-12-22 (revision 2): immediate mode, `dk_focus_sources`, list draw reads the library's cursor, no `page_rows`, `Chord` as `#[repr(C)]` equal to `dk_chord`, `uint32_t` sizes, one list per page. Em, 2026-12-22: the left panel, the right panel and INFO go into `dk_focus` in this PR. |
| Also in it | The SHORTCUTS page's mark column folds into `column_row` (one character before the keys column: `!` priority clash, `*` stock, `P` page-only, `+` changed), with a story. Tell the shortcuts session when the API is fixed, so their page can move to `dk_focus_add_list`. |
| Checks | Unit: header lists (skips, all headers, shrinking rows); `ListGlue` over a fake `Host` (bad `size`, null items refuse once and change nothing); `Control::key_code`; `rebuild` returns the row of the same module. Stories: `browser_list` goldens on dt2, dn2 and st must not change (that proves the move is pure); key-script stories for the list (UP, DOWN, FUNC page move, level turn, YES, NO, header skipped, release of a taken press). Integration: a module with `dk_focus_add_list` loads on a runtime with the import and is refused on an older one; the `size` growth test; the menu view opens, draws and closes without leaking. |
| Device seams | `menu-browser` on dn2 (view lifetime and a real key through the pool). No viewers if goldens and the provider do not change. |
| Depends on | #1396 (merged). The shortcuts session adds a chord assembly test once this lands: tell them. |
| Status | Done: merged (#1421). |

**Step 8b. Panel and scroll C verbs (PR B follow-up, O1).**

| Field | Content |
| --- | --- |
| Goal | Modules can add a `Panel` and a `Scroll` (INFO text) component to `dk_focus`; the chooser is their first user. |
| Owner | This session. |
| Files | `focus.h`, `runtime/core/focus` (`Component::Panel`, `Component::Scroll`, verbs), `sdk/decl/imports/runtime.toml`, `package/imports.rs`, a fixture module for the seam test. |
| Design | Chooser design (step 9), section 6. Same conventions as PR B (immediate mode, size-first, since-raised imports). |
| Checks | Unit over the owners; key-script stories for panel open, YES on an action, NO closes, INFO scrolls to both ends; integration: import resolves, older runtime refuses. |
| Device seams | None beyond the PR B seam. |
| Depends on | Step 8 merged. Must merge before step 9. |
| Status | Merged (#1491), in one PR with step 9: the panel and scroll components, the list action `DK_FOCUS_LIST_ADJUSTED` and the draws that read the focus (`dk_focus_panel_draw`, `dk_focus_scroll_page_draw`, `dk_focus_list_draw_plain`) are internal to the system package; no module imports them yet. Seam test `the_header_drives_a_panel_and_a_scroll_page`; stories `scroll-page-*`, `plain-list-*`. |

**Step 9. Sample chooser screen.**

| Field | Content |
| --- | --- |
| Goal | The sample chooser draws on our components, off the firmware `dk_ui_menu` lists. Each level (slot list, browser) is a screen state with its own `dk_focus`. |
| Owner | This session for the screen. The Sample transfer session keeps `sdk/include/dk/chooser/logic.h`, the flow in `sdk/src/chooser/chooser.c` and the pool rules in `sdk/src/sample/picker.c`, and it accepted the design (revision 3, 2026-12-23). Tell them when step 9 starts. Their background-loading plan #1347 changes only `picker.c` and `logic.h`, in separate commits we follow. |
| Files | The chooser view is a composite component of the system package (`runtime/apps/ui-components/focus/chooser_view.c`, header `<dk/ui/controls/chooser_view.h>`): two `dk_focus` (one per level, each with its own list; going back to the slot list restores its cursor), the side panel and the INFO page. `sdk/src/chooser/screen.c` and `screen.h` own the module's view and state and the one close that waits for the view to go. The flow (`chooser.c`) gives a size-first row source and an event table (`picked`, `back`, `panel_open`, `action`, `walk`). The sample texts and rules are package imports (`<dk/chooser/logic.h>`: `dk_sample_slot_*`, `dk_chooser_row_*`; `dk_path_split`). Stories `chooser-*`. |
| Rows are pulled | The view asks `count()` and then `cell(row)` for the rows of its window only. The flow owns every row index, including `..`, the status rows (READING, LIST ERROR, empty text) and `+N MORE`; the view invents no row. There is no push of all rows, no `set_rows`, no tick and no `refresh`: the view pool redraws every pass and the view pulls. `count()` is 0 until the listing is DONE or ERROR, so no row the listing still writes is read. `dk_chooser_open` clears the stale state, and `dk_chooser_fini` cancels a pending close and closes the screen (safe to repeat). After a late listing the flow calls `select(at + 1)`; the view applies it on the next draw and clamps to the rows that exist. |
| The cell | Plain data: `left`, `char name[]` (a copy, never a pointer into `g_rows`; at most about 8 cells x 80 bytes of scratch per draw), `right` (the tail, and the size text such as `92K`, which the cell builder formats), and a separate `current` flag (no `mark`: nothing reads it). The current row keeps `>` in the left text (`03>`, as today); the mark is only LOADING or ERROR. The flow copies each cell before the next call (`entry_path` uses a shared scratch buffer). |
| Pool tails | Tail `!NO MEMORY` (does not fit now) and `!TOO LARGE` (never fits); messages INSUFFICIENT MEMORY and SAMPLE TOO LARGE. A slot with a held sample and a wanted one that waits, loads or was refused shows the held name with the wanted tail. The cell function `dk_sample_slot_cell` lands with today's states (UNUSED, QUEUED, LOADING, READY, the error tails) and gains held, wanted and header-known in their loading PR (#1347), one table row each. `dk_sample_pool_row_text` and `_err_tail` go. |
| Look (Em, 2026-12-23, O6) | The browser level follows the stock sample browser (finding 234): plain compact rows under a folder bar, the window follows the cursor, FUNC pages by 7, the level knob does nothing, FUNC+LEFT/RIGHT and NO walk folders, RIGHT opens the file menu. The slot list keeps the preset-browser look until a stock check says otherwise. |
| Other approved choices (O1 to O5) | O1 panel and scroll C verbs first (step 8b); O2 the waveform later, as its own component once #1347 gives the header-known window read; O3 settled by the cell copy; O4 the screen source lives in `sdk/src/chooser` as shared module source; O5 the pull replaces the tick. The `leave_browser` close and reopen workaround goes only after each level has its own `dk_focus` and the emulator shows the view-pool close order. INFO pages are snapshots taken when they open; text wraps by width (`WRAP 16` and `dk_chooser_wrap` go). |
| Em's four conditions (2026-12-22) | (1) `picker.rs` assertions ported one for one, with an old-to-new mapping; (2) every implicit firmware-list behaviour tested (the state change shown on the next pull, panel keys, message windows, long names, stories on all three devices); (3) device proof: `shot-picker` on dt2, `smp-click` on st, `smp-turn` on dn2 and st, plus screenshots; (4) the `shot.dkm` size change reported per device. |
| Checks | Unit: `dk_sample_slot_cell` gives the exact row text per state (state, index, current to left, name, right, current); `count()` is 0 while READING. Host: the screen over a view pool that closes late (`sdk/tests/chooser/screen.c`); the size rules and key routing of the chooser view (`runtime/core/focus/tests/c/chooser_view.c`). Contract: `runtime/platform/ui/host/tests/picker.rs` over the real view, plus one test that finishes a load and checks the next pull shows the new tail, and a relist during READING that shows no old names. Stories: goldens on dt2, dn2 and st. |
| Device seams | `shot-picker` (dt2), `smp-click` (st), `smp-turn` (dn2, st), as in the conditions. No fan-out. |
| Measure before merge | Per-frame cost on the Syntakt: the pull reads 8 pool statuses per frame, and the UI task also runs the load pump until #1347 moves it. One `smp-click` run with a `DIGI_TRACE` frame time. If it is heavy, the picker caches per state-change counter, without a push. |
| Growth of the structs | `dk_chooser_view` is owned by the module and written by the package: it grows only with a MINOR of the runtime (the exact size check is the net). The rows, events and lines are only read: size first, a fixed V1 floor, they grow with a PATCH ([design-system](../design/design-system.md) section 16). |
| Depends on | Steps 8 and 8b (the windowed list verbs follow PR B's names). #1347 is independent. |
| Status | Merged (#1491), in one PR with the sample texts and rules. The `cell.mark` field was dropped (no reader; the tails say LOADING and the error). |

**Step 10. Components step 2.**

First slice, built in lane/list-component with PR B (runtime 0.20.4): `dk_scrollbar_draw`, `dk_title_bar_draw`, `dk_column_row_draw` and `_advance`, `dk_side_panel_draw`, `dk_search_bar_draw`, `_draw_scrolling` and `_advance`, and the boxes of a canvas (`dk_canvas_sub_into`, `dk_canvas_sub_counted_into`) are package imports, built once in the ui-components part. The MODULES and INFO screens stay in the menu part with private headers (screens compose components; the components part holds no screen). The menu part holds no copy of these (nm). The measured package size is in the PR. Second slice (lane components-step2, runtime 0.20.6): `dk_page_dots_draw` is a package import (the one component with a second compiled copy, in mantra; the style starts with its `size`), and the text and path helpers (`dk_text_*`, `dk_path_*`) and the PLAY mark `dk_sample_view_play_glyph` are package imports in runtime 0.20.6, as are the waveform and its parts from #1220 (`dk_waveform_*`, `dk_peaks_*`, `dk_range_markers_*`, `dk_playhead_*`: the draws; the `_style_stock` constructors are inline in the headers, with the module's own sizeof) and `dk_frame_window_column` and `_frame`. Follow-up: one spelling of the frame scale; it is C in `frame_window.c` and Rust in `packages/dkcontrols` today. `scroll_text`, `selection_block`, `selection_row` and `check_list` stay header-inline: they are compiled once, in the ui-components part (one translation unit), the menu part holds none (nm), and no module calls them; each becomes an import with its first module user. A function that the SDK already offers in a public header becomes an import as soon as its body moves to the package, also with no user in this repository. **Step 10 status: done with this slice (runtime 0.20.6).**

| Field | Content |
| --- | --- |
| Goal | The shared drawing components live once in the system package and modules call them as imports. |
| Owner | This session. |
| Files | `sdk/include/dk/ui/components/{scroll_text, scrollbar, selection_row, check_list, selection_block, column_row, title_bar, side_panel, search_bar, page_dots}.h`; matching `runtime/apps/ui-components/src/*.c`; `sdk/decl/imports/runtime.toml`; `package/imports.rs`; `runtime/apps/digikit-menu/src/` (the menu part sheds its copies); `modules/tool/digikit/mantra/src/c/page_view.c` (title bar and dots). About 14 new imports. |
| Design | One PR, approved by Em 2026-12-23 (ten components). Reason: after PR B the package holds two static copies of `scroll_text`, `scrollbar` and `selection_row`; this step removes them. Left out until a first user: `route`, `track_grid`, `settings_pane`, `hint_strip`, `value_bar`, `widgets/*`. Style structs start with `size`; `NULL` style means stock. Estimates (to be replaced by measured numbers): package -12 to -20 KB, mantra about -3 KB. |
| Checks | Goldens do not change (no `--update`): that proves the move. Contract tests unchanged. Integration (one fixture, loop over the table): the import resolves, a style below the first size is refused, an older runtime refuses the module. Size table from `patchkit pack` before and after, per module and for the package, in the PR body. |
| Device seams | None new. Existing tests that run the moved code (mantra, demo machine and effect frames, `menu-browser`) once as the milestone proof. |
| Depends on | Step 8 merged (it changes `column_row`, `side_panel` and `browser_list`). Can run beside step 9. |
| Status | Merged (#1469; the second slice in runtime 0.20.6). |

**Step 11. Mantra onto the shared parameter page.**

| Field | Content |
| --- | --- |
| Goal | Mantra uses `CellPage` through `dk_focus` with the stock knob feel and drops its own cell turning. |
| Owner | The mantra parameter page session. |
| Files | `modules/tool/digikit/mantra/src/c/{mantra_page,mantra_cells,mantra_steps,page_title}.c`; `packages/dkcontrols` (the one stepped feel); runtime 0.20.10 (`DK_FEEL_STEPPED`, `dk_focus_cells_pages`). |
| Design | design-system section 16. LEFT and RIGHT stop at the first and last page in `CellPage` as they did in mantra: nothing to decide there. |
| Checks | Unit: the feel, mantra's cells; integration: the page over the real `dk_focus` (`digikit/mantra:test-host-integration`). Follow-up: `dkrt-focus-host` is also to serve dkstories and the C seam test of `dkrt-focus`, which each still have a host of their own. |
| Depends on | None. Status: built, in the menu PR; not merged. The row of steps stays mantra's own drawing until a second module needs it. |

**Step 12. Track-manager grid onto `TrackToggle`: dropped (2026-12-24).** The track-manager grid picks one track with a cursor; `TrackToggle` switches tracks on and off and has no cursor. The grid stays the module's own.

**Step 13. Generated constants.**

| Field | Content |
| --- | --- |
| Goal | One source for the `focus.h` key codes (today copied by hand with a check script) and for the module name length (16 in one place, 15 in another). |
| Owner | This session. |
| Files | `sdk/decl` (new constants entry), `sdk/include/dk/ui/controls/focus.h`, the dkcontrols `Control` codes, the name-length users (`dkheader`, menu). |
| Design | Generators emit data; hand-written headers include generated `.inc` files. Decide the real length first (a unit test over the header table). |
| Checks | Unit: constants generated equal the table; the check script for `focus.h` is deleted. |
| Depends on | None; do it after step 8 (it touches `focus.h`). |
| Status | Done, in the clean-up and managers PR; not merged. The `dk_focus` numbers are `[focus]` of `sdk/decl/ui.toml`; the check script is gone and `dkcontrols:check-wasm` pins the size. The name lengths are two limits, not one: the crash record keeps 16 bytes of the name (`NAME_BYTES`), ABOUT shows the 15 that follow `IN `. Left: `NO_PAGE_KEY` of `packages/dkstories`. |

**Step 14. Stock checks.**

| Field | Content |
| --- | --- |
| Goal | Take the open stock facts to [V]: a stock scroll on a long read-only page; the DN2 font capture for finding 210. |
| Owner | This session; a second agent verifies against image bytes before any [V]. |
| Design | Findings 233 and 234 (#1406, merged) record that no stock page scrolls without a selection on DT2 1.17 or DN2 1.12. What is left is the DN2 capture of the preset browser text rows (bearing) and the second-agent check. |
| Checks | Findings only; no code. |
| Status | Done in branch `lane/stock-checks`: DN2 preset browser checked (bytes and capture) and 233, 234 and 210 read by a second agent. Open in the findings: the preset browser's window with more than 8 items, a file row in the sample browser. |

**Step 15. SDK doc comments in STE.**

| Field | Content |
| --- | --- |
| Goal | Every SDK header symbol has a doc comment in Simplified Technical English. |
| Owner | This session. |
| Files | `sdk/include/dk/**`; the rule is in `packages/sdkdocs/README.md` "Writing doc comments" (#1405). |
| Checks | `mise run sdk:docs:check`: 223 of 1105 symbols missed docs on 2026-12-22; #1405 (in the merge queue) brings it to 180 by covering `dk/ui/**`, `canvas.h` and `sub_canvas.h`. The files PR B edits (`focus.h`, `browser_list.h`) wait for PR B. The rest follow by folder. |
| Depends on | #1405 merged; PR B for two files. |
| Status | Done, in the clean-up and managers PR; not merged: 1300 of 1300 symbols, and `sdk:docs:check` enforces every header. |

**Step 16. Jump-table flag measurement: left this plan (Em, 2026-12-25).**

**Step 17. Syntakt hardware check.**

One real-Syntakt session at the end of the milestone, from the running checklist: the chooser screen on st (`smp-click`, `smp-turn` have emulator proof first), the shared components, the INFO page and scroll on a device. Owner: Em with this session. Status: steps 8 to 10 are merged; not run yet.

Device runs are batched at milestones with an estimate to Em first. Steps 1 to 4 needed only the existing menu device checks. A host-proven-only change selects none (section 2).

**Step 18. Selection keeps what it can't show, and menu.c split by owner.** Built in lane `menu-selection` (`lane/menu-selection`), its own PR after the menu PR. From the architecture review of the menu and mantra branch (2026-12-24).

| Field | Content |
| --- | --- |
| Goal | The store's path list is the saved state. APPLY writes it with the user's edits and keeps every path the scan could not see: entry 129 onward, a long path, all of them after a read error (a file that is really gone is dropped, see the decision below). Today `write_selection` (menu.c) writes only the checked rows of the last scan, so those paths are lost. |
| Cut list | MODULES says when the list may not hold every module. Today `runtime/core/src/rs/src/package/scan.rs` (`dkrt_scan`) stops at 128 and says nothing. |
| First commit | A pure move: the nine concepts in `runtime/apps/digikit-menu/src/menu.c`, one `.c` and `.h` pair each. |
| Text round-trips | Remove the two places that format facts as text and read them back: `health_read` (menu.c:733-750) and the DSP and CPU parts of the fit line in `info_gather` (menu.c:1058-1067). |
| Text cap | One name for the 32 character cap of `<dk/platform/canvas.h>`; `TEXT_MAX` (`canvas_map.c:111`) and `DK_SUB_TEXT_MAX` (`sub_canvas.h:74`) repeat it. A story fails when a text is cut. |
| Story coverage | `packages/dkstories/build.rs` passes over a story file at the root of `sdk/stories` (line 40) and asks no story of a package component without a header (lines 75-77). |
| At runtime 0.21.0 | The 0x100 to 0x102 arm of `curve_of_feel` (`packages/dkcontrols/src/feel.rs`) is removed (lane `feel-codes`): a module built with those codes is refused when it declares its cells. It merges just before the 0.21.0 version change. |

**Later steps, from the chooser review (2026-12-24).**

- One adapter over `Focus` for the menu and the chooser view. Decide it before step 5 part 2, and bundle that step with step 6.
- One spelling of the frame scale (C in `frame_window.c`, Rust in `packages/dkcontrols`). The focus crate's tests link C to Rust, so one spelling is possible.
- Mantra's new feel code lands with a raised `since`.

**Decision (Em, 2026-12-24).** A module whose file is not on the card is not shown in the list, and APPLY drops it, as today: ABOUT names it as a problem when the boot could not load it. APPLY drops a path only when its file is absent at the moment of saving; a read error counts as present.

**The nine files of the split:** text builder, result words, module names, messages (Say), store and selection glue, page facts, module settings, INFO facts, apply flow.

**As built (step 18).** The resident list stops at 128 entries of any file, takes no name filter and says no total. The menu asks the package one thing beside the ABI (`dkm_scan_full`, `dkm_scan.h`): whether that list came back full. When it did, or a read error ended the scan, the foot of MODULES says `MAY NOT SHOW ALL` and ABOUT names no module as missing. No store and a bad store are states of their own, not a cut list, and ABOUT then still names the boot modules with no file. A cut list opens. The files are not counted (Em's lane review, 2026-12-25): the only way to count is to walk `modules/` with the directory listing, which reads the whole table again for each few entries (870 card reads for 128 files, 10952 for 500, 159639 for 2000 on the host card), took minutes and one of the four UI poll slots, and only chose between two texts. A save needs no total, because it asks for each file before it drops a path. A saved path the user did not untick is dropped only when its file is absent at the moment of saving (`dkm_store_has`; any other answer counts as present, and after one the save keeps the other unlisted paths without asking), and the saved list is read before the scan. A path too long to be saved (56 characters or more) is refused when ticked. A story declares a cut with `DK_STORY_CUTS_TEXT`. A declaration with no cut fails. A selection save that fails leaves the old selection current. Open: the PLAY mark (`sample_view`) has no story; the device runs.

**Files that are not modules.** They count toward the 128 entries. No cheap filter exists without a change to the flashed image: `store.list` takes a path prefix only and gives no index to go on from, and a longer prefix per folder is a walk that still counts the other files in each folder. **Decision (Em, 2026-12-25).** The `.dkm` name filter for the resident list is dropped: our tools put only modules in `modules/`, and a list that came back full says `MAY NOT SHOW ALL`.

**Fit and hidden saved modules (closed).** Fit judges the listed rows only, as the set that loads into an empty runtime at the next boot, so a module that it does not count can only make a "fits" wrong; a "does not fit" stays true. INFO says `FITS UNKNOWN` in place of `FITS YES` when a saved path has no row on a cut list (`dkm_scan_full`), or when a ticked module, or the module INFO shows, is loadable and its needs could not be read. `Selection::fit_unknown` answers it from the facts of the scan. A cut list that shows every saved module is judged in full, and a saved file that was deleted does not count on a complete list; on a cut list it reads as unknown until an APPLY drops it. A read error that ends the scan leaves no rows, so there is nothing to say. The foot bar, the rows and the APPLY dialog are unchanged (Em, 2026-12-25). Hidden modules are not read. The menu draws no load line, so none reads low.

**Known risk, accepted (Em, 2026-12-25).** When store header A is usable but older and header B cannot be read, the next write loses the last upload. A refusal of the write would block the repair of a bad sector.

## 5. A/B and wrapper retirement

Same content and the same key script on the emulator, stock MODULES list against ours, both shown in `ui-demo`. LOOK: pixel diff plus geometry (row y, text x, panel edges); the expected differences are deliberate (tall block, filter bar, scrolling names). BEHAVIOUR: action and selection traces for YES toggle, RIGHT panel, NO with pending, refusals.

Tool: `node tools/devtools/menu-ab.mjs [--device dt2] [--report FILE]` runs `dk:dev` twice on one card (the debug module and three code-only modules): A is the stock list, B opens the browser view by the debug switch, then the same keys on both. It writes one frame per `shot` step and prints a table per shot (differing pixels, the rows as `y:height@first-ink-column`, the full-height edges) and the view stack after every step; the frame of the stock APPLY dialog after the same toggles must be identical on both sides. It reads and writes only; nothing is retired by it. The stock confirm and popup wrappers stay (dialogs retire last; our dialog components follow the dialog rule in the design-system plan).

## 6. Key routing

Per the section 15 table the menu is a full list page: every turn used or not; arrows, YES, NO, level push, LEFT/RIGHT for panels consumed; transport, TRK+TRIG, FUNC, TEMPO pass; plain TRIG unused is stopped. Steps 1 to 5 work without the new rules, since the page already receives `dk_input_event`. The turn rule, unused-TRIG stop and release-pairing on close are the shortcuts session's Rust view pool, which has landed (runtime 0.20.0; part D #1354 merged); the menu's hookup is step 6. The interactive side-panel overlay is not a view type yet, so the panel draws inside the page.

## 7. Notes for the chooser screen (#1298)

#1298 changed `sdk/include/dk/chooser/chooser.h` (optional `selectable`, `start`; new `dk_chooser_browse`), `chooser/logic.h` (pure helpers), `sdk/src/chooser` and `sdk/src/sample/picker.c`. Keep these behaviours when the `dk_ui_menu` replacement takes over this screen: YES on a filled pool slot selects it; RIGHT gives REPLACE/CLEAR/INFO; the browser opens at the slot's file; the cursor is set after a late listing (`settle()` in `chooser.c`); the host fake clamps like the real menu. Only digikit/shot uses the picker.

## 7b. Sample chooser screen: split agreed 2026-12-21

Agreed with the Sample transfer session (option a). They keep the chooser and picker behaviour: `sdk/include/dk/chooser/logic.h`, the flow in `sdk/src/chooser/chooser.c`, the pool rules in `sdk/src/sample/picker.c`. We supply the screen (draw and view) on our components. The contract is `runtime/platform/ui/host/tests/picker.rs` with the clamping fake; a test that fails on our screen is a contract question for both sides. Their plan #1347 (background sample loading, open) changes only `picker.c` and `logic.h`, in separate commits we can follow. Tell them when we start the screen.

**Decisions (Em, 2026-12-22).** The sample chooser moves off the firmware `dk_ui_menu` lists onto our own view, agreed with the Sample transfer session on four conditions: (1) the `picker.rs` assertions are ported one for one, with an old-to-new mapping; (2) every implicit firmware-list behaviour is tested: the QUEUED/LOADING refresh tick, panel keys, message windows (the stock Message for refused loads stays), long names, and stories on all three devices; (3) device proof: `shot-picker` on dt2, `smp-click` on st, `smp-turn` on dn2 and st, plus screenshots; (4) the `shot.dkm` size change is reported per device. The chooser waits for a `dk_focus` LIST component served to modules as package imports (a module cannot reach the Rust `ListCursor` otherwise). Order (Em, 2026-12-23): PR B (step 8), the panel and scroll verbs follow-up (step 8b), the chooser screen (step 9); components step 2 (step 10) after PR B, beside the chooser.

## 8. Risks and open items

- Riskiest is step 3: the first full screen drawn by our components inside a firmware-managed view. Unknowns: view lifetime, redraw triggers, the scroll timer (no tick beyond `dk_poll`).
- The catalogue grows in the resident runtime (limited memory in `core`; the scan table holds 128 entries (#1286, merged; `DKRT_SCAN_MAX` is 128)).
- Order inside a kind: by name (Em, 2026-12-19).
- Open: an "unknown" service status needs an ABI change.
- Follow-up (own PR, after the knob box PR): the shot widgets' canvas origin. The knob box is now declared once (`sdk/decl/ui.toml`, `[knob_box]`), but the shot controls page still lays its TUNE, PLAY and SMP cells from the canvas corner as if it were the box of cell A: the pixels sit about 2.5 columns and 3 rows (TUNE), 1 column and 3 rows (PLAY) and half a column and 2 rows (SMP) from the stock picture. It needs a per-widget stock measurement, kept out of the knob box change so that each pixel move has one cause.
- Follow-up (own PR): the host stories place the parameter page's cell 0 box at screen x 24 (canvas origin 25 plus `DK_PARAM_PAGE_X` -1) and 2 rows above the stock box, while stock cell 0's knob box is at x 25 .. 41 (rows 13 .. 29); the cell-relative numbers of the knob box PR do not depend on it. Re-measure `DK_PARAM_PAGE_X` and `_Y` against a stock capture.
- Open (2026-12-23): `text_width` in `modules/machine/digikit/shot/src/pages.c` is a private width table (a digit 4, `M` 5, `.` 1, plus one pixel between characters) that matches neither the small nor the large font of `<dk/ui/metrics/font_metrics.h>`. It stays until it is checked against the stock page numbers on a device; then it moves to the shared text code (`dk_ui_px_of` of `<dk/platform/ui_text.h>`) so that one font-width source remains. A swap before the check can move the START and END numbers by pixels.
