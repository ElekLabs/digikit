# DIGIKIT menu on the device: build plan

Status: 2026-12-22. Merged: step 1 (#1286), step 2 (#1294), step 3 (#1334: the browser view behind the debug switch and one category dictionary) and step 4 (#1365: the sort and filter panel and the filter bar; one screen draw function, `browser_screen.c`, serves the view and the stories). Part D of the shortcuts work (#1354) is merged. Next: step 5 (INFO rows, scroll view, component catalogue: this PR, part 1; then the stock-versus-ours comparison and retiring the stock list), step 6 (key routing hookup, now possible: the view pool landed), step 7 (the text-page fix) and step 8 (PR B: done in branch lane/list-component, see below). The chooser order is in section 7b. Design source: [design-system](../design/design-system.md) "DIGIKIT menu redesign"; Em's answers are recorded below.

Facts: the menu is `runtime/apps/digikit-menu/src/menu.c` (C on `dk_ui_menu`, stock firmware lists). It calls `dkrt_scan` / `dkrt_fit` and shows `NAME KIND SIZE`. Until step 1, kind is inferred from pool claims (`kind_text`). The approved screens are the `menu_proposed` stories (`sdk/stories/scenarios/menu_proposed.c`). The stock wrapper is retired only after an A/B (LOOK = pixels and geometry, BEHAVIOUR = key-script traces).

## 1. Goal and out of scope

Goal: MODULES becomes our own list: stock preset-browser layout (tall selected block with scrolling name, status word at the left and kind tag at the right; compact rows with check, name and short tag), a LEFT panel (SORT, FILTER, later SEARCH), a multi-select FILTER check list, a filter bar at the foot, INFO as label/value rows, and APPLY n CHANGES? kept.

Out of scope: tags ([module-tags](module-tags.md), later), icons, services as rows, SEARCH, ABOUT/HEALTH/MEMORY restyle (their look stays stock; their behaviour is the text-page fix, step 7), stock dialogs (stay stock until their own A/B), Syntakt.

## 2. Decisions (Em)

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

1. **Catalogue gets kind, category, author, unmet flag, fit text** (#1286: module IDENTITY, scan, CardListing; runtime stays 0.19.0). Unit: scan entries over fixture headers; integration: a packed module round trip. Old menu reads it. Device: `menu` and `fits-*` stay green.
2. **List model and selection set** (#1294): filter, sort, hidden-pending count, empty-result decision, apply over fakes; unit tests in the `dkui-host` suite. The old stock list renders from the model (behaviour-preserving, with the cap lift). Device: `menu`, `apply-live`.
3. **Browser view** on our components, next to the stock list: rows, tall block, status words, scrolling name, check marks (#1334; the model `Browser` is linked into the system package, keys and the level encoder go through dkcontrols' `ListCursor`). The BROWSER row of the MODULES side panel, shown only on a card with the debug module, is a debug switch and not a setting; it goes away in step 5, when ours replaces the stock list after the A/B. Host: the stories become goldens for real menu data. Integration: the view opens, draws and closes without leaking. Device: new `menu-browser` test on dn2.
4. **LEFT panel, FILTER check list, filter bar, empty message** in the same view (#1365, merged). The model owns the decisions: `Browser` holds the left panel (`LeftPanel`: pages SORT and FILTER, open and close by dkcontrols' `SidePanel`, rows by `ListCursor`), applies its choices to the one `ModuleList`, and answers the bar text (`ALL` has no bar; `+n HIDDEN` counts pending changes the filter hides) and the empty-result question; the view draws with `side_panel`, `check_list` rows and the filter `search_bar`. APPLY n CHANGES? counts from the menu's own check state, so hidden rows were always counted: a host test pins it. Tests: unit in `dkrt-menu-list`, host in `browser_view.rs`, stories `menu-proposed-*` for the panel, sort page, filter ticks, bar and empty text; the `menu-browser` device test only adds that the panel opens over the firmware view and takes its keys. The view and the stories share one screen draw function, `browser_screen.c`.
5. **INFO rows, A/B, switch over, delete the wrapper path.** Part 1 (built, `menu-info` lane): INFO as label/value rows for the module under the cursor (the model decides the rows, `info.rs`; the screen is `info_screen.c`, shared with the stories), opened from a new RIGHT panel of the browser (LOAD or UNLOAD, INFO; SETTINGS... follows when a stock page can open over the view), and the A/B tool `tools/devtools/menu-ab.mjs` (section 5), run once on dt2 with the result in the PR. Part 2 (later): switch over and delete the wrapper path. Run the A/B (section 5); delete the stock MODULES list code if both match or each break is written down. Device: `menu`, `fits-*`, `apply-live` re-pinned (frame hashes in `runtime/apps/digikit-menu/tests/menu.toml` change), dt2 and dn2.
6. **Key routing hookup** (section 6). The view pool has landed (runtime 0.20.0) and the shortcuts part D is merged (#1354); the browser still takes its keys through the page input. Prerequisite built (runtime 0.20.3, #1396): `dk_focus` pushes its focused component's chords to the view pool on every focus change, and `dk_focus_route` takes a size-first `dk_focus_sources` bundle (immediate mode; the list component's `rows` field is in PR B). Status: the browser view connects its focus to the view pool (`dkm_browser_connect`, PR B); the pool's use of the chords for TRIG and transport is not started.
7. **Text-page fix.** The text pages (ABOUT, HEALTH, MEMORY, the stock INFO, chooser, picker) are firmware lists with the cursor hidden, so UP and DOWN spend presses on a hidden cursor (design-system section 17, "Known deviations"). The fix is a package-registered service that serves the pages as scroll views (`ScrollView` of dkcontrols, no dead zone). Status: in progress (Em's decision on where it registers; no PR yet).
8. **PR B: the list component and the panels into `dk_focus`.** The `dk_focus` LIST component served to modules as package imports, then the browser's panels and INFO page moving under `Focus` instead of `Browser` holding their own `SidePanel`. Status: done (lane/list-component, runtime 0.20.4). `dk_focus` serves the list to modules (`dk_focus_add_list`, `dk_focus_list_selected`, `dk_focus_list_select`, `dk_focus_list_draw`, `dk_focus_list_advance`; one list to a view; the view gives its rows as an array or as a row function, so a long list builds only the rows it shows); the browser list draw is a system package import (`dk_browser_list_draw`, `_advance`, goldens unchanged). The menu's `Browser` holds one dkcontrols `Focus` with the list, the left panel, the right panel and the INFO scroll view as components: it lost its own `ListCursor`, `SidePanel`, the panels' cursors, the INFO scroll and both rows-on-screen guesses (the draw reports the rows its box holds), and the chords of the screen that has the focus go to the view pool. The C verbs for the side panel and the scroll view wait for a first module user. The SHORTCUTS page's mark column is `dk_column_mark_*` of `column_row.h` (the page moves to the list in its own PR).

Device runs are batched once at the end of steps 3 to 5, with an estimate to Em first; steps 1 and 2 need only the existing menu device checks.

## 5. A/B and wrapper retirement

Same content and the same key script on the emulator, stock MODULES list against ours, both shown in `ui-demo`. LOOK: pixel diff plus geometry (row y, text x, panel edges); the expected differences are deliberate (tall block, filter bar, scrolling names). BEHAVIOUR: action and selection traces for YES toggle, RIGHT panel, NO with pending, refusals.

Tool: `node tools/devtools/menu-ab.mjs [--device dt2] [--report FILE]` runs `dk:dev` twice on one card (the debug module and three code-only modules): A is the stock list, B opens the browser view by the debug switch, then the same keys on both. It writes one frame per `shot` step and prints a table per shot (differing pixels, the rows as `y:height@first-ink-column`, the full-height edges) and the view stack after every step; the frame of the stock APPLY dialog after the same toggles must be identical on both sides. It reads and writes only; nothing is retired by it. The stock confirm and popup wrappers stay (dialogs retire last; our dialog components follow the dialog rule in the design-system plan).

## 6. Key routing

Per the section 15 table the menu is a full list page: every turn used or not; arrows, YES, NO, level push, LEFT/RIGHT for panels consumed; transport, TRK+TRIG, FUNC, TEMPO pass; plain TRIG unused is stopped. Steps 1 to 5 work without the new rules, since the page already receives `dk_input_event`. The turn rule, unused-TRIG stop and release-pairing on close are the shortcuts session's Rust view pool, which has landed (runtime 0.20.0; part D #1354 merged); the menu's hookup is step 6. The interactive side-panel overlay is not a view type yet, so the panel draws inside the page.

## 7. Notes for the chooser screen (#1298)

#1298 changed `sdk/include/dk/chooser/chooser.h` (optional `selectable`, `start`; new `dk_chooser_browse`), `chooser/logic.h` (pure helpers), `sdk/src/chooser` and `sdk/src/sample/picker.c`. Keep these behaviours when the `dk_ui_menu` replacement takes over this screen: YES on a filled pool slot selects it; RIGHT gives REPLACE/CLEAR/INFO; the browser opens at the slot's file; the cursor is set after a late listing (`settle()` in `chooser.c`); the host fake clamps like the real menu. Only digikit/shot uses the picker.

## 7b. Sample chooser screen: split agreed 2026-12-21

Agreed with the Sample transfer session (option a). They keep the chooser and picker behaviour: `sdk/include/dk/chooser/logic.h`, the flow in `sdk/src/chooser/chooser.c`, the pool rules in `sdk/src/sample/picker.c`. We supply the screen (draw and view) on our components. The contract is `runtime/platform/ui/host/tests/picker.rs` with the clamping fake; a test that fails on our screen is a contract question for both sides. Their plan #1347 (background sample loading, open) changes only `picker.c` and `logic.h`, in separate commits we can follow. Tell them when we start the screen.

**Decisions (Em, 2026-12-22).** The sample chooser moves off the firmware `dk_ui_menu` lists onto our own view, agreed with the Sample transfer session on four conditions: (1) the `picker.rs` assertions are ported one for one, with an old-to-new mapping; (2) every implicit firmware-list behaviour is tested: the QUEUED/LOADING refresh tick, panel keys, message windows (the stock Message for refused loads stays), long names, and stories on all three devices; (3) device proof: `shot-picker` on dt2, `smp-click` on st, `smp-turn` on dn2 and st, plus screenshots; (4) the `shot.dkm` size change is reported per device. The chooser waits for a `dk_focus` LIST component served to modules as package imports (a module cannot reach the Rust `ListCursor` otherwise). Order: the combined parameter-page and `dk_focus` PR, then the `dk_focus` list component, then the chooser, then components step 2.

## 8. Risks and open items

- Riskiest is step 3: the first full screen drawn by our components inside a firmware-managed view. Unknowns: view lifetime, redraw triggers, the scroll timer (no tick beyond `dk_poll`).
- The catalogue grows in the resident runtime (limited memory in `core`; the scan table holds 128 entries (#1286, merged; `DKRT_SCAN_MAX` is 128)).
- Order inside a kind: by name (Em, 2026-12-19).
- Open: an "unknown" service status needs an ABI change.
