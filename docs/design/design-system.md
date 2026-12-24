# Digikit design system

Status (2026-12-23): phases R, 1, 4 and 4b done; phase 3 step 1 (#1157), milestone A (#1202), batch 1 (#1260), batch 2 (#1288), the viewers and ui-demo on the Syntakt (#1289, #1299) and the SDK docs generator (#1196, published through the site, never committed) are merged. Also merged: #1316 (`dk_focus` core and the safe-by-default design half), #1315 and #1324 (highlight option B: `DK_PARAM_ROW_H`, `DK_PARAM_LAYOUT_H`), listed in the 2026-12-19 status below; merged since it: #1337 (ui-demo waits), #1345 and #1352 (selection plan, UI surface; parked), #1349 (key-script scenarios) and #1334, #1365 (menu steps 3 and 4), #1374 (the parameter page and the `dk_focus` glue served from the system package, runtime 0.20.2), #1371 (grouped list headers, long block top line, cut columns), #1372 (the contract coverage gaps and the track toggle scenario), #1392 (stock text bearing), #1395 (host-proven UI paths select no device runs), #1396 (`dk_focus` chords and sources), #1398 (INFO rows, `ScrollView`, this catalogue) and #1400 (text pages through the package's scroll view). `dk_ui_view_set_input` is replaced by the desc's `input`. Section 9 holds the status of each phase and the next steps; the menu plan is [digikit-menu](../plans/digikit-menu.md).

## UI layers

Each layer uses only the layers below it. `mise run check:layers` checks the rules marked "checked".

```text
  1  Screens      a whole page; composes components, supplies the data
  2  Focus        decides which component gets the keys
  3  Components   behaviour (Rust)  |  drawing (C)      never mixed
  4  Basics       widgets, layout, metrics
     Canvas       the only part that touches the firmware screen
```

1. **Screens.** A screen is a whole page, such as the module browser, the sample chooser or the mantra page. It composes components and supplies their data. It draws no pixels and handles no keys.
2. **Focus** (`dk_focus`, dkcontrols `Focus`). Focus decides which component gets each key. The caller passes the module data on every call. **Composites** sit in this layer: a composite joins the focus and the drawing components for one role and lives once in the system package (`runtime/apps/ui-components/focus/`: the draws that read a focus, and the chooser view). A composite may use the focus and the components; components and basics never include it; it holds no module data (the module owns the state and passes it on every call). Checked: the drawing sources in `runtime/apps/ui-components/src` include no focus header.
3. **Components.** A component has two halves that never mix. The behaviour half is Rust in `packages/dkcontrols` (`ListCursor`, `ScrollView`, `SidePanel`, `CellPage`, `Dialog`, `TextField`, `TrackToggle`). It has no drawing and no canvas. Checked: dkcontrols depends on no crate but `dkrt-sdk`. The drawing half is C in `sdk/include/dk/ui/components` and the `ui-components` part of the system package. It handles no keys and no input events. Checked: the headers in `components`, `widgets`, `layout`, `metrics` and `gen` (not `stock`, whose wrappers carry the firmware windows and their keys), and the C sources of `runtime/apps/ui-components`, include no input, key or `controls` header, directly or through other includes.
4. **Basics.** Widgets, layout and metrics are small and plain. They use no component. Checked: the headers in `widgets`, `layout`, `metrics` and `gen` include no component and not `dk/ui/ui.h`, directly or through other includes. Below them is the canvas (`dk/platform/canvas.h`, `sub_canvas.h`). Only the canvas touches the firmware screen.

Generic code lives once. Code that the SDK provides, or that more than one module uses, is in the system package and a module calls it as an import (`dk_text_*`, `dk_path_*`, `dk_waveform_*`, `dk_param_*`). A module holds only its own data and flow. Two checks keep this: the arch rule `no-fat-inline` (`tools/lint/arch/rules`, run by the pre-commit hook and CI) fails a `static` function (inline or not) of more than one statement, or of one statement that is a loop, a branch or a switch, in a UI or sample header, and the layer check `objects` (`check:layers`) fails a content module whose object defines a function that the system package serves as an import. No file is exempt: the small layout and widget arithmetic that is still inline is counted in the baseline with the other offenders. The offenders that were here before the rule are in `config/arch-rules-baseline.json` and leave with step 2 of section 16.

The components are listed in [the component catalogue](#17-component-catalogue-em-2026-12-22-audited-the-same-day). The check is the rule `ui-layers` (`tools/nx/layercheck/ui-layers.mjs`); a known break is listed there with its reason and the plan step that removes it.

## 1. Goal

**Stock-faithful by default, extensible by design.** A template looks exactly like the stock UI: its measurements come from the firmware (finding 188), its glyphs are in the stock style and its encoders feel like the stock encoders. We own the drawing, so a module can compose layouts the stock never had; a real stock window (a menu, a dialog) is used only where the firmware must draw it.

A digikit design system for module UI on the device and in the apps.

- One glyph set, authored in TypeScript (`.glyph.mjs`, previewed live). It is generated into the SDK as C and into the apps as JSON.
- SDK UI components with two styles. The stock style is the stock look, feel and defaults of each device, which our own components replicate (measured from the firmware, section 1 tiers); the firmware's own components are interim bridges until each is replaced (section 1, "The stock wrappers are a bridge"). The digikit style is drawn with our glyphs and looks the same on every device.
- Our own machines and FX default to the digikit glyphs for their parameters, with overrides.

### Tiers

The public headers are one folder per tier under `sdk/include/dk/ui/`; `sdk/include/dk/ui/ui.h` includes the tiers that draw (not `stock/`). A tier uses only the tiers above it in this table (the order of section "Composition" below), and the tier is the folder, so a function name stays short (`dk_title_bar_draw`, not `dk_ui_components_title_bar_draw`).

| Tier | Folder | Holds |
| --- | --- | --- |
| glyphs (foundation) | `sdk/design/sets/digikit/` | The 1-bit artwork every widget draws: icons, knob and fader tiles, animated value and state glyphs, by category (`filter/`, `env/`, `fx/`, `tone/`, `lfo/`, `wave/`, `status/`, `widget/`, ...) and the fonts. Authored with `mise run glyphs` (preview), checked with `glyphs:check`, drawn by the style rules of [STYLE.md](../../sdk/design/sets/digikit/STYLE.md); compiled into a module by name. The glyphs and the metrics below are the foundation: every tier above uses them. |
| metrics | `ui/metrics/` | The measurements, one source each, citing their finding: strips (title and hint heights), list rows (digikit, stock compact, stock settings), scrollbar, page dots, value bar, knob grid (pitch 26 x 27, cell size), slot, zoom, font metrics (hand-written header over generated `.inc` data) and the place of the narrow font. The screen size comes from `devices/*.toml` `[screen]`. |
| layout | `ui/layout/` | Geometry functions that write boxes: `split`, `inset`, `align` (and `dk_place`), `knob_grid`, `list_area`, `list_rows`, `strips`; their constants are in metrics. |
| widgets | `ui/widgets/` | Show one value of a kind from a glyph, placed in a box: `value_glyph`, `encoder`, `level`, `tune`, `slot`, `zoom`, `choice_icon`, `indicator`. |
| components | `ui/components/` | Drawn pieces of a screen, filling their box: `title_bar`, `hint_strip`, `page_dots`, `scrollbar`, `selection_row`, `selection_block` and `browser_list` (the stock preset browser's tall selected block and the list around it, finding 209; window rule `layout/browser_window.h`), `value_bar`, `param_row` (with its cell), `route` (the routes of an effect as tags: the words are the stock's, the tags digikit's). |
| screens | `ui/screens/` | Templates of whole screens (machine page, FX page, list screen, settings page); empty until the demo fixtures bring them. |
| stock | `ui/stock/` | What the firmware draws: menus (`menu.h`) and dialogs (`dialogs.h`: confirm, choice, message, toast, text input), popups (`popup.h`) and progress windows (`progress.h`). The headers re-export `dk/platform/ui.h`: the generated import header of the service `ui` is one file per service and is not split by kind, and the view calls (open, set_input, tick) and the handle are not stock UI. Dialogs are firmware-drawn, so our components carry no dialog styles until the wrapper is retired (below). |

**The stock wrappers are a bridge (decided 2026-12-16).** Each firmware-drawn view we drive through `core/ui` (menus and popout lists, confirm, choice, message, toast, popup, progress) gets a digikit equivalent with stock's look, feel and defaults, identical on all three devices, storyable and testable; then its wrapper is retired. Order: the DIGIKIT menu redesign first (onto our list, side panel, check list and filter bar), then the stock lists of tool modules, the modal dialogs last. The retirement rule is the A/B:

1. Build the equivalent from the verified stock values (findings 203 and 205).
2. Run it against the stock wrapper on the emulator with the same content and the same key script. LOOK: a pixel comparison of the two frames plus measured geometry (row positions, text x, panel edges). BEHAVIOUR: the action and selection traces of the key script, which is the interaction layer's conformance test (section 15). Both are shown side by side in `ui-demo` and the catalogue.
3. Retire the wrapper only when the A/B matches, or when every remaining difference is a deliberate break-out, written down. Until then both exist.

### Composition

Layout makes boxes; components and widgets draw into the box they are given. A screen is written as: screen box -> layout (`strips`, `list_area`, `list_rows`, `knob_grid`, `split`, `inset`, `align`) -> boxes -> components. A literal number in a screen is a value or a text, never geometry.

- **A box is a canvas.** The layout functions write `dk_sub_canvas` values (`dk_canvas_sub` of the parent); `&box.canvas` is passed to a component, which draws in its own coordinates and is cut to the box. A box's place in its parent is `box.x`, `box.y`, so there is no separate box type: `dk_sub_canvas` is the box.
- **Components fill their box.** No component takes a screen x or y. The title bar fills the width (its height from metrics), a selection row the width, a scrollbar the height (its width from metrics), the hint strip the width, the page dots are centred in the box, the value bar fills the whole box, and a parameter row lays its cells out with the knob grid inside the box.
- **Widgets take a box and a place.** `dk_value_glyph_draw(box, place, glyph, value, min, max)`: `place` is a `dk_place` (`DK_PLACE_CENTER`, an edge or a corner; `layout/align.h`) and the widget places its glyph with `dk_layout_place_at`.
- **Defaults match stock, with two ways out.** Every default comes from `ui/metrics` and matches the stock look (the findings cited there). The first way out is layout: different boxes (a pitch of your own, another strip). The second is a style: a component with internal measurements (row pitch, text inset, highlight bounds, title text placement, thumb inset, dot spacing, bar frame, cell text row) takes a trailing `const dk_<component>_style *style`; NULL is the stock style, `dk_<component>_style_stock()` returns it by value (pure, no global and no mutable theme), so a module copies it, changes a field and passes it. A list has one component and several stock styles (`dk_selection_row_style_stock_compact()`, `..._stock_settings()`; digikit's own pitch 11 is the default and matches neither). Likeness checks (against the stock study and the device) apply to stock-style use only. The hint strip and the value bar are digikit's own (no stock equivalent), so their styles are digikit choices.
- **Guards.** The renderer counts the pixels a story draws outside its canvas; a showcase story with any fails `stories:check`. The ast-grep rule `tools/lint/rules/stories-showcase-no-geometry.yml` forbids integer literals in box and canvas calls inside a showcase story (layout calls and style initialisers may take literals; it does not look into helpers a showcase calls).
- **Tier order.** A tier uses only the tiers above it in the table: glyphs and metrics, then layout, widgets, components. A widget places its glyph with layout, and the parameter row takes its cells from the knob grid layout.

### Stories and scenarios

The catalogue has two kinds of entry. **Stories** are static snapshots: a widget, component or layout alone or in context, small C story functions, host only, many and cheap. **Scenarios** are user flows (the demo fixtures): screen sequences driven by key scripts that show look, feel and behaviour, checked by host, emulator and device tests and shown as frame strips with the key at each step. A scenario of a behaviour (the browser list, the value peek and the page change of a parameter page, the side panel) is a key-script story: its script is routed through the real `dkcontrols` behaviours with a story clock, on the host, with a golden after each step ([dkstories README](../../packages/dkstories/README.md#key-script-stories)). The catalogue navigation is Foundation (glyphs, metrics, text), Widgets, Components, Layout, Contexts and Scenarios. Contexts is a generated widget x context gallery: standard contexts (a parameter cell, a compact list row, a settings value column, a title bar, a list icon slot, a hint strip area), each a tiny layout, with every widget drawn in every context with a representative glyph per family, derived by convention with no hand list. Order: this rework, then the context gallery, then the scenarios. The preview has Foundation (the glyph sheets and the text specimens), Widgets, Components, Layout, Contexts and Scenarios now (Scenarios has the first flow, the demo machine (`test/demo-machine`: `sdk/stories/scenarios/demo_machine.c` plays a key script over the pages of the fixture, whose one source also is the module on the emulator and the device test's reference); the metrics subsection of Foundation is not drawn yet). Contexts is generated by `sdk/stories/host/contexts.c` (host only): a widget sample goes into a context when its extent is not larger than the context's slot, so a 17 pixel knob is in the parameter cell and not in the 7 row title bar.

### Widgets by kind of value

A widget is chosen by the kind of value, and the glyph is its skin.

| Kind of value | Widget | Skins (glyph categories) |
| --- | --- | --- |
| continuous | `value_glyph`; `encoder`, `level` and `tune` are thin named uses of it (they fix the range and add nothing else) | `widget/knob`, `widget/fader`, `widget/tune`, and any multi-frame value glyph: `filter/cutoff`, `env/decay`, `fx/mix`, `tone/drive`, ... |
| sample, zoom | `slot`, `zoom`: icon plus text, with their own cell geometry | `play/slot`, `play/zoom` |
| discrete (one of a list) | `choice_icon`: the static icon of the selected option; the caller gives the list of glyphs and the index | `lfo/`, `wave/`, `env/`, `filter/`, `fx/` shapes |
| on/off | switch and check glyphs through `value_glyph` or `indicator` | `widget/switch`, `widget/check`, `toggle/*` |
| status | `indicator`: a value (busy step, progress) or a state (load, health, LED) | `status/busy`, `status/progress`, `status/load`, `status/health`, `widget/led` |

### Naming

Names a user sees (labels, docs, menus) follow the Elektron manual's terms: page, parameter, knob, menu, popup. The firmware's class names stay in `ports/` and the runtime and never appear in the SDK.

## 2. Vocabulary

| Term | Meaning |
| --- | --- |
| glyph | 1-bit artwork from the set. Kinds: static, value, states. |
| row template | The stock parameter row a param borrows (`DK_ROW_*`; formerly `DK_GLYPH_*`, kept as deprecated aliases). |
| component | An SDK UI element with a device-neutral API. |
| stock style | The stock look, feel and defaults of a component, which our own component replicates. A firmware-drawn view is a bridge to it (section 1). |
| digikit style | A component drawn with our glyphs. |
| overlay | A module's own `glyphs/` folder. |

## 3. Layout

| Path | Owner of |
| --- | --- |
| `sdk/design/` | The design system root. Screen geometry comes from `devices/*.toml` `[screen]` (added later). |
| `sdk/design/design.toml` | `default_set`: the one place that picks the set. |
| `sdk/design/tokens.toml` | Size classes and margins, shared by every set. |
| `sdk/design/catalogue.toml` | The glyph ids every set provides (the contract), shared. |
| `sdk/design/sets/<name>/set.toml`, `STYLE.md` | A set's name, title and description, and its drawing rules. |
| `sdk/design/sets/<name>/glyphs/<family>/<name>.glyph.mjs` | The set's glyphs, in families by concept (below). |
| `sdk/design/sets/<name>/fonts/` | Digits, and the digikit small and large text font with its stock metrics (`metrics.mjs`). Font ids are `fonts/<name>`. |
| `sdk/design/project.json` | Its own Nx project, so a change there selects no device tests. |
| `packages/dkglyph` | The tool: `check`, `sheet`, `json`, `dev`; later the TS `<Glyph>` component. It renders pixels only; it writes no C. |
| `sdk/include/dk/design/glyph.h` | The `dk_glyph` type (hand-written). |
| `packages/patchkit/src/build/glyphs/` | Generation of `dk_glyphs.h` and `dk_glyphs.c` from the glyph JSON (below). |
| `sdk/include/dk/ui/<tier>/<name>.h`, `sdk/include/dk/ui/ui.h` | One header per component in tiers (metrics, widgets, components, layout, screens, stock), device-neutral API; `dk/ui/ui.h` includes them. Replaces `dk/page/widgets.h`. |
| `runtime/platform/ui/src/stock/<component>.c` | Stock implementation of a component. |
| `runtime/platform/ui/src/digikit/<component>.c` | Digikit implementation of a component. |
| `ports/fw/ui.toml` | Firmware declarations for stock components. Per-device differences live in `devices/*.toml` `[ui]` and `[capabilities]`; code branches on capabilities, never on a device name. |

Nothing derived from firmware is copied: our components replicate measured values; while a firmware-drawn bridge exists, it calls the firmware at run time.

Glyph families:

| Family | Glyphs |
| --- | --- |
| widget | knob, knob-bipolar, fader, pan, tune, bar, steps, switch, check, led (the row-template defaults) |
| toggle | latch, link, lock, mute, solo |
| status | busy, progress, health, load |
| kind | machine, effect, service, tool |
| media | card, usb |
| nav | back, enter |
| menu | edit, settings, track, log, bootscreen |
| pitch | detune, bend, slide, sub |
| tone | bright, drive, fold, pd, fm |
| voice | accent, pluck |
| unchanged | env, filter, fx (gains, mix), lfo, mod, play, transport, wave |

## 4. Glyph resolution

There is no `extends`. A module's `glyphs/` folder overlays the default set by id.

Order: the param's declared glyph id, then the module overlay, then the default set (`default_set` in `sdk/design/design.toml`).

- A selectable set must cover the catalogue. There is no fallback between sets.
- An override keeps the size class and kind of the glyph it replaces. `glyphs check` enforces this.
- A param with no glyph falls back by row template:

| Row template | Fallback glyph |
| --- | --- |
| encoder | widget/knob |
| fader | widget/fader |
| pan | widget/pan |
| onoff | widget/switch |
| tune | widget/tune |
| play | play/mode |

- `module:check` suggests glyphs from tags. The device never matches by name.

### Generated glyph data (phase 1, done)

- patchkit writes `dk_glyphs.h` and `dk_glyphs.c` into the temporary include folder of a module build, beside the workbench headers (`build/workbench/header.rs`), and their digest joins the object-cache key. Nothing is written for a module whose sources do not include `dk_glyphs.h`, so its bytes and cache keys are unchanged.
- The native build gets the pixels from `node packages/dkglyph/cli/glyphs.mjs json --module DIR` (default set plus the module's overlay), once per patchkit call that needs the header. The browser build (`buildDkm` in `packages/workbench-core/src/library/wasm/module-build.ts`, also the desktop app's compile worker) makes the same JSON with the same library: `glyphJsonOf(memorySource(tree), '/digikit/sdk/design', { module })` from `@digi/dkglyph/build` reads the design root from the build tree (`sdk/design` is in the inputs bundle, `patchkit:gcc-wasm-inputs`) and the module's `glyphs/` folder, and runs each `.glyph.mjs` as a `data:` module with its helper imports rewritten. `pk_glyph_uses` (the same `uses_of` as native) says whether a source includes `dk_glyphs.h` and which `dk_glyph_*` names it spells; only then are `pk_glyph_files` called, `dk_glyphs.h` and `.c` written to `build/gen`, and the glyph source compiled and linked with the module's first C object like the native build. A module that includes the header nowhere takes none of this.
- Layout: `build/glyphs/bitmap.rs` is the one packing function (one `u32` per column, bit 31 is row 0, as `services/lfo/src/picture.rs`); `c_files.rs` writes the C text; ids become `dk_glyph_<family>_<name>`. Fonts (`fonts/<name>`) use the same shape.
- The generated source is compiled apart and linked like the SDK library (`ld -r --gc-sections` from the symbols the module leaves undefined), so a glyph no source names costs nothing.

### Decisions (2026-12-07)

- Glyphs are compiled into each module: only the glyphs a module uses, generated by patchkit from the set at build. Content modules name a glyph in one line per parameter, so a later switch is a one-line edit.
- A resident set is a possible follow-up: its own service (`glyphs.dks`, one service with set files as data, so the set stays distinct and swappable). Machines and modules would depend on it; lookup is `dk_glyph_find(name)` returning `const dk_glyph*`, for the same registration call. About 1 to 1.5 days. Trigger: run-time set swaps, memory pressure from many glyph modules, or several sets.
- Module-specific overlays stay compiled in either way.

## 5. Parameter glyph record (phase 2)

Done in #1020: a module names a parameter's glyph through the service that owns the parameter, `dk_machine_param_set_glyph(dk_param *, const dk_glyph *)` for machine parameters and `dk_fx_param_set_glyph(dk_param *, const dk_glyph *)` for FX ones, called from `init`. Parameter handles are private to the service that issued them, and each SDK import binds to one service. These are real declarations, no macros.

Left for phase 2:

- **Glyph as packed data.** patchkit lowers the call into a separate record joined to the param at pack time (precedent: `dk_desc_param_latched`), so the 80-byte PARAM record is unchanged and the owning service reads the glyph with the param instead of taking a call. patchkit resolves ids at pack time and embeds the frames, deduplicated through `valueMap`. This bumps the contract.
- **Units.** Each param names its unit (Hz, ms, %, dB, semitones, none), so value text is right on every device.
- **Enum labels.** A stepped param names the label of each value ("SAW", "SQR"), paired with the frames of its states glyph.

## 6. Components (phase 3)

Interim bridges (one rule, section 1: each is replaced by its own component after an A/B, in the bridge order written there): the firmware components that finding 188 verified on DT2 1.17, DN2 1.12 and ST 1.42 are wrapped until then:

- confirm, multichoice, message, popup, progress, text window, name view, lists, toast, scrollbar, draw primitives.
- Large confirm (DT2, ST) and blocker (DT2) sit behind `[capabilities]`.
- ST's vertical menu has its own implementation.

Firmware components (milestone C, part 2): `dk_ui_popup_open/close` and `dk_ui_progress_open/set/close` (runtime 0.18.2, `<dk/platform/ui.h>`, `runtime/platform/ui`) are built beside confirm, message, toast and choice. The popup is the stock `PopupWindow` (a transient box with one text, closes itself at the end of the firmware's countdown, swallows the keys, and on the Digitakt II and Digitone II closes on NO; on the Syntakt NO is open until the device test has run) made by the firmware's own text helper (`cf.window.fn.popup_text_ctor`, which gives the stock timeout); the progress is the stock `ProgressWindow` (title, bar `value / max` with the value held to 0..max and the range scaled to fit the firmware's 32-bit arithmetic (`progress_range.h`), modal, never closes by itself; `cf.window.fn.progress_ctor`, `progress_set`). The call returns a handle (a serial number from a pool of `DK_UI_WINDOWS`, shared by both), and `dk_ui_popup_close` / `dk_ui_progress_close` release it. Not built: the progress's indeterminate mode (byte +0x74, animated by the tick; [O] in finding 188) and a popup callback or timeout argument (the helper has defaults; the full constructor takes both).

The knob cell grid, page dots and FX page tab are paint code inside the stock parameter page, not components. The SDK reproduces their geometry from primitives (stock style) or with glyphs (digikit style).

Canvas gains `blit` and `glyph` (built, step 1). `dk_page_canvas_v1` is gone: `dk_canvas` (`sdk/include/dk/platform/canvas.h`) is the one drawing surface, with nothing machine-specific in it, and both providers hand it out: `runtime/platform/ui` for tool screens (C: `blit` and `glyph` turn the glyph's rows bottom-up, as the firmware's Bitmap holds them, and call the stock blit; a thin wrapper, no glyph format beyond the row order) and the machines service for a canvas page (`native_page`: every call, over the clipped bitmap, through the one blit of `dkrt-svc-bitmap` that the knob cells use too). A page's own data moved to `dk_page_state` (version, size, track, PARAM values, parameter snapshot, level), and the draw callback is `draw(arg, const dk_canvas *, const dk_page_state *)` (machines 0.12.0, a clean break). A canvas has no size or version field: a module that calls the new calls needs the provider that has them, through the `since` of the import that hands out the canvas (`dk_ui_view_open` runtime 0.18.1, `dk_machine_page_set_canvas` machines 0.13.0). The value-to-frame rule is in the C header (`dk_glyph_frame_at`) and in `services/bitmap` (`Shape::frame`), both tested against `sdk/tests/glyph/frame-at.golden`. The knob glyph drawing of section 11 uses the shared crate's blit, which the page canvas also uses, so a glyph looks the same in a stock cell and on a custom page. Step 4 is built (milestone C part 1): the widgets draw through `glyph` and the drawn components and the sub-canvas exist (status below); the migrations of track-manager and the menu are not built. Long term, a service may draw a whole stock page with these components (section 11, rejected for now).

Device components. Drawn in C over `dk_canvas`, one header each in `sdk/include/dk/ui/widgets/` and `sdk/include/dk/ui/components/` with stories (built): `encoder`, `level`, `tune` (one glyph each, through `value_glyph.h`; the tune ring carries no number: the value shows on pressing the encoder or holding the page key), `slot` (icon and number, the SMP cell), `zoom` (icon and xN), `title_bar`, `selection_row`, `hint_strip`, `page_dots` (the stock shape of `dots.rs`), `value_bar`, `scrollbar`, `route` (`dk_route_draw(box, allowed, active, style)`: one tag per allowed `DK_ROUTE_MASTER`/`DK_ROUTE_SEND`, the active one inverted; the stock shows the route as the words of one settings row only, finding 65, so the tags are a digikit choice). The glyph widgets take the glyph as an argument (the set is the module's, `dk_glyphs.h`). The widgets were written by hand, not generated: four 10-line wrappers over one rule (`dk_glyph_frame_at`) gain nothing from a generator. `widgets.h` stays as the include of the widgets. Open: progress and toast/hint as firmware wrappers (part 2); knob-page cell (`dk_param_row_draw`, milestone A). `param_page` (the parameter page: a grid of `param_row` cells) - default parameter page layout: stock 4x2, placeholders for empty cells (Em 2026-12-16); other layouts through the style. Every component has one contract story, the one the on-device viewer draws, and one `-showcase` story (typical use, centred through layout, nothing clipped); its other stories are edge cases. Composition rules: section 1 "Composition".

**Track toggle grid (modelled stock pattern, not yet used; Em 2026-12-17).** The stock CONTROL ALL CONFIG and COMPRESSOR ROUTING screens (finding 211) show every track as a numbered cell and switch something per track with the TRIG keys. They are modelled from the measured paint and not used by any module yet; the planned users are the track manager and any module that lists all tracks and toggles something per track. The pieces, one owner each: `dk_grid` and `dk_layout_grid` (the one grid layout, which the knob page uses with `dk_knob_grid`), the widgets `dk_track_cell_draw` (states ON, OFF, UNAVAILABLE for a MIDI track, EMPTY), `dk_dotted_frame_draw` (the empty place, shared with the empty knob cell) and `dk_trig_hint_draw` (the "TRG 1-16" footer), the component `dk_track_grid_draw` (title bar, subtitle, the 2 x 8 grid, labels over spans of cells with an optional bracket, page dots) and the behaviour `TrackToggle` of `packages/dkcontrols` (which cell a TRIG key switches, UP and DOWN change the page; chords TRIG 1-16, UP, DOWN). The on and off state of the cells stays with the caller. Open: the join of L and R on page 2 and the bare 12-cell grid of the Syntakt (finding 211).

**Sub-canvas.** `dk_canvas_sub(parent, x, y, w, h)` returns a `dk_sub_canvas` value (`<dk/platform/sub_canvas.h>`; its `canvas` member is a clipped box inside the parent, origin moved to the box); a component draws in its region without knowing where it sits. Canvas calls take the canvas as `self`, so a sub-canvas is an ordinary value and needs no provider call. `text_height_in` measures text for a given font, with the one width table (`font_metrics.h`) behind `dk_ui_px_of`.

Firmware components with a destructor test (section 7): popup and progress wrappers join the list above in C part 2; the tool-view `key` path is removed once `dk_input_event` carries input.

Param metadata (units, enum labels) is not in this phase: it belongs to module value labels (one text formatter per parameter row).

The digikit menu is drawn by our own views (`runtime/apps/digikit-menu`, over `dk_canvas`): the DIGIKIT root, ABOUT, HEALTH, MEMORY, the MODULES browser and its INFO page; only a module's SETTINGS page is a firmware list (`dk_ui_menu_*`). The services' knob drawing (section 11) does not go through a canvas: it draws inside the firmware knob method, straight into the firmware bitmap.

The pattern behind these calls is section 12. A sub-canvas (`dk_canvas_sub(parent, x, y, w, h)`, built) is the box a component draws in: its own coordinates, cut to the box, nesting to any depth; the conformance cases of `sdk/tests/canvas/canvas.contract.test.txt` run it over both providers.

**Layout layer.** Stateless C functions over a box (any `dk_canvas`, usually a `dk_sub_canvas`) that write boxes into a caller-provided `dk_sub_canvas` array; no state, no allocation, no macro, one header per concept in `sdk/include/dk/ui/layout/` (the tier of section 1; the constants are in `metrics/`):

| Header | Functions | What |
| --- | --- | --- |
| `split.h` | `dk_layout_rows`, `dk_layout_cols`, `dk_layout_rows_sized`, `dk_layout_cols_sized` | N rows or columns with a gap; sized: size above 0 fixed, 0 shares the rest |
| `inset.h` | `dk_layout_inset` | padding: a box in from each edge |
| `align.h` | `dk_layout_place` (`dk_align_h`, `dk_align_v`), `dk_layout_place_at` (`dk_place`) | a child of w x h at left/centre/right, top/middle/bottom, or at a centre, edge or corner |
| `grid.h` | `dk_layout_grid`, `dk_layout_grid_cell` (`dk_grid`) | the one rule for a grid of equal cells: columns, cell size and pitch across and down, from the top-left pixel of the box |
| `knob_grid.h` | `dk_knob_grid` | the stock knob page's `dk_grid`: 25 x 26 cell boxes (`DK_PARAM_ROW_H`: the stock cell of `DK_PARAM_LAYOUT_H` = 25 rows and one more for the highlight, so descenders of the value text sit inside it; positions stay on `DK_PARAM_LAYOUT_H`; finding 203 section 7 [C]) at pitch 26 across and 27 down (constants of `dk/ui/metrics/knob_grid.h`, the one source) |
| `list_area.h` | `dk_layout_list_area` | list area and a 5 pixel scrollbar strip at the right edge, 1 pixel apart |
| `list_rows.h` | `dk_layout_list_rows`, `dk_layout_list_visible` | the rows of a list at a pitch (stock settings 13, the default; stock compact 8) |
| `strips.h` | `dk_layout_strips` | title strip (7 rows and a separator), body, hint strip (8 rows, digikit choice) |

Rounding: every part gets the floor of its share and the remainder is spread one pixel each over the first parts (sized: the first flexible parts), so parts and gaps fill the box and no two equal parts differ by more than a pixel. Parts and gaps stay inside the box (splits, strips, list area, aligned children); a part that no longer fits is cut to what remains, down to 0 pixels. Two cases leave the box on purpose: a knob grid cell that lies past the box is kept and cut when drawn, and an over-inset box (margins larger than the box) gives a 0-pixel box at (left, top), which may lie outside the parent and must not be drawn on. The scrollbar is 5 pixels with a 1 pixel gap and the title is 7 rows plus a separator row, both read from the stock menu (finding 188 section 3.1, [D]); the hint strip has no stock counterpart and is a digikit choice. Tests: `sdk/tests/ui/layout.c` (box arithmetic, and that drawing through the boxes lights exactly them).

## 7. Lifetimes

- Views own their components. A component made in a view is registered with it and released when the view closes. Modules never free UI objects.
- Release means close, then let the firmware sweep run detach and release the `shared_ptr` (finding 188).
- A wrapper reads the control-block shape (`make_shared` or `_Sp_counted_ptr`) per instance, never per class.
- No push, pop or close from a destructor or a detach callback.
- Pop-top skips detach, so wrappers close or remove by pointer.
- Short-lived handles are released by an explicit `dk_<component>_close`; there is no cleanup macro (SDK rule: no macros).
- A handle is a serial number in a pool (`window_pool.h`), never reused: a handle whose window the firmware removed (timeout, NO, the sweep) finds no slot, so `close` and `set` on it do nothing. The detach callback is registered before the push and frees the slot; an owner that unloads has its open windows closed (the progress is modal and its closer is gone).
- Each wrapped firmware component has a destructor and heap test (section 12, rule 6), split by what each level can see. Host (`runtime/platform/ui/host/tests/window_life.rs`: the real sources over a fake that records our calls and models neither the firmware's destructor nor the heap): the pool slots and handles, the order of open, close, unload, full table and refused push, that our close calls the firmware close at most once per window and never a destructor, that the use count we hold is released exactly once, that the strings we make are destroyed, and the range given to the bar. Device (`runtime/platform/ui/tests/ui-demo/windows.device.test.ts`, written, run at the gate): the windows on the view stack, the firmware's sweep taking them off, NO closing the popup on each device the test runs, and the free heap (the debug module's heap monitor) back at its start after a popup and a progress closed and swept, and after an unload with a progress open. No harness constructs firmware View objects, so there is no assembly-level test.

## 8. Tests

| Level | Test | Proves |
| --- | --- | --- |
| unit | `packages/dkglyph` | Overlay resolution, override rule, export. |
| unit (`sdk:test-host`) | Host build | Generated headers compile; drawing stays in bounds. |
| unit (`runtime/platform/ui/host`) | Fake firmware | Stock wrapper calls, lifetime order, both control-block shapes. |
| integration | patchkit | Glyph record round trip. |
| e2e | `ui-demo` fixture extended into a component gallery | Firmware components (popup, progress, confirm and the rest) on dt2, dn2 and st, `dsp: 'zero'`. |
| unit (`dkstories`) | Stories and goldens, `stories:check` | Every drawn component in each state, byte-exact per device, on the host reference canvas. |
| e2e | `test/design-stories-<section>` viewers | The contract stories on the real `dk_canvas` of each device. |

- Module device results replay from the cache when their built bytes do not change.
- Renames are proven by identical pack bytes, the moved-lines check and the test ledger.
- Open: whether a machine page can be drawn with `dsp: 'zero'`.
- The canvas is the pilot seam contract: its cases are `sdk/tests/canvas/canvas.contract.test.txt`, run through both providers by the Nx project `canvas-contract` (`test-host-c`, in CI), checked by `test-contract.mjs` and measured by line coverage ([TESTING.md](../TESTING.md) "Seam contracts").

Contract coverage runs through the stories (milestone B). Each provider of a surface proves the surface with the same contract stories: the host reference canvas, the C ui provider (host fake), machines (host fake), and once per device on the emulator through the viewer. Consumers (module types, services using a component) need no contract of their own. `tools/nx/check-stories.mjs` derives the component list from the public headers and fails a component with no contract story. Later contract suites: `dk_input_event` (step 3), firmware components (destructor tests, ui-demo rows). The list goes to the test-architecture session for its `*.contract.test.ts` rule: a provider change whose contract passes should not select every consumer; the full run stays at runtime releases and at the end.

Seam contracts (convention, test architecture). A seam is a public header; the implementation files are named after the seam, and its contract is `<seam>.contract.test.*`. The canvas is the pilot, as Nx structure:

- the contract target is named `test-host-c`, so GitHub CI runs it on every push;
- consumer device tests depend on it through project edges;
- it extends `tools/lint/test-contract.mjs`;
- the trust metric is the contract's line coverage of the seam implementation.

No nightly full run exists (device tests need the local emulator and firmware), so a PR's first gate stays full. Narrowing rechecks would need a selection rule; that is deferred until the pilot's numbers and the keeper's test-impact-analysis measurement (per-test emulator coverage through addrmaps) are in.

The pyramid, lowest level first: host unit tests of frame, event and layout logic; stories with goldens per component; the contract stories on each device; ui-demo rows and destructor tests for firmware components; fixture device tests only for what the screen or firmware alone shows.

Phase 3, per step (lowest level first; a device test asserts only what the screen or firmware shows). Step 1 is PR #1157 (merged).

- Step 1: C host test of the ui canvas `blit`/`glyph` over a fake firmware blit; Rust unit tests of every page canvas call into the clipped buffer, edges included; one golden frame table for the C and Rust frame helpers; shot's page pixels byte-identical before and after the move (host); device: the native-page and ui-views fixtures each draw a glyph and their tests assert its pixels on screen.
- Step 2 (milestone B; in the batch of section 9, the viewer and its device test run at the merge gate): the reference canvas is tested against the device by conformance stories, the LOOK half of the same A/B that retires the stock wrappers (section 1, tiers) (layout exact; letter shapes inside text boxes may differ, device text is the firmware font); goldens are exact 1-bit PNGs, updated only by an explicit step, the PR shows changed images.
  - How it runs: `mise run stories:check` draws every story of `sdk/stories/` on every device with a `[screen]` in `devices/*.toml` and compares the pixels with `sdk/stories/golden/<device>/<story>.png`; a difference writes `out/stories/<device>/<story>.actual.png` and `.diff.png` and exits 1. It is the `test-host` target of `@digi/dkstories`, so `test:changed` and the gate run it. `mise run stories:update` writes the goldens (the one way to accept a change). `mise run stories` (no arguments) is the live preview (`packages/dkstories/preview`, Vite, no site build): each story per device with golden, current and a difference image, reloading when a story, a component header or a golden changes. `tools/nx/check-stories.mjs` (a `patchkit:repo-check` command) fails a public component header (`dk/ui/ui.h`, `dk/ui/*.h`) with no story and a stale font data file (`font_*.inc`). A story is a C function drawing one component in one state on a `const dk_canvas *`; the reference canvas is the machines page canvas driven by `draw_page`, over a host surface with the digikit font. Packages: `packages/dkstories` (runner and preview), `sdk/stories` (stories, goldens).
  - On the device: the tool fixtures `test/design-stories-<section>` (one per tier with contract stories, `tests/fixtures/modules/design-stories-<section>`, built from the one viewer source `tests/fixtures/modules/design-stories`: a module image is limited to 131072 bytes) draw the same story sources on the real `dk_canvas` of a `dk_ui_view_open` view (keys step the stories), and their device tests `design-stories-<section>-tests:test-device` compares the screen with the goldens. The device runs the contract stories only (below): each viewer lists them from `dk_story_section`, the test takes the list from the viewer. The limit of the comparison: it is exact outside the text boxes of the story, which the fixture records from the story's own text calls; inside a box it asserts only "the device has ink where the golden has ink" (firmware font against ours, same widths). So a string drawn at the wrong place inside its own box can pass, and non-text pixels inside a text box (a frame or fill that overlaps it) are not compared there. Text position is proved by the box, not by the letters. Written, run at the milestone merge gate.
  - Contract stories: every public component (each `dk/ui/widgets/<name>.h` and `dk/ui/components/<name>.h`, lower case with underscores: `title_bar.h`) has at least one story marked as its contract story, the third field of its declaration in `sdk/stories` (`{"tune-contract", tune_contract, "tune"}`; 0 for the others). `tools/nx/check-stories.mjs` reads the components from the headers and fails a component with no contract story and a mark that names no component. A story of milestone C named `<component>-contract` migrates by writing the mark in its declaration.
- Step 3 (milestone A): host tests of the event translation from each firmware input path into `dk_input_event`; device: ui-views (keys) and native-page (encoders) assert the events a module receives.
- Step 4 (milestone C part 1): stories with goldens per widget; device: shot's page on screen (SMP and ZOOM icon + text).
- Step 5 (milestone C part 2): stories with goldens per drawn component and for the sub-canvas clip; ui-demo gains popup and progress rows; an assembly destructor test per wrapped firmware component (open, close, unload, destructor ran, heap back to its start); track-manager's existing device tests keep their assertions.

### Contract coverage (audit 2026-12-21)

The UI-surface selection rule (sdk-surface-selection.md section 8: a component change whose re-rendered story goldens are unchanged selects no device run) is only as safe as the stories are complete. The audit lists each public header against its stories (counts from the tree, `sdk/stories`, after the stories added with it; a story is a table row counted with `grep -cE '^\s*\{"[a-z0-9-]+",'` over the tier's `.c` files).

| Tier | Headers | Showcase and edge stories | Contract story file (device viewer) | Notes |
| --- | --- | --- | --- | --- |
| `dk/ui/widgets` | 11 | 11 / 11 files, 42 stories | 11 / 11, in `test/design-stories-widgets` | every widget has a clamp, NULL-glyph, size or style story besides its showcase |
| `dk/ui/components` | 18 | 18 / 18 files, 117 stories | 18 / 18, in `test/design-stories-components` | states read per component against its captions: selected, empty, long text (cut), scroll ends, paging, unavailable, style |
| `dk/ui/layout` | 11 | 11 / 11 files, 24 stories | none by design (geometry, no pixels of its own) | edge cases: oversized, short and narrow boxes, overflowing columns |
| `dk/ui/controls` (`focus.h`) | 1 | none: behaviour served from the system package (`dk_focus_*` imports since runtime 0.20.2, #1374), no pixels | none | behaviour only, see below |
| scenarios (`sdk/stories/scenarios`) | | 8 files, 86 stories | not on the viewer | `menu_*` (2 files, 26) and `demo_*` (2 files, 29) drawn scenarios; key-script scenarios `browser`, `cells` and `panel` (23, merged with #1349) and `track_toggle` (8, this PR) |

`stories:check` (`tools/nx/check-stories.mjs`) keeps the first three columns true: a header without showcase or contract story, or a contract list that differs from the viewer sources, fails it. What it cannot see is a state a component has and no story draws, so the audit compared each header's states with the story captions. Gaps found and filled with this audit (8 stories, 24 goldens):

| Gap | Story added |
| --- | --- |
| `dk_level_draw` value above 127 clamps (the other value widgets had a clamp story) | `level-clamp` |
| `dk_zoom_text` shapes past x10: x10, x100, x1000, MAX (only x3.6 was drawn) | `zoom-range` |
| `dk_value_bar_draw` with a maximum of 0 and in a box too small for the frame | `value-bar-degenerate` |
| `dk_search_bar_draw_scrolling` / `dk_search_bar_advance` (only in a menu scenario, which the selection rule does not look at) | `search-bar-scrolling` |
| `dk_layout_strips` in a box shorter than the strips | `strips-short` |
| `dk_layout_list_area_w` with a wider strip, and a box narrower than the strip | `list-area-narrow` |
| `dk_layout_list_rows` with fewer rows than fit and with more than fit | `list-rows-counts` |
| `dk_layout_row_columns` with columns wider than the row, and with no flex column | `row-columns-overflow` |

Behaviours (`packages/dkcontrols`). Seventeen modules have unit tests beside them (counted as `find packages/dkcontrols/src -name tests.rs`): `cell_page`, `component`, `dialog_result`, `feel`, `focus`, `input_event`, `knob_motion`, `list_cursor`, `page_peek`, `side_panel`, `text_field`, `track_toggle`, `turn_curve` and, added with this audit, `chord`, `control`, `control_event`, `cells` (the chord match rule, the key slots, the first-press and tap rules, and the cell range rule `span`/`fits`). The files not listed are plain data (`*_action`, `*_id`, `*_result`, `focus_error`, `turn_step`, `value_unit`, `key_timing`, `event_flags`, `char_set`) or traits (`chord_sink`; `chord_walk` is the test walker).

Gaps left:

- Scenarios of behaviours: `track_toggle` has a key-script scenario (`sdk/stories/scenarios/track_toggle.c`, 8 goldens per device) on the script harness of PR #1349. `text_field` and `dialog_result` have unit tests but no scenario: their frames are drawn by the firmware today and need our own components first.
- Scenarios are not contract stories and do not run in the device viewers; the device viewer compares what the firmware's `dk_canvas` draws for the contract stories only.
- The state audit is by reading headers against captions; it is not a mutation or line-coverage measurement of the component headers.

## 9. Phases

**Status (2026-12-16, merged since: see 2026-12-19 below).** Merged: step 1 (#1157), milestone A (#1202), the SDK docs (#1211), the docs site (#1225, #1244, #1248), the behaviours (#1232) and the tags plan (#1221). This batch (lane ds-layout, one PR, reviewed as a whole) holds: B (the digikit font, stories, goldens, the on-device viewer), C part 1 (widgets rebuilt on `glyph`, components), the layout layer, the tiers, the catalogue, the contexts, the popup and progress wrappers, the P1 components (`side_panel`, `check_list`, `search_bar`), findings 203, 206 and 207, encoder feel (findings 201 stock encoder filter and 202 stock interaction conventions; the stock filter in dkcontrols, `ListCursor` on the class-E filter, feel by parameter role as device data, `DK_ROW_SLOT`, machines 0.13.1) and the canvas contract pilot (Nx project `canvas-contract`, the seam rule in `test-contract.mjs`). Also: [204](../findings/204-stock-side-panels-browsers-tags.md) (stock side panels, browsers and tags).

**Machines feel, loud absence (2026-12-16, batch 2).** `Steps::set` no longer falls back to the placeholder curve for an unknown device or role: it returns `FeelMissing` and the row stays as it was, and applying a module whose role the device has no feel for is refused (`E_FORMAT`) before a row is written. The placeholder curve and `Steps::set_legacy` are deleted (2026-12-18): a row never set has no curve and is not stepped, and the host test helper sets a real device and role. This changes machines bytes, so it is proven in the batch 2 gate.

**Batch 2 (lane ds-batch2, stacked on the batch above, one PR after it merges).** Contents:

- `test/demo-machine`: a fixture machine, its stories and a device test (counts from the module's report, text boxes recorded); `dk_param_page_draw` (stock 4 x 2, a style of {cols, rows, x, y}), the cell states NORMAL, UNAVAILABLE and EMPTY (`dk_param_empty_draw`, the dotted 17 x 17 outline measured on DT2 and DN2, Syntakt open [O]); finding 203 section 7.
- `test/demo-fx`: the `route` component (`dk_route_draw`) and a fixture effect that is on the stock FX page on the device; its own FX page design (the stock 4 x 2 grid through `dk_param_page_draw`, the route tags on a second page) is host stories only until fx step F6.
- SDK screenshots: a manifest from dkstories, a contract image and a gallery per component in the docs, exact PNGs served unprocessed.
- DIGIKIT menu redesign drafts: 22 screen stories (8 current, 14 proposed) and `dk_settings_pane_draw`, with Em's answers recorded under "DIGIKIT menu redesign" below (multi-select filter, SORT keys, modules only, text kind tags).
- Brand glyphs (lane ds-brand-glyph): the digikit logo as `brand/logo` (32x32, ABOUT), `brand/logo-medium` (27x27, DIGIKIT root pane) and `brand/logo-small` (15x15, the settings pane icon slot); the ABOUT and root stories.
- Preset-browser pieces (lane ds-browser-list): `dk_browser_list`, `dk_selection_block` and `dk_layout_browser_window` after the stock preset browser (finding 210), our large font, kind tags, `dk_scroll_text` (finding 209, a digikit default rule: read from the stock code, not seen on screen) and the redesigned MODULES stories.
- Row columns: the layout `dk_layout_row_columns` and the component `dk_column_row`, one rule for every list row with several texts (the MODULES rows, the INFO and ABOUT pages).
- Decisions of 2026-12-17 (Em): recorded once, in "Requirements, Em's answers", "MODULES layout" and the row-columns rule under "DIGIKIT menu redesign" below. Also: the search and filter bar draws its scrolling value where the plain draw does (`dk_search_bar_value_x`).
- dkcontrols: the chord lists as data (`Chord`, `CHORDS` per behaviour, `TrackToggle`), in this PR. Still to come, merged in later: the dkglyph library fix (lane ds-glyphlib).
- Cross-session ownership: the Syntakt session writes the waveform component and the first dkcontrols C glue (SampleViewport) in #1220 after this batch; the shortcuts session ports the view pool to Rust, builds the approved routing rules and the scope matcher (section 15), and changes mantra, project-manager and track-manager to return 0 for unused keys.
- After batch 2: the `flags` word via the shortcuts port, the behaviours wired into C with chord lists as data, the ui-demo Behaviours row with the stock A/B.

**Status (2026-12-19).** Merged since the 2026-12-16 status: batch 1 (#1260), batch 2 with the menu redesign drafts, browser pieces and row columns (#1288), the design-stories viewer split (#1289) and the viewers and ui-demo on the Syntakt (#1299), #1315 (machines refuse parameters beyond the device's knobs; demo machine and effect fixtures), #1316 (`dk_focus` Rust core, `CellPage`, the `focus.h` draft; safe-by-default items 2, 3a, 3b, 4, 5a and 5b; 3c dropped) and #1324 (the selected parameter cell's highlight is one row taller, `DK_PARAM_ROW_H` and `DK_PARAM_LAYOUT_H`, Em's option B). In flight: #1286 (module IDENTITY, scan, CardListing; runtime stays 0.19.0) and #1294 (the menu list model); the menu steps are in [digikit-menu](../plans/digikit-menu.md).

**Status (2026-12-23).** Merged since the 2026-12-19 status: #1374 (the parameter page and the C side of `dk_focus`), #1371, #1372, #1392, #1395, #1396, #1398 and #1400 (see the top of this file). In flight: PR B (the `dk_focus` list component served from the package; the menu's panels and INFO under `Focus`; lane `list-component`, no PR yet), #1405 (doc comments in Simplified Technical English for the ui headers; in the merge queue); #1406 (stock scroll and sample browser findings 233 and 234) is merged. The step list with owners, files, checks and order is in [digikit-menu](../plans/digikit-menu.md) section 4.

**UI test approach (Em, 2026-12-21).** Host stories are the UI components' contract (pixel goldens per device) and key-script scenarios prove interaction (events in, frames out, a fake block clock). Device runs are only for what the host cannot see: the device canvas through the viewers, seams (imports, view lifetime, firmware key routing) and firmware facts.

**Next steps (2026-12-23).** Details per step: [digikit-menu](../plans/digikit-menu.md) section 4.

- Order (Em): PR B (the `dk_focus` list component, panels and INFO into `Focus`), then a small follow-up with the panel and scroll C verbs, then the sample chooser screen (split and four conditions in the menu plan, step 9). Components step 2 (ten components into the package, one PR) follows PR B and can run beside the chooser.
- Menu step 5 part 2 (retire the stock INFO page and the duplicate formatting) and step 6 (key routing: the pool stops unused TRIG and passes transport): done with the menu's own views (menu plan).
- Mantra onto the shared parameter page (the mantra session; request pending). The track-manager grid does not move onto `TrackToggle`: it picks one track with a cursor, and `TrackToggle` has none (2026-12-24).
- Generated constants (`focus.h` key codes; name length 16 against 15) and the stock checks (DN2 font capture for finding 210).
- Doc comments in Simplified Technical English for the rest of the SDK headers (`sdk:docs:check`: 223 of 1105 missing on 2026-12-22).
- The measured jump-table flag PR (parked) and the Syntakt hardware check at the end of the milestone.

**Next steps (2026-12-19), planned.**

- The `dk_focus` C glue (done: the `flags` word is #1336, the glue #1374).
- Component code, option c: step 1 moves the parameter page into the system package (done, #1374, runtime 0.20.2); step 2 moves the rest. Step 2, first slice (with the list component, runtime 0.20.4): scrollbar, title bar, column row, side panel and search bar are package imports; the catalogue stories of these components draw through the same C files. Second slice (runtime 0.20.6): `dk_page_dots_draw`, the only component left with a copy outside the package (mantra), and the generic helpers with it: `dk_text_*`, `dk_path_*`, `dk_sample_view_play_glyph`, the waveform with its parts (`dk_waveform_*`, `dk_peaks_*`, `dk_range_markers_*`, `dk_playhead_*`) and `dk_frame_window_*` (code in `runtime/apps/ui-components/src/{text,path,sample_view,waveform,peaks,range_markers,playhead,frame_window}.c`). `scroll_text`, `selection_block`, `selection_row` and `check_list` stay header-inline in the one translation unit of the ui-components part until a module calls one.
- The core/ui half of safe-by-default belongs to the shortcuts session.

**Dialog rule (Em, 2026-12-19).** Our dialog components will follow this rule (not implemented yet): a choice that cannot open because another dialog is open is logged (`UI_OPEN_REFUSED`), returns `DK_E_BUSY` and gives no `done` (as pressing NO on a stock choice); a busy confirm is answered "no" through `done` on the next UI pass, run as its owner; messages wait in the queue as before.

**Remaining order:** `flags` word and the C hookup with the ui-demo Behaviours row and the stock A/B; the DIGIKIT menu redesign; module migrations (project-manager, mantra); the waveform after the samples service is tidied (extensible architecture, PR 3h); phase 5; tags (later).

**Batch rules:** a reviewer reads the whole batch before Em does; this plan is updated with each batch.

| Phase | Status | Scope |
| --- | --- | --- |
| R | Done | Renames and moves: `sdk/glyphs/digikit` to `sdk/design`; glyph families by concept; `DK_GLYPH_*` to `DK_ROW_*` with deprecated aliases; docs and skills updated. No behaviour change. |
| 1 | Done | Overlays, C and JSON export, `<Glyph>` component, gallery knob-page mock. Missing glyphs: filter/cutoff, env/amount, wave/select, voice/pick or tone/colour (per review), pitch/ratio, mod/direction, fx/density, media/sample; module icons. |
| 2 | Deferred (2026-12-14) | Packed glyph data: a low payoff (tooling, one import less, nothing visible on the device). Units and enum labels belong to module value labels; units follow its DT2/DN2 milestone. |
| 3 | In progress; step 1, A, B, C part 1 and the safe-by-default items merged (status 2026-12-19 above) | Step 1 is PR #1157 (merged): one `dk_canvas` with `blit` and `glyph`; machine pages take `draw(void *arg, const dk_canvas *, const dk_page_state *)`; clean break for page modules (shot rebuilt). The rest is three milestones. **A (lane ds-input):** one `dk_input_event` and `dk_ui_view_set_input`, passed next to the owner's context (section 12); the parameter row; the canvas contract suite; canvas calls take `self` and `dk_canvas_sub` returns a box value; `text_height_in`; the pack-guard fix so glyph pixel data is not scanned as firmware addresses (the design-stories viewer's glyph table then becomes generated); PR #1202 (merged). **B (merged in #1260):** the digikit font (our own 1-bit small and large font in sdk/design with the stock metrics, measured, not copied pixels; the one width table; the font of the safe-mode screen), stories and goldens, `mise run stories` (preview), `stories:check`, `stories:update`, the contract mark, the on-device viewer `test/design-stories`, `dk:dev --module` for tools; encoder delivery stays [D] until a device proof. **C part 1 (merged in #1260):** `widgets.h` rebuilt on `glyph`, generated and split; components; SMP and ZOOM icon plus text; remove the tune numbers; switch SMP to #1126's slot glyph when it merges. **C part 2:** the layout layer, the firmware popup and progress wrappers (`<dk/ui/stock/popup.h>`, `<dk/ui/stock/progress.h>`; built, host-fake destructor tests; ui-demo rows POPUP and PROGRESS, `windows.device.test.ts` written, run at the gate; runtime 0.18.2), track-manager, project-manager and mantra migration, removal of the tool-view `key` path. |
| 4 | Done (#1020); its ownership is replaced by section 11 | One hook on the stock knob-drawing call (finding 189) draws a parameter's digikit glyph when it has one and the stock knob otherwise, for machine and FX pages alike. The machines service owns the glyph table, keyed by the parameter's firmware code, unique per loaded parameter (the knob call carries the code, not the page or the cell, and the geometry differs per caller; machines take codes from their claimed row range and FX from `fx_param_rows` and `send_param_rows`, disjoint ranges of the image, proven by an assembly test of the loader), the frame choice, the blit and the hook. It already owns the page hooks on DT2/DN2, the only Bitmap/blit code and the machine-type reader, and loads from the card (nothing flashed). The FX service passes its entries to machines through one small named export ("register a glyph for a page cell") on load and removes them on unload; FX depends on machines, not the reverse. A cell with no glyph draws the stock knob unchanged; label, value text and highlight stay stock. If a dedicated page service is needed later, the table and drawing move behind the same builder calls. Why not `runtime/platform/ui`: it is C flashed into the image with no Bitmap/blit code, and a single `dk_param_set_glyph` across services would need a shared handle registry. Order: SDK versioning V3 (per-service loader checks, `docs/plans/sdk-versioning-by-service.md`) lands first; then the row-template call `dk_machine_param_set_glyph(prm, u32)` is renamed `dk_machine_param_set_row` (machines 0.9.0), freeing the name; then the glyph build (DT2/DN2), then the 8 modules' mapping, then Syntakt after its missing hooks. **Status (2026-12-08):** DT2/DN2 drawing is committed (machines and fx 0.10.0; the hook on the stock knob call, finding 189). The frame follows the value (the cell paint repaints with the current value on every change), the glyph sits in the stock knob's 17-row box, the fixture `glyph-params` proves a glyph and a stock knob in one page, and the fixture `glyph-set` proves every glyph of the default set on a machine page and an effect page. The 8 content modules carry their parameter mapping (the table above section 10), except the stock-knob entries; SMP and ZOOM need icon and text drawing. Syntakt: the same 8-byte knob call exists in its cell paint (finding 189), the machines object is the peer-audio file with the one hook added, and `glyph-peer.device.test.ts` proves a glyph in its cell on the ST screen (proof PNGs under `out/runs/glyph/st/`). |
| 4b | Done | Knob drawing per service (section 11): machines and fx each patch their own `ParameterSet` class's knob slot word (finding 189, "Per-class patch"); fx no longer needs machines. |
| 5 | Planned (study done) | Machine pages owned by the machines service (section 13). First work item: the device proof of the study's six open questions. |
| SDK docs | Parts 1 and 2 merged (#1196, #1211); site open (#1225) | SDK documentation (section 14): Doxygen-style comments in all public headers, `packages/sdkdocs`, the `/sdk` site section, `llms.txt`, a completeness check in the gate. Part 1 (#1196) and part 2 (#1211: `sdk/decl` params, returns and example, Doxygen comments in the generated headers, the `DK_E_*` and `DK_LOG_*` enums) are merged; the docs site (#1225: Docs nav to `/docs/`, then SDK documentation from sdkdocs' Markdown, Pagefind search) is open. Every new public SDK symbol gets such a comment. |

### Parameter glyph mapping

Agreed 2026-12-07. Value source: the shown 0..127 (FX: the shown range) as v = x/127 (unipolar) or -1..1 (bipolar). Glyph names are `family/name` in `sdk/design/sets/digikit`; frames in brackets. "W" is a generic widget. Entries without a value glyph or with W stay on the stock knob unless marked mapped.

The set fixture `test/glyph-set` proves every parameter glyph draws (`services/machines/tests/device/glyph-set.device.test.ts`); each content module's `set_glyph` line is reviewed against this table.

| Module | Param | Glyph | Frames |
| --- | --- | --- | --- |
| fx ascend | RATE | fx/rate | 9 |
| | DIR | fx/sweep-dir (bipolar, 0 = node) | 11 |
| | DENS | fx/notch-density | 5 |
| | DEPTH | filter/notch-depth | 7 |
| fx freqshift | SHIFT | fx/freqshift (bipolar) | 7 |
| | SPREAD | fx/spread | 6 |
| | DRIFT | W widget/knob (fx/drift stays an icon): stock | 25 |
| | RATE | fx/rate | 9 |
| | FDBK | fx/feedback | 11 |
| machine pluck | DECAY | env/decay | 9 |
| | PICK | voice/pick (0 end, middle at 0.5, mirrored beyond) | 13 |
| | BRIGHT | tone/bright | 12 |
| | COLOR | tone/softness | 6 |
| machine shot | SMP | play/sample (lit box with the slot number) | 16 |
| | START | play/start-knob | 15 |
| | END | play/end-knob | 15 |
| | PLAY | play/mode (states) | 4 states |
| | TUNE | widget/tune (bipolar, detent ticks) | 25 |
| | ZOOM | play/zoom icon + xN text (no value glyph): stock | - |
| machine analog | DET | pitch/detune | 11 |
| | WAVE | wave/saw-pulse | 13 |
| | SUB | tone/sub-fold | 7 |
| | FOLD | tone/fold | 12 |
| machine bd | BEND | pitch/bend-amount (unipolar) | 12 |
| | INDEX | tone/fm | 11 |
| | RATIO | tone/ratio (exponential 0.25x..4x) | 12 |
| | NOISE | W widget/knob: stock | 25 |
| machine pd | PD | tone/pd | 12 |
| | CURVE | tone/pd-curve | 13 |
| | DET | pitch/detune | 11 |
| | FOLD | tone/fold | 12 |
| machine tb303 | WAVE | wave/saw-square (states saw, square) | 2 states |
| | ACC | W widget/knob: stock | 25 |
| | CUT | filter/cutoff | 10 |
| | RES | filter/resonance | 7 |
| | ENV | W widget/knob (a plain amount): stock | 25 |
| | DEC | env/decay | 9 |

## 10. Open items

- ~~`native_page/dots.rs` draws page dots unlike any stock caller (finding 188).~~ Done (2026-12-08): the stock shape for any page count, count read from the view's page vector.
- ST on/off and play rows are unconfirmed.
- Row-to-glyph painters on all devices.
- Parameter-glyph mapping (2026-12-07): applied to the 8 content modules except the stock-knob entries above; SMP and ZOOM need icon + text drawing.
- Syntakt: done for machine parameters (the knob-method patch in the peer-audio machines file; no source draw, code hooks, type reader or main-OS object are needed for glyphs). Open: FX pages on the Syntakt (no fx service there), the stock label under a card machine's cell reads its code number ("103" for LEVEL) on the ST page, and `glyph-set` is too big for the Syntakt's parameter-row reservation.
- Browser build of the glyph C files: done (worker wiring above); its byte-identity against the native pack is the `glyph-params` case of `@digi/web:test-compile`, not yet run (needs the gcc-wasm toolchain).
- ~~patchkit hashes only `.rs` for Rust services.~~ Done in #993.
- ~~Verify that unloading a provider with loaded dependents is refused on every path.~~ Done (2026-12-08): [finding 193](../findings/193-provider-unload-refusals.md); the live job refuses a service file alone, the manager takes consumers (fx, then its effects) down first, no code gap; tests added for fx -> machines and the glyph take-back.
- ~~Glyph device tests in link mode.~~ Done (#1044): `glyph`, `glyph-set` and `glyph-peer` assert only the screen, so they run in the default `link` DSP mode.
- ~~An effects-only card brings machines (fx needed machines since #1020).~~ Done: section 11; an effect plans fx alone (finding 193).
- Layer enforcement (follow-up): `tools/nx/layercheck.mjs` scans text. Dependency rules move to the Nx project graph with layer tags and a `depConstraints` table (checked from `nx graph --file`; `@nx/enforce-module-boundaries` sees only TypeScript imports, Nx Conformance is a paid feature); code-pattern rules move to ast-grep (Rust, C, C++, TypeScript, TOML, YAML; GritQL has no C). The object-symbol rule stays a script. The graph check would have refused fx -> machines.
- SMP: switch to PR #1126's slot glyph (Syntakt heap, SMP slot glyph, signal chain model P1) when it merges; milestone C part 1.
- Syntakt font height [O]: confirm the stock font's row count (callers assume 6 rows); the digikit font matches the stock metrics by content on the third device.
- Encoder feel for module rows (owned here, branch feat/encoder-feel): the stock filter (finding 201) is `KnobMotion` and `TurnCurve` in `dkcontrols`. The feel follows the parameter's role, as device data: encoder, fader and pan are unit; onoff and play are stepped; tune is fine; slot is the sample-slot feel with one slot per step (`DK_ROW_SLOT` for shot's SMP). Decided by Em (2026-12-17): the SMP knob keeps the stock slot feel (X3) on the Digitakt II and Digitone II and also on the Syntakt, where it is a digikit decision (the Syntakt has no stock X3 row, finding 201); Em still tries it on the real Syntakt in the hardware session.
- Encoder delivery into tool views is [D] until the device proof of milestone A.
- `FontData` pointer guard in `native.rs` (reviewer note on #1157).
- Declaration-driven widget choice (phase 5): the widget of a parameter follows its declared kind (continuous, discrete, on/off, status) and the glyph its skin, so a generated machine page picks `value_glyph`, `choice_icon` or `indicator` from the declaration (sdk/decl) instead of by hand.
- Generator survey (generators emit data, never code): patchkit `sdkgen` writes `static inline dk_<kind>_add` wrappers in `gen/records.h` -> replace them with one hand-written helper over the generated records; the workbench `c_header.rs` writes inline accessors -> hand-written generic accessors over descriptor data; the wire `c_codec` writes one function per message -> a table-driven codec with generated descriptors.
- Stock geometry (finding 203, stock UI geometry; [V] values are in `ui/metrics`, so a later correction is a data change): drawn now: the title's centred text, rounded ends and `..` plus the last n - 2 characters, the compact and settings list styles (the settings bar skips its four corner pixels), the baseline model of text placement (`metrics/font_boxes.h`: ascent and descent per font). Not drawn yet: the scrollbar's dithered track and outlined thumb (drawn from 3 rows, thumb rounded half up, no minimum; a thumb of 0 rows draws 2), the settings list's label and value columns, the narrow 5 row font data. [O] unresolved: toast position, the text window, the Syntakt dialogs, the scroll mode (minimal, keep row, top row) each view uses, and the absence of a stock hint strip and value meter (cannot be shown statically).
- Stock UI backlog ([finding 204](../findings/204-stock-side-panels-browsers-tags.md), ranked). P1 (the DIGIKIT menu redesign): `side_panel`, `check_list`, `filter_panel` and a panel stack, the filter and search header bar, and a left-panel hook in the stock menu wrapper (`has_left` is 0 today). P2 (tools and scenarios): `tag_selector`, `tag_store`, `browser_list` and folder navigation, the bank overlay, `two_column_list`. P3: waveform view (built: `waveform`, the Digitakt II slice editor's look on all three devices because the other two have no stock waveform view; draw only over caller-owned peaks, status classes EMPTY, LOADING, READY and NO_DETAIL, an optional playhead; metrics `waveform.h`; stories with goldens; the SHOT page uses it), step grid, character picker, envelope and LFO graphs, the remaining unwrapped dialogs.
- P1 built (lane ds-p1): `side_panel` (open panel and closed edge tab as one component with an `open` state), `check_list` (a selection row with the stock check mark, compact by default) and `search_bar` (the stock `SEARCH` bar and digikit's own `FILTER` style); metrics `side_panel.h`, `check_list.h` and `search_bar.h` carry the finding 207 values. The panel and the bar take the list box and place themselves in it; the stories of the panel and the bar are screen stories (`DK_STORY_SCREEN`, drawn on the full screen, centring the tab on rows 29..33 and the bar on rows 55..63); the check list fills one row box and has page stories (the compact list is the showcase, the settings bar style a variant that is digikit's choice). `filter_panel` and the panel stack come with the behaviour in dkcontrols. Follow-up: the stock search bar uses the header font, which is the UI font with a 1 px space; our canvas has no such option, so the bar draws in the small font (2 px space) and its text is 1 px wider per space.
- Geometry for the P1, P2 and P3 components above (side panels, check lists, search bar, bank overlay, tag selector, waveform) is in finding 207; the waveform component's stock style is DT2's slice editor (DN2 and ST have no stock waveform view).
- Waveform component: agreed with the Syntakt and machines session (PR #1238): a draw-only `waveform` component (box, state, stock style after a stock geometry study) plus a pure fetch, retry and zoom behaviour that consumes pinned status classes. After this stack merges.
- Rules recorded: defaults are stock (layout is the first escape hatch, a style the second; nothing is named "stock" unless it is); generators emit data, not code; contract stories live in `<component>.contract.c` (ast-grep rules); no tests for the stories preview or other tooling. Follow-ups: code-emitting generators (see the survey above), the SDK constant version check, and the flaky assembly test (with the keeper).
- DIGIKIT menu redesign, in four steps: (1) audit `runtime/apps/digikit-menu` (read-only, may start earlier): every screen, row type, value and action, how each is drawn today (stock menus or our drawing) and the key behaviour; (2) map each part to the pieces here (list styles compact and settings, title, hint strip, scrollbar, parameter rows, choice icons, indicators, stock dialogs, interaction behaviours), noting where stock's look is kept and where we break out; (3) design it with Em as screen stories in the catalogue, built only from components, layout and styles, iterated side by side with stock until approved; (4) apply it to the menu so it draws through the same components, with device tests that compare against the approved stories. Depends on this rework, the interaction layer's list and dialog behaviours (section 15) and screen stories (the demo fixtures). The build plan of step 4 is [digikit-menu](../plans/digikit-menu.md).
  - Requirements: the LEFT arrow opens a stock-style left panel with FILTER > TYPE; tags follow later through the tags service ([module tags](../plans/module-tags.md)).
  - Requirements: ABOUT shows the digikit logo on the left (Em 2026-12-17). The logo is the glyph `brand/logo` (32x32, from `packages/workbench-core/ui/brand/digikit.svg`: chip, pins, the dK monogram); `brand/logo-medium` (27x27) sits centred in the DIGIKIT root's left pane under the title (digikit's choice, overriding the pane's stock icon slot at the foot), and `brand/logo-small` (15x15) shows the stock slot.
  - Requirements, Em's answers (2026-12-17): (1) the MODULES list shows only modules; a service is a dependency, not a row, and a module with unmet service needs is hidden, so SERVICE leaves the filter; (2) the kind shows as a short text tag at the right of the row, `SYN` (machine), `FX`, `TOOL`, `LFO` (lfo-shape), not an icon; the tag is always whole and its column is fixed (the widest tag, `dk_layout_widest_text`, with a 6 pixel gap after the name), the module name gets the rest, cut by whole characters when it does not fit, and the selected row scrolls its cut name with the scrolling-text component (by the rule read from the stock code only the selected row scrolls; not yet seen on screen, finding 209 stays [D]/[O]); the row is a `column_row` over the `row_columns` layout (the row-columns rule below), and the tag strings are one table in the story data; (2b) SORT has three keys, NAME, KIND and LOADED (Em, 2026-12-17); size is not shown in the list (it is on the INFO page), so the right column is always the kind tag; (3) the kinds are the module kinds under `modules/`: machine, fx, tool, lfo-shape; (4) the filter is a multi-select check list (stock tag filter) and the filter bar stays at the bottom of the list; (5) the filter bar's overflow scrolls as stock does; the scrolling-text component is in lane `ds-scroll-text`.
  - MODULES layout (Em, 2026-12-17; stories `menu-proposed-*`): the stock preset browser's layout (finding 210, `dk_browser_list`), checks and a tag in the compact rows. The tall block of the cursor module mirrors the compact rows' columns (Em, 2026-12-17): its status in words at the top left, as the row's check (LOADED; WILL LOAD or WILL UNLOAD when a change is pending; NEEDS UPDATE; TOO BIG; blank for a module that is not loaded and has nothing pending, as an unticked row has no tick), its kind in words at the top right, as the row's tag (MACHINE, FX, TOOL, LFO SHAPE). Each side keeps one meaning from row to block, and the kind on the right matches stock's category on the right and its name in the large font, scrolling when it does not fit (digikit's choice; the stock cuts it). Each compact row is the check mark, the name (flex, cut) and the short kind tag at the right, as `column_row`; no bank or slot, and no size (INFO only). SORT keys NAME, KIND, LOADED; the filter bar stays at the foot, and the list's box ends above it, so the browser's own bottom rule cuts the lowest row there and none lies under the bar. The kind words, tags and status words are data tables in `menu_proposed.c`. The browser's scroll bar is drawn whenever the list has an item, the thumb as tall as the strip when the list fits (`when_fits`, measured for five items; the thumb of a longer list stays open in finding 210).
  - Row-columns rule (Em, 2026-12-17): a list row with several texts is tabulated, never a special row per list. The layout `dk_layout_row_columns` (`sdk/include/dk/ui/layout/row_columns.h`) gives one box per column from the row box and a spec per column: a fixed width (a column that fits its texts is the widest of them, `dk_layout_widest_text`, measured once per list so the columns align over the rows) or flex (the first flex column takes the rest), and a gap after. When the row is too narrow the flex column is the one cut, to 0, so the fixed columns stay whole. The component `dk_column_row` (`sdk/include/dk/ui/components/column_row.h`) draws one row in those boxes, each text left or right in its box, the flex text cut by whole characters, or scrolled by `dk_scroll_text` when its row is selected (one scroll state per selected row, advanced by `dk_column_row_advance`). Users: the MODULES rows (check, name flex, kind tag), the INFO page (label fit, value flex), the preset browser's compact rows and its tall item's top line, list rows with a right-aligned value, side-panel rows.
  - Audit findings (step 1): every screen is a stock text page or list filled with rows, all in one 1910-line file; the menu wrapper passes `has_left = 0`; a module's "kind" is inferred, not a header field; services are not listed; Update Card Modules is a desktop action.
  - 11 design questions are for Em at step 3, the design in stories.
- Callback types live in the runtime's shared `sdk/decl/imports/handles.toml`. The surface check reads only their typedef names, so a changed argument list is versioned by the provider of the import that takes the callback (step 1: machines 0.12.0 for the page draw callback; step 3: machines 0.13.0 for `page_input_fn`, and `ui_view_input_fn` was new with the import `dk_ui_view_set_input`, runtime 0.18.1; that import is gone since 0.20.0, the desc's `input` replaces it). Em (2026-12-14) defers the sequencer pass struct (`pass<<4|track` packed in one int) until callback types are owned by their providers; then such a change breaks only its own surface.

## 11. Knob drawing per service (agreed 2026-12-10)

Services depend only on the platform layer, never on another service. #1020 broke this: the stock cell paint draws the knob of machine and FX pages through one call site, and one hook per firmware site is allowed, so the hook went to machines. That dependency has since been removed.

The knob call is a virtual call, `ParameterSet` slot 24 (+0x60). Each `ParameterSet` class (base, Sound, Fx, Trig, Midi; ST also TrigMod) has its own vtable entry for it, all pointing at one stock function (DT2 `0x4003a768`, DN2 `0x40036560`, ST `0x40011e74`). The object, and so the class, is chosen by the code's descriptor row, not by the page: FX codes reach the one FX set, machine codes the per-track Sound sets (which also back the Amp, Filter and LFO pages). The method receives the code, the bitmap and the cell position. DN2's multi-source page calls the same slot. **[D]**, one read open: the owner type of the FX template codes (`0x4020f59c + code*0x3c` on DT2), which decides that module FX codes reach the Fx class.

| Concern | Owner |
| --- | --- |
| Glyph pixels | Each content module, compiled in (only the glyphs it uses). No glyph service; a set swap rebuilds the modules. |
| Which glyph a param shows | The content module: a call today, a packed record in phase 2. |
| Knob drawing of machine params | machines: a 4-byte data patch (`[[patch]]`, stock bytes checked, restored at stop) of the Sound class's slot-24 word with its own method, and its own code -> glyph table. |
| Knob drawing of FX params | fx: the same patch of the Fx class's slot-24 word, and its own table. |
| A code a service does not own | The method tail-jumps to the stock function. |
| Drawing (frame choice, blit) | One shared crate, compiled into both services; the canvas `glyph` call after phase 3. |

Built: the port anchor rule `cf_vtable_word` (the address of a class's slot-24 word, vtable + 0x68: DT2 Sound `0x401f2ec8`, Fx `0x401f2f50`; DN2 Sound `0x401dbc6c`, Fx `0x401dbcf4`; ST Sound `0x401c3dac`); a `[[patch]]` of 4 bytes per service and device; fx's own table; `dk_machine_glyph_set` and fx's `requires` on machines removed; the drawing in `dkrt-svc-bitmap`. No resident change.

**SDK reuse.** A module author uses one set of calls whatever draws: `dk_machine_param_set_glyph` / `dk_fx_param_set_glyph` and the generated `dk_glyphs.h`. The knob drawing of the services and a module's own canvas page (`native_page`) draw through one glyph path: the shared crate now, the canvas `glyph` call after phase 3, so a glyph looks the same in a stock cell and on a custom page.

Rejected: a resident platform slot modelled on `core/input` (works on all three devices, about 300 bytes resident, but needs a rebuilt image and a reflash); the system package (it cannot install a firmware hook); a service drawing the whole stock page (possible without losing the stock look, by calling the firmware's text, blit, formatter and knob routines, but weeks per device and per page class: the long-term direction after phase 3, not this fix).

## 12. UI pattern (agreed 2026-12-14)

The SDK draws and takes input the way common UI toolkits do (Android `onDraw(Canvas)`, Qt `paintEvent` with `QPainter`, Cocoa `drawRect:` with `CGContext`, Flutter `paint(Canvas, Size)`): a generic surface and a generic event are handed to the module next to the caller's own state, and components are written once against the surface.

| Layer | What | Who provides it | Lifetime |
| --- | --- | --- | --- |
| Surface | `dk_canvas`: size, clip, text, fill, invert, frame, measure, text height, `blit`, `glyph`; every call takes the canvas as its first argument. One type for every screen, and for a box inside one (`dk_canvas_sub`). | The owner of the screen region: `runtime/platform/ui` for tool views, machines for its page area, any later service the same way | Borrowed for one call; never kept |
| Input | One `dk_input_event` (key or encoder, press or release, delta), replacing `dk_page_event`; a tool view takes it through the `input` of its view desc, a page through `input` (phase 3 step 3, built) | The same owner | Borrowed for one call |
| Owner context | The caller's own state, extended by its owner only: `dk_page_state` for machine pages (track, knob values, parameter snapshot, level), the view `arg` for tool views | The owning service or the platform | Borrowed for one call |
| Callbacks | `draw(void *arg, const dk_canvas *, const <owner state> *)`, `input(void *arg, const dk_input_event *, const <owner state> *)` (a tool view has no owner state: `input(arg, event)`, returning 1 for a used key); `arg` is the module's own pointer, given at registration | Module | |
| Drawn components (digikit style) | Plain functions over `dk_canvas` (no macros, no objects): title bar, selection row, hint strip, page dots, value bar, scrollbar, the knob, level and sample widgets, and the layout functions of section 6. No state of their own; the caller passes it | SDK | None to manage |
| Firmware components (interim bridges, section 1) | Wrappers over the firmware's own objects (finding 188): confirm, message, toast, choice, popup, progress, text window, list; each is replaced by its own component after an A/B | `runtime/platform/ui` | Owned by a view (section 7) |
| Text | The firmware font on the device (stock look). The digikit font (sdk/design: our own 1-bit shapes with the stock metrics, measured identical on two devices, matched by content on the third [O]) for the host reference canvas, the preview and goldens; its generated width table `dk/ui/metrics/font_metrics.h` is the one text measure (`dk_ui_px_of` reads it) | Firmware (device), SDK (host) | Static data |
| Glyphs | Assets compiled into the module; drawn by `dk_canvas.glyph`; the frame for a value from one C helper and the Rust `dkrt-svc-bitmap`, both checked against one golden table | Module (pixels), SDK (frame choice) | Static data |

Rules:

1. A generic resource is passed separately from the owner's context. Nothing generic is embedded in service data (the old machine page frame embedded a reduced canvas; removed in step 1).
2. Growth is versioned per surface by the provider's since floor on the import that hands the resource out; an older provider refuses the module at load (E_IMPORT). New structs get no version or size field for this; existing ones keep theirs.
3. One concept, one type: one canvas, one input event, one text measure (the canvas measure and `text_height_in`, and a no-canvas helper over the same font data in place of the hand-kept width table `dk_ui_px_of`).
4. Components draw only through `dk_canvas`, so a component works on every screen whoever provides it. A sub-canvas (a clipped box inside a canvas) lets a component draw in a region without knowing where it sits.
   - **Canvas calls take `self`.** Every `dk_canvas` call takes the canvas it is called on as its first argument (`c->text(c, x, y, s)`, `c->fill_rect(c, ...)`), as the calls of a C toolkit do. A provider embeds `dk_canvas` as the first member of its own struct and reaches its state by casting `self`; it keeps no static, so any number of canvases can exist and one can be built from another. The layout of `dk_canvas` is fixed (width, height, ten calls); a canvas is used where its provider made it and is never copied.
   - **A sub-canvas is a value.** `dk_canvas_sub(parent, x, y, w, h)` (`<dk/platform/sub_canvas.h>`, plain C, no state but the value) returns a `dk_sub_canvas` that lives on the caller's stack: a box with its own coordinates that translates and cuts to itself and calls its parent's calls with the parent as `self`. A box cuts a text by whole characters and, inside the screen, by whole lines: a text whose glyph box (`text_height_in` rows from its y) is not wholly inside the box is not drawn. The one exception is the screen bitmap's own edge (`dk_sub_text_rows_fit`): the firmware text call cuts rows only where the bitmap ends and has no rectangle clip, so a box whose bottom or top is the bitmap's (through every box on the way) lets a partial line through and the bitmap cuts it, as stock's lists are cut; the host reference canvas does the same. Boxes nest to any depth, and a component is handed `&box.canvas` like any canvas. Text is cut to whole characters; a box never cuts the rows of a line itself.
5. Lifetimes follow section 7. Nothing a module receives in a callback outlives the call. Firmware components are owned by their view and released with an explicit `dk_<component>_close`; there is no cleanup macro.
6. Destruction is tested: each wrapped firmware component has an assembly test that opens it, closes it, unloads the module and checks that the firmware destructor ran and the heap is back to its starting state.
7. File names: C header file names are lowercase with underscores (`title_bar.h`, `sub_canvas.h`), never hyphens; the stories check fails a hyphenated public header.

The digikit menu's screens are our own views, drawn over `dk_canvas`; a module's SETTINGS page is a firmware list (`dk_ui_menu_*`). The services' knob drawing draws inside the firmware's knob method, straight into the firmware bitmap (section 11), not through a canvas.

Testing follows the pattern: because components draw only through `dk_canvas`, a component's output is a pure function of its inputs. Stories (a component in a named state) render on the host reference canvas into exact 1-bit goldens per device, the preview shows them for review, and a few conformance stories prove on the emulator that the reference canvas lays out as the firmware does (section 8).

## 13. Machine pages owned by the machines service (phase 5)

Basis: a static firmware study of modulation on DT2 1.17, DN2 1.12 and Syntakt 1.42 ([finding 200](../findings/200-module-parameter-modulation.md)). A second agent checked against image bytes: [V] are the p-lock writer chain and setter bounds on all three devices, index = row+4 with slots 25..34 inside the bounds (a static fact), the LFO tick in vector 191 with its clamp and bound, the CC/NRPN lookups, the DT2 kit spare and the three fx kit hooks. End-to-end lockability, the LFO destination list and base restore, slides (absence by strings only) and the other spares are [D] or [O]; no device run backs any of it.

Corrections: Syntakt stores locks densely (no lanes, 0x48 words per step, track * 0x2447 bytes), not as 71 parameters; the DN2 CC/NRPN per-type branch is type <= 4, not < 7; there is no "SLEW" smoothing to cite.

**Direction.** The machines service is the template that maps a module (its parameters and its sound) into the firmware as a machine. Values stay in parameter rows (they are Sound-array slots; our rows take mirror indices 25..34 on DT2, so they sit inside every bound the firmware tests). The service owns what is generated from the module's parameter declarations: the pages (laid out on the parameter row and the knob-grid layout of section 6) and their input. A module then declares parameters and a sound, and writes no page code unless it wants a custom canvas page.

**What the study says per concern** (DT2 and DN2 share the mechanism; Syntakt differs in storage and CC tables):

| Concern | Level | Why |
| --- | --- | --- |
| Parameter locks | 1: nothing to hook, device proof first | The firmware writes locks by Sound-array index (15-bit raw values); our slots are inside the bound. Lockability follows the template row. A trig-held turn on a module knob, replay and save/reload were never tried. Own lock storage (level 3) is rejected: the lanes are a pattern-file format, and every pattern operation would need mirroring. |
| LFO destinations | 2: hooks | The LFO tick is generic over live indices; the work is making the destination list offer module knobs and checking the stored slot maps back on load. Own LFO: no (`services/lfo` already extends shapes). Syntakt separate. |
| MIDI CC and NRPN | 2: hooks | Incoming lookups are pure functions answered per type (and the owner mask passes through the template); outgoing is mostly row data. Syntakt has a different table and needs its own hook. |
| Slides | New feature | No stock slide mechanism exists on any device; interpolation would be ours and would compete with the LFO tick for the same live word. Deferred. |
| Storage | 1 to 2 | Module values ride in the existing sound slots; the fx-style kit-tail hooks serve only small per-module data (194 bytes per kit on DT2 [V]; DN2 and ST [O]). |

Risks to keep in view: the LFO tick and the MIDI task run in interrupt or task context where the park mechanism cannot protect hooks (tables are written lock-free and published last); mirror indices 25..34 are shared by all machine types, so a lock or LFO recorded for one machine meets a different parameter after a machine change (stock has the same property); the 80 shared lock lanes (DT2 and DN2) fill earlier on module-heavy tracks.

**Stock glyphs.** Where a generated page shows a stock knob or label, the service calls the firmware's own drawing at run time. Pixels of stock glyphs are never copied into the SDK or the repo.

**Alignment with the signal chain model** (`packages/chain`, `dkchain`, PR #1126): pages and parameters are keyed by chain node plus module; services are templates per node kind; placement goes through the dkchain planner; the device side is generated const tables (size to be measured).

**First work item.** The device proof of the study's six open questions: a trig-held turn on a module knob (lane, replay, save/reload, pattern copy); whether the LFO destination list offers module knobs and how the base is restored; whether a module knob emits CC or NRPN and whether incoming CC reaches a module type; where the RAM CC and NRPN maps are built and whether answering the lookup suffices; which sound slots persist and whether the kit spare bytes are free on DN2; the Syntakt lock-full paths, outgoing CC and kit tail.

## 14. SDK documentation

The public headers are the contract, and today they are documented by one-line prose. Plan (after milestones A, B and C; from now on every new public SDK symbol gets a Doxygen-style comment):

1. `sdk/decl` imports gain optional structured fields: `params = { name = "meaning, unit, range" }`, `returns`, `example`.
2. The header generator writes Doxygen comments (`/** brief`, `@param`, `@return`, `@since`, `@note` for context, requires and absent, `@code` for the example) in place of the one-line prose. Hand-written public headers (canvas, glyph, components, page, sample) follow the same style. A one-off pass fills params, returns and examples for every existing import (a worker drafts from the headers and findings; reviewed).
3. `packages/sdkdocs` (TypeScript): `web-tree-sitter` with `tree-sitter-c` reads all public headers, generated and hand-written; `comment-parser` reads the comment blocks. It needs no clang or Doxygen, so it runs in CI. Output: Markdown with frontmatter (one page per header or concept), `llms.txt` (index of the Markdown pages) and `llms-full.txt` (all docs in one file).
4. HTML lives inside the existing Astro and Solid site, with its layout and theme (`Base.astro`, `data-theme`, `data-palette`, the token files in `styles/themes/`), not in Starlight. The site reads the generated Markdown as a content collection through Astro's `glob()` loader pointed at the output (nothing generated is committed into `apps/web`). Route `/sdk/[...slug]` with an `SdkDoc` layout that wraps `Base.astro`; Solid islands for the story viewer (golden per device, device switch) and a copy button; `@astrojs/mdx` only if components inside pages are needed; Pagefind for static search. Component pages embed their story goldens. Package names and versions are verified against the Astro version in use when building.
5. A completeness check in the gate, in the same tool: every public symbol documented, every parameter documented with matching names, every non-void call documents its return; for imports it reads `sdk/decl`. `clang -Wdocumentation` stays a local second opinion.

## 15. Interaction layer

A behaviour (a menu list's cursor and scroll, a value row's step, a popup's choice) is a pure function paired with draw-only components: the caller owns the state struct, time arrives as tick events, and actions come out as values; the function draws nothing and calls nothing. It lives beside the tiers and is proven four ways:

1. Unit key-script tables are the contract: a list of (event, expected state and actions) rows per behaviour.
2. Interaction stories: one frame per step of a script, with goldens like the other stories.
3. A Behaviours row in `ui-demo` beside each stock equivalent, so the two can be compared by eye.
4. One conformance device test per behaviour compares traces with a stock menu at the gate. It is the BEHAVIOUR half of the A/B that retires the stock wrapper (section 1, tiers).

**Built** (pure Rust in `packages/dkcontrols`, branch feat/dkcontrols-behaviours; conventions from finding 202):

- `ControlEvent`: a key with the stock flag bits, or an encoder turn.
- `ListCursor`: stops at the ends; FUNC pages; plus or minus 1 and 8; YES and NO on tap; TRIG unhandled; the level encoder goes through the stock filter (finding 201) with a caller-supplied curve.
- `ScrollView`: a read-only page taller than the screen; UP and DOWN move the page from the first press, FUNC a screen, the knob by the list feel; stops at both ends (section 17).
- `DialogResult`: confirm and choice, in the stock callback order.
- `PagePeek`: a tap cycles when armed; the peek starts at the first repeat, at 200 ms; the release is swallowed.
- `TextField`: the stock character set, insert and delete, a random name from a seed, the picker.
- `SidePanel`: per view, left and right; NO goes back, then closes.

**Next:** the C hookup of `dkcontrols` (the `flags` word on `dk_input_event` is built, see "The event"); a `ui-demo` Behaviours row beside stock; key-script stories; one conformance device test per behaviour. This must land before C part 2's module migrations.

### Key and turn routing (Em's decision, 2026-12-16)

The rules follow stock defaults where that makes sense. A module departs from them only by declaring it on its view.

**Evidence.**

- Byte check by a second agent: DT2 decoded, DN2 and ST compared by shape. The stock menu key handler consumes only arrows, YES, NO, level push and encoder clicks; every other key goes to `View::vfunc_2`, which returns 0. The walker goes top-down and stops at the first non-zero return. Menus consume every turn. The global views act on the keys that are passed down: transport, track selection and the main screen.
- DN2 1.12 on the emulator, inside SETTINGS and inside PATTERN over SETTINGS: PLAY and STOP work and the menu stays open; a parameter page key closes all stacked menus and changes the page in one press; TRK + TRIG selects a track with the TRK overlay above the menu; FUNC alone shows the FUNC overlay; NO closes the top menu only; plain TRIG reaches the hidden screens (its effect on step data or sound was not observed, the DSP was off).
- Stock dialog turns, one DN2 reading: ConfirmWindow and PopupWindow keep the encoder stub that returns 0 (turns pass); MessageWindow, LargeConfirmWindow, BlockerWindow and MultiChoiceWindow return 1 (turns consumed).
- Not run: DT2 and ST. PAGE, PTN and SONG are decided (DN2 1.12, emulator, a page that passes keys on): they pass; PTN and SONG open their screen above the page and NO returns to it, and PAGE (the pattern page key, not a parameter page key) reaches the firmware from an open full page with press and release. Findings 202 and 204.

**Order of handling, above every surface.**

1. Shortcut bindings first, except the chords the focused component uses. Planned mechanism; Em's direction, confirmed 2026-12-16 (on the condition that specificity stays easy to adjust). Em's words: "modules use shortcut service to define their shortcuts and the scope for the UI component type they use.. and the normal layering / stacking of rules applies". Scopes nest component, then page, then global, and the innermost open scope that uses a chord wins. A page has one focused component at a time: it may show several (a list and a search bar), but only the focused one takes navigation chords, and the page switches focus explicitly and declares it as its scope. Component navigation chords are fixed (ListCursor: FUNC + UP/DOWN; TextField: FUNC + YES and FUNC + NO; and so on). A module may scope its own shortcut to a component type it uses, for example its list, and the shortcuts manager shows conflicts. Mechanism: `dk_action_def` gains a `scope` field (null is global) in the shortcuts session's step 3; core/ui reports the scopes from the inside out (component, page, global); the shortcuts service's matcher reads them; dkcontrols exposes each behaviour's chords as const data, with a test per behaviour that walks the key space so the list cannot drift (the `CHORDS` consts, typed `Chord` in `packages/dkcontrols/src/chord.rs`; the lists are not repeated here). Design rule: the precedence order (focused component, then page, then global, and any exception) is one rule in one place, the shortcuts service's matcher, so changing the specificity later is a local edit; modules only declare scopes and components only declare chords as data, and neither encodes precedence. Owner: the shortcuts session, after the Rust view pool. Until then the shortcuts service sees a key before any view and claims matching chords (TRK + PAGE, mantra, wins over a page-key rule).
2. The top view, by its surface type (table).
3. Keys it does not consume continue down the stack to the stock global views, as in stock.

The core/ui view pool routes only digikit views (full pages and overlays opened with `dk_ui_view_open`). Stock dialogs and machine or FX parameter pages are firmware views, which the firmware routes; their rows describe stock behaviour.

| Surface | Turns | Keys it consumes | Keys it passes on | Enforced by | Status |
| --- | --- | --- | --- | --- | --- |
| Full page: list screen (tool views, DIGIKIT menu) | Every turn, used or not. The level encoder moves the selection (class E); encoders 1-8 adjust the selected row. | Arrows, YES, NO (closes the page unless the page uses it to step back), level push, encoder clicks, LEFT/RIGHT for side panels, and any key the page uses (it returns 1). | Transport, TRK + TRIG, FUNC and its combos, TEMPO, PTN, SONG, PRESET. Plain TRIG the page does not use stops at the page (decision (b), below). A parameter page key and SETTINGS close the page and pass on, with both press and release (also with FUNC held). | view pool | Built (the key default, `runtime/platform/ui/views/src/key_default.rs`; see "Built: key default" below). |
| Full page: parameter screen (digikit canvas pages) | Every turn, used or not. Encoders 1-8 turn parameters with the stock feel by role. | YES/NO where the page uses them, encoder clicks, any key the page uses. | Transport, TRK + TRIG, FUNC and its combos, TEMPO. Page keys: a tap cycles the page's own pages, a hold peeks (202). Unused plain TRIG stops at the page. | view pool (digikit pages); firmware (stock machine and FX pages) | Built, as above: every turn is taken; the same key default. |
| Display overlay (no input) | Passes all. | None. | All, to the page below. | view pool (`DK_UI_VIEW_OVERLAY`) | Exists. |
| Interactive overlay (side panel, value popup) | Passes turns unless it owns a value (as stock TEMPO does). | Its own navigation and YES/NO. | Everything else, to the page below. | view pool | Planned: not a view type yet (the side panel draws inside its page today). |
| Dialog (stock confirm, choice, message, progress; our own components later) | Per stock class: confirm and popup pass turns; message, large confirm, blocker and multi-choice consume them. | Modal: confirm and choice act on a YES/NO tap; FUNC goes to the view default (202); progress consumes every key. | TRIG only when the confirm's constructor flag allows it (stock). | firmware (stock dialogs) | Stock behaviour. Our own dialog components copy it when they replace the wrappers (the bridge rule, section 1). |
| Keys with no logical name | Not applicable | None | Pass, as stock does. | view pool | Built: the pool passes them on and never claims them. |

**Plain TRIG a page does not use: option (b), Em's decision, 2026-12-16.** A page that uses a trig consumes it, so it declares nothing. A full page stops plain trigs it does not use, so no hidden step or sound changes; TRK + TRIG and transport pass on. The TRK overlay above the page is expected to handle TRK + TRIG, to be proven on one of our pages. The other options (pass as stock, or depend on the page kind) were rejected: the first brings back the hidden-change problem, the second needs two rules.

**Overrides (not built until the first real use).** A module departs from its surface's defaults only by declaring on its view the keys and turns it takes over (for example a future performance mode). A takeover lasts while that view is open; the defaults return on close, unload or fault. One way out always works. Its key stays open until the first takeover mode, when it is chosen after checking what stock leaves unused; the rule itself is kept. Plain NO cannot be it, because every stock menu consumes it. One place in the view pool (Rust) decides the default, so an override has one place to plug in.

**The event.** Built (feat/view-pool-rust). `dk_input_event` carries what the firmware knows, passed on and timed by nothing of ours: `kind` (key or encoder); `control`, the logical key or the encoder (0 to 7 for A to H, `DK_INPUT_ENCODER_LEVEL` = 8 for the level encoder, the firmware's encoder 9 counted from 1; `mv_encoder` passes id minus 1 and the pool takes any number, so it reaches a full-screen view, proven by the ui-views device test on DN2); `flags`, the firmware's own bits of its key event, named `DK_INPUT_FLAG_*` in `<dk/platform/input_event.h>`: down 1, FUNC 2, double 4, repeat 8, tap 16, hold 32, long hold 64 (finding 202 section 1; a tap is the release of the last pressed key whatever the hold time), every other bit cleared; `delta`; and `coarse`, the single pushed/coarse state (finding 201). `pressed` is gone, a clean break while there are few users (down is the DOWN bit). The release the pool makes up when a view closes with a key down has no bit at all, so it is never a tap. An encoder event has the FUNC bit while FUNC is held and no other, on every page (view pool and machines canvas pages): the firmware's encoder event holds the id (+0xc), the count (+0x10) and the pushed byte (+0x14) and no flags, so both ask core/input's key capture (`input_keys_info`), and a missing or old table is logged once (`KEY_CAPTURE_ABSENT`) and reads as not held. A key that the default stops (below) reaches the module as the press only: its repeats and release are consumed for nobody, so a module sees the release only of a key it took. The bits, the kinds, the level encoder's control and the pool size are declared once, in `[input]` of `sdk/decl/keys.toml`; `patchkit gen` writes `<dk/input/gen/input_consts.h>` and `dkrt_sdk::input`, and the C headers, `dkrt-input-keys`, `dkrt-ui-views`, the machines service and `dkcontrols::EventFlags` read the generated names, so no test compares copies. The Rust type (repr(C)) owns the layout, and a size and offset test checks the SDK header (the memory both sides read). The `key(arg, key, flags)` callback gets the raw word with the same bits.

**Built: key default** (feat/view-pool-rust). The pool decides every key a full-screen view's module does not use in one function, `key_default` (`runtime/platform/ui/views/src/key_default.rs`), by logical key:

| Default | Keys |
| --- | --- |
| Stop (taken, claimed for nobody: the module hears the press only; repeats and release are consumed) | TRIG1 to TRIG16, UP, DOWN, LEFT, RIGHT, YES, the encoder pushes (ENC1 to ENC8), LEVEL_PUSH |
| Close and stop (Em, 2026-12-18: the close is asked at once, then as Stop; nothing below hears NO, which would close a stock menu under the page too; a page that uses NO, for example to step back one level, keeps it) | NO |
| Close and pass (the close is asked at once, the key is not claimed, so the stock screen gets press and release) | the `page` key group (PAGE_TRIG, SRC, FLTR, AMP, FX, MOD) and SETTINGS; with FUNC held as well |
| Pass | every other key (TRK, FUNC, PLAY, STOP, RECORD, PTN, SONG, PAGE, KEYBOARD, PRESET, TEMPO) and a key with no logical name |

A key the module uses (`key` or `input` returns nonzero) is the module's, as before, and so is a press whose callback queued an action: claimed means consumed. A closing view (still on the stack until the firmware's sweep) does not call the module and applies the key default as a view without `key` does, so PLAY pressed right after a page key that closed the page reaches the firmware and a TRIG is still stopped; close-and-pass and close-and-stop do not ask for a close again. With two full-screen pages open a page key closes both (the press stays unclaimed, so the walker offers it to the next view), which matches stock, where a page key closes every stacked menu. FUNC + NO behaves as NO. Releases and repeats go to the receiver of the press. Every turn is taken, with or without `input`. The DN2 emulator facts behind it: TRK and FUNC bring a stock view above the page that takes TRK + TRIG and FUNC + TRIG before the page sees the trig; a parameter page key changes the stock page and closes the stock menus while our page stays on top, so the page closes with it; SETTINGS does the same to an open SETTINGS menu; UP and DOWN move the cursor of a hidden menu, so they stop; PTN, SONG, PRESET and TEMPO open above the page. Mantra and project-manager have no `input` (the defaults do it all); track-manager returns 1 only for the keys it uses.

**Built: the view desc** (feat/view-pool-rust, runtime 0.20.0). `dk_ui_view_desc` is `size`, `id`, `flags`, `draw`, `input`, `closed`, `arg`, `tick`, `tick_ms`; `.key` and `dk_ui_view_set_input` are gone, so input reaches a page one way. A module cannot forget what the page owes the system: opening the `id` of a page the module has open gives that page (a closing one does not count; no `id` is refused), `dk_ui_view_toggle` closes it or opens it (mantra's TRK + PAGE), the canvas of a full-screen page is cleared before `draw` once in `module_views.c` (an overlay's is not), the page's own timer (`tick`, `tick_ms`; none of the four shared `dk_ui_tick` timers) runs through the pool's poll while the page is open, as its owner, and stops on close and unload, and a `size` other than the version 1 desc this runtime knows is refused and logged (DK_E_CONTRACT). A page need not keep a handle for any of this.

**Planned implementation.** Owned by the shortcuts and key-handling session: the `flags` word and the override mechanism above (a view declares the keys and turns it takes over; the key default is the one function an override plugs into).

## 16. Focus (Em's decision, 2026-12-18)

The focus chain of one view, the standard focus-manager (responder-chain) pattern. It sits under section 15: that section says what each surface does with a key it is offered; this one says who inside a view is offered it first. Branch feat/dk-focus; the Rust owner is `Focus` in `packages/dkcontrols`; the C glue is built for the parameter page component: `sdk/include/dk/ui/controls/focus.h` declares it, the `dkrt-focus` crate (`runtime/core/focus`) is the glue and the system package serves it as the `dk_focus_*` imports.

**Vocabulary.**

- **View**: one page or overlay of the view pool (`dk_ui_view_open`), the unit that has a focus chain.
- **Component**: one interactive element of a view, one of the dkcontrols behaviours (`ListCursor`, `DialogResult`, `TextField`, `SidePanel`, `TrackToggle`, `CellPage`) as a `Component` variant. A view declares its components by adding them.
- **Focus**: which one component of a view is offered input first. One component at a time; the first added has it; the module moves it (`set`, `focus_next`, `focus_previous`).
- **Chord**: one key combination a component acts on (`Chord`, the `CHORDS` of its behaviour; a test per behaviour walks the key space so the list cannot drift).
- **Scope**: only the shortcuts' word (section 15, "Order of handling"): focused component, then view, then global. This section does not use it for anything else.

**Routing order** of every key and encoder event of a view, stopping at the first that takes it:

1. The focused component's behaviour (`Focus::route`): it answers handled (with its action) or unhandled. Nothing focused is unhandled.
2. The module's own handler (its `input` callback, after `route` returned unhandled).
3. The view pool's stock defaults for the surface (section 15, key and turn routing table).

The module never returns a key result for a component: handled keys never reach the pool, and what the component leaves goes down the chain. The module reads the returned action (`HandledBy(id, action)`) and acts on it.

**Ownership.**

| Piece | Owner |
| --- | --- |
| View pool, the stock defaults, the scope seam and the matcher's precedence | shortcuts session |
| `Focus`, the behaviours, `CHORDS`, the contract tests | design system |
| Values the behaviours act on (a cell's value, a list's rows, the text kept by the module) | the module (the behaviour proposes, the module writes, and may refuse) |

The code lives in the system package by default (flashed only if it must work without the card).

**How a module uses it.**

1. `init`: `Focus::new(sink)` (C: `dk_focus_init(focus, view)`); a view with one component takes two lines: `Focus::single(Component::Cells(CellPage::new()), sink)` and the route call below.
2. Add components (`add`, `add_text`, `add_cells`: a cells component is declared with its cells, whose ranges are checked then, `FocusError::BadCell`). Capacity is a const generic, 4 places and one text field by default; a fifth fails with `FocusError::Full`, in C a fault.
3. Set the focus when the view changes it (`set`, `focus_next`, `focus_previous`; wrapping).
4. In the view's input callback: `focus.route(now, event, seed, cells)`. `HandledBy(id, action)`: act on `action`; `Unhandled`: the module's own handling, and return 0 for what it does not use so the pool continues.
5. Time is an argument, never a tick to remember: `route` and the draw verbs take the block clock reading (`dk_time_blocks`, 1500 a second) and each knob motion settles itself from the difference of two readings (a settle period is 150 blocks, the stock 100 ms of finding 201). In C the glue reads the clock inside `dk_focus_route` and `dk_focus_peeked_cell`, so a module passes and sees no time, and there is no tick to forget. No view `tick` is needed for the end of a peek: the view pool redraws every open view once per UI pass (`ViewPool::poll`), and `draw` calls `dk_focus_peeked_cell`, which reads the clock.

### The seam to core/ui

The pool must decide a key on its press alone, so the focus tells the pool its state and the pool never asks back (push, not pull). The contract has one source in the code, and this section does not restate it:

- the chords, key groups, and the press/release rule (the pool decides on the press; the release goes to the component that took it): the doc comment of [`Chord`](../../packages/dkcontrols/src/chord.rs) and the route rule of `Focus::route`, with the press and release wording of section 15 ("Key and turn routing") as it stands;
- the push (init and every focus change), the modal flag and the effect that makes it testable: [`ChordSink`](../../packages/dkcontrols/src/chord_sink.rs) and [`focus.h`](../../sdk/include/dk/ui/controls/focus.h) (`dk_ui_view_set_chords`, a core/ui call declared in `<dk/platform/ui.h>` since runtime 0.20.1; the shortcuts service reads the list at a press, `docs/plans/shortcuts.md` 8.6a);
- the release the pool synthesizes when a page closes with a key held (no TAP bit, so no component treats it as a tap): `focus.h` and the walker test of each behaviour.

What is decided here: the focus supplies only the innermost scope (the matcher keeps the one precedence rule of section 15), and `CellPage::with_page_keys(own)` names its one page key exactly. **Size:** one fact, `FOCUS_WORDS` in `focus.rs` (133 words, 532 bytes on a 32-bit target; four places and one text field, a text field lives beside the places). The C header takes it from a generated include, and the `lint` gate (the `focus-words` target) builds the crate for wasm32, where a compile-time assert checks it against the real layout (`tools/nx/check-focus-words.mjs`). The C state adds the view it pushes to (540 bytes on ColdFire).

The `flags` word of `dk_input_event` is built (#1336); the glue maps it and the logical key to a `ControlEvent` (`Control::from_key`, `from_encoder`). `delta` is in encoder counts; `<dk/platform/input_event.h>` says so once.

**Built (dk_focus glue).** Imports `dk_focus_init_sized` (the header's `dk_focus_init` passes `sizeof (dk_focus)`; a struct smaller than the runtime's state is refused before a write), `dk_focus_add_cells`, `dk_focus_route`, `dk_focus_peeked_cell`, `dk_focus_cells_page` (`since` 0.20.3, `sdk/decl/imports/runtime.toml`); the other components follow with their own `dk_focus_add_*`. A refused call (null, a state `dk_focus_init` did not write, a sources bundle that is null or too small, a source the focused component needs that is missing, a cell that cannot be read or whose range cannot fit its feel) is a warning event of the module and changes nothing. The feel of a stock role comes from the one feel table, now `dkcontrols::feel` (the machine rows use it too). First user: `tests/fixtures/modules/focus-page`.

**Immediate mode.** `dk_focus` keeps only its own state (the focus, the cursors, the held keys) and the view; it stores no pointer to module memory. What the module owns comes on every call: `dk_focus_route(focus, event, &sources, out)` takes a `dk_focus_sources` (size first, one constructor `dk_focus_sources_make`, written like the other size-first structs). A source the focused kind needs and the bundle lacks is the loud refusal; a `size` below the first version is refused before any field is read; a field a later header appends reads as absent for an older module. The struct costs `dk_focus` nothing and a new kind of component adds a field, not a parameter.

**Chords are connected.** Every change of the focused component (`dk_focus_init`: the empty list; the first component added; `set`, `focus_next`, `focus_previous` of the Rust owner) pushes that component's chords and `modal` (a dialog) to the view pool: the `ChordPush` sink of `runtime/core/focus` calls `dk_ui_view_set_chords` through the glue's `Host`. The dkcontrols `Chord` has the layout of `dk_chord` (five words, `#[repr(C)]`), so each `CHORDS` list is the very static table the pool keeps by pointer: no conversion, no registry, no copy in the module. A list is const-asserted at most `MAX_CHORDS` (64, the one constant of `dkrt-sdk` that core/ui also reads). A push the pool refuses (the view is not open) is logged as `dk_focus chords` and changes nothing else. While a component has the focus a shortcut does not fire on a key it acts on, and none fires under a modal one.

**The list component (PR B, runtime 0.20.4).** `Focus::route` reads a `Sources` bundle of dkcontrols (cells, rows) instead of one argument per kind. A list reads `Rows` (`count`, `selectable`) on every event, so the owner changes its rows without telling the cursor; `ListCursor::set_visible` is the page the draw reports. C: `dk_focus_add_list` (one list to a view, a second is refused and logged), `dk_focus_list_selected` and `dk_focus_list_select` (they take the rows, so the cursor is settled against what the module shows now), `dk_focus_list_draw` (reads the focus's cursor; returns the rows its box holds and tells the focus; the advance of the scrolling name for a focus list waits for its first module user), and the actions `DK_FOCUS_LIST_{MOVED,PICKED,BACK,CONSUMED}`. `dk_browser_view` is size first (`dk_browser_view_make`) and gives its rows as an array or as a row function (`item`, `arg`, `count`): with a row function the draw asks only for the rows it shows, twice (the column widths, then the drawing), so a module builds a few rows a frame and keeps one text buffer; the focus asks a row only to learn whether the cursor may rest on it. Panels and the INFO page are components of the same `Focus` (`SidePanel`, `ScrollView`): the DIGIKIT menu's `Browser` holds one `Focus` of four components (list, left panel, right panel, INFO) and moves the focus between them, so which screen is open is which component has it and its chords go to the view pool on every move. C verbs for the panel and the scroll view wait for the first module that needs one.

**Growth of the structs that cross into the package.** A state struct that the module owns and the package writes (`dk_focus`, `dk_chooser_view`) can grow only with a MINOR of the runtime: a module of an older PATCH loads on a newer runtime of the same MINOR, whatever the `since` of its imports, so its struct would be too small. The size check at init or attach (which logs both sizes) is the net under that rule, not the mechanism. A struct that the package only reads (`dk_browser_view`, the rows, the events, the lines, the styles) can grow with a PATCH: its first member is its size, and the package refuses a size below a fixed first version and reads a later field only when the size holds it. No loader check is added for this.

### The parameter page component (`CellPage`)

First user: mantra's knob page. Contract; the tests that prove each item are in [`cell_page/tests.rs`](../../packages/dkcontrols/src/cell_page/tests.rs):

1. **Encoders to cells.** A to D turn cells 0 to 3 of the shown page; E to H and an encoder with no cell are consumed. The cells are read per event through the `Cells` view (count, and per cell kind, value and curve); nothing is copied, so the count and kinds may change while the page is open.
2. **Values.** A number `min ..= max` (read per event, so `max` may change per frame) or a choice of 2 to 16 labels. The caller owns the value: the action is `Changed { cell, value }`, the module writes it and may refuse; the next event starts from what the view then shows.
3. **Feel.** The caller supplies each cell's `TurnCurve` (stock feel by role, finding 201, resolved by the module's role as `machines` does). The existing model gives one step per detent for a curve with no velocity gain (`accel` 0) and one count a step, and a stepper for a curve of several counts a step; coarse when pushed. The stock roles (`encoder`, `fader`, `pan`, `onoff`, `play`, `tune`, `slot`) have no small-integer role and no multi-detent choice role, there are three digikit defaults, `TurnCurve::detent()` (1 count a step, 4 pushed, no ratchet, no lockout), `TurnCurve::choice(counts)` (the same step pushed or not) and `TurnCurve::switch()` (`choice(1)`: one detent right is on, one left is off). The digikit feels have no dead zone at rest (the stock bucket swallows about 8 counts of a resting knob, which reads as a dead knob on a small range or a switch); the stock roles keep it. **Units, one rule:** the unit of a cell's range, value and step follows its feel (`TurnCurve::unit()`): stock roles are module words (the knob unit times 256), the digikit feels plain integers; the module never declares units apart from the feel, so the two cannot be mixed, and the value is a whole `i32` end to end. The rule is enforced, not only stated: a cell whose range (above 0) is smaller than one step of its feel (`ValueUnit::step`: 256 for a stock role, 1 for a digikit feel) is refused when the cells are declared (`Focus::add_cells`, `FocusError::BadCell(index)`), and with `CellAction::BadRange` before any step is taken when its range changed since (a 0 to 15 range on a stock role would jump to its end on the first detent), and the C glue faults on it. A *choice* cell is checked the same way: give it an integer feel. The feel is read per event, so a range that changes (a density of 16 or 128 with the track length) picks `detent` or a role in the module's `cell` callback; the component keeps no state for it (a rule inside the component would only duplicate the module's own range). **[O]**: whether the stock choice rows step every 3 detents (class D) is not checked here, and the three defaults need to enter the device role table before a device proves the feel.
4. **Value peek.** (Built: the view pool redraws every open view once per UI pass and the C glue's `dk_focus_peeked_cell` reads the clock, so the end of a peek shows without an event.) The cell turned last shows its value instead of its label. The behaviour owns when it ends: the cell's knob motion counts the settle periods of the block clock readings it is given, and the peek ends when its turning-ended countdown ends (`CellPage::peeked(now, count)`) (`VALUE_PEEK_MS`, 4 s: the countdown of finding 201, a digikit default; the stock peek time is **[O]**). A turn of another cell moves the peek; a page change ends it; a turn of no counts starts none.
5. **Pages.** More cells than fit make pages of four, moved with LEFT and RIGHT (not the PAGE key); at the ends they are consumed; with one page they are unhandled (the module's). A handled press takes its release too (press and release travel together). Fewer cells pull the page back, and end a peek of a cell that is gone: `CellPage::page(count)` and `peeked(count)` (C: `dk_focus_cells_page`, `dk_focus_peeked_cell`) take the cells there are now, so a draw after a track change with no event through the page never shows a page or cell that is gone.
6. **PAGE** is unhandled by the component. Requirement for the shortcuts session (section 15, the open "PAGE, PTN and SONG" item): the view pool must pass PAGE (press and release) to the firmware from a page with this component.
7. **Parameter page keys** (key group `page`) are an explicit option: `CellPage::new()` leaves them unhandled, so the pool closes the page and passes the key on (mantra's choice); `CellPage::with_page_keys(own)` (`None` unless `own` is a page key, 0 to 5) handles its own key as `PagePeek` does (a tap cycles, the hold peeks, finding 202) and the other page keys stay unhandled.
8. **YES and NO** are unhandled (the module's).
9. **Setup** is two lines (`Focus::single(Component::Cells(CellPage::new()))`, then `route` in the input callback). The focus tests are in [`focus/tests.rs`](../../packages/dkcontrols/src/focus/tests.rs).

### Where component code lives (Em, 2026-12-18, option c)

Constants, metrics and small pure layout helpers stay inline in the SDK headers. Anything that draws a component or holds behaviour (the parameter page, the browser list with its selection block, row columns, scroll text, the track grid, later the waveform, and the dkcontrols behaviours behind `dk_focus`) lives once in the system package and is called through SDK imports with the same function names:

- The headers keep the style, the metrics, the docs and the declaration (`sdk/decl`). Host stories compile the same `.c`, so the goldens stay identical.
- A style struct that crosses the boundary starts with its `size`, read once per draw call: the package takes the fields beyond a smaller `size` from the stock style, and refuses a `size` below the first version's. A style that grows adds fields at the end and must raise the `since` of every import that reads it, so an older runtime refuses the newer module at load; a module that calls a moved component gains a runtime version floor. No `version` field: `size` carries the growth.
- A layer rule forbids flashed code from including a moved component, so safe mode and a core-only boot do not depend on the package.
- The canvas boxes (`dk_canvas_sub`, `dk_canvas_sub_counted`, basics layer, <dk/platform/sub_canvas.h>) are served from the ui-components part by choice: one copy of the box calls for the whole package, and nothing flashed uses them. The header stays in the basics layer and includes no component; the two functions behind it (`dk_canvas_sub_into`, `dk_canvas_sub_counted_into`) are imports since runtime 0.20.4. A module that calls `dk_canvas_sub` needs runtime 0.20.4 or newer and the package.
- Rollout: step 1 is the parameter page (proves the pattern; `dk_focus_add_cells`, `dk_focus_route` and the page's draw are package-side imports from the start); step 2 is the rest.
- Proof is host-first (pixel-identical stories, the canvas contract, import checks, the layer rule), then device runs picked from the coverage map: the design-stories viewers on DT2, DN2 and Syntakt, the tests that ran the moved code, and a boot check.

**Step 1 done: the parameter page.** The draws of `param_page.h` and `param_row.h` (`dk_param_page_draw`, `dk_param_row_draw`, `dk_param_cell_draw`, `dk_param_cell_draw_picture`, `dk_param_text`) are C files of the package part `runtime/apps/ui-components` (`src/param_row.c`, `src/param_page.c`); the package's import table serves them under the same names (declared in `sdk/decl/imports/runtime.toml`, `kind = "helper"`: the typed prototype is in the header, like the stock `dk_ui_*` calls). The headers keep the style structs, the cell, the metrics, the `*_stock()` and `dk_param_cell_make` constructors. The style structs (`dk_param_row_style`, `dk_param_page_style`) start with `size`, written by `_stock()` and read once per draw call (the growth rule above); a style below the first version's size is refused loudly (a warning event on the device, an abort in a hosted build) and nothing is drawn. A module that calls a moved draw gets the `since` of its import in its header word, so an older runtime refuses it at load (`E_CONTRACT`). The host stories (`packages/dkstories/build.rs`) and the host tests compile the same `.c` files, so the goldens did not change. Flashed code cannot include a component: rule `flashed-components` of `check:layers`.

Not done in this step: the other components, and the dkcontrols behaviours. `sdk/include/dk/ui/controls/focus.h` is written as imports (no behaviour in the header).

**Out of scope now.** Nested focus (a component inside a component), mouse and touch, a focus ring drawn by the system (the module draws focus state itself), and several components handling events at once: only the focused one is offered an event, so a page that wants a cells component and, say, a list live together moves the focus between them.

**Open questions.** For the shortcuts session: the pool's treatment of PAGE (item 6) and the `flags` word. For mantra: whether a page with cells and a list wants focus moved by a key (which?) or a fixed pair; the role names for the two new feels.

## 17. Component catalogue (Em, 2026-12-22; audited the same day)

Screens are built from a catalogue of components, one per role, following the convention every toolkit uses (Android, iOS, GTK). Each component's behaviour is defined once, in `packages/dkcontrols`, and its key-script stories are its contract (section 15). **A screen is built only from catalogue components and never from another component's internals** (a scroll view is not a list cursor with the count turned around; a panel is not a list with a flag). Reviewers check this rule. Only the MODULES browser (`runtime/core/menu-list`) uses `dkcontrols` in production today; the other screens are firmware menus and dialogs through `runtime/platform/ui`, or hand-drawn views.

### Behaviour components (`packages/dkcontrols`)

| Component | Use it when | Keys and knob | Ends | Owner | Used by |
| --- | --- | --- | --- | --- | --- |
| **List** (`ListCursor`) | the user picks one of many rows | UP and DOWN move the cursor a row, FUNC a screen; level encoder by the stock list feel; YES or level push picks; NO closes; LEFT and RIGHT adjust the row (a list of rows reports them; the screen's owner decides). The window follows the cursor and moves only when the cursor leaves it. The rows are the owner's, read on every event (`Rows`) | stops at both ends | `list_cursor/` | menu-list (list, panel rows), modules through `dk_focus_add_list` |
| **Cursor-pinned list** | the MODULES browser's list, as the stock browser draws it: the cursor stays at one row of the screen and the rows move under it. It is the list above, drawn by `dk_browser_list_draw`; the window follows the cursor, which is pinned | as the list; header rows (a module's name over its actions) are never selected: `Rows::selectable` is the one definition, the draw reads the same `header` field | stops at both ends | `list_cursor/` through `Focus`; the draw reports the rows its box holds (`set_visible`), so a FUNC move steps by what the screen shows | the MODULES browser (menu-list `Browser`); modules through `dk_focus_add_list` |
| **Scroll view** (`ScrollView`) | the user reads content taller than the screen; nothing to pick | UP and DOWN move the page a row from the first press, FUNC a screen; level encoder by the list feel; NO closes. No cursor, no dead zone | stops at both ends; content that fits never moves | `scroll_view/`; the fit comes from the view's layout on every draw | INFO page (menu-list) |
| **Side panel** (`SidePanel`, one per side) | a short set of actions sits beside a list (LOAD, INFO; SORT, FILTER) | the list reports LEFT or RIGHT and the screen's owner gives the panel the focus; in the panel UP, DOWN, the level encoder and YES are its row cursor, the arrow back to the list and NO leave, the other arrow does nothing. Which panel is open is which component has the focus | stops at both ends | `side_panel/` (the owner says how many rows: `show`; the draw says how many fit) | MODULES browser |
| **Dialog** (`DialogResult`) | a decision or notice blocks the screen | confirm: YES and NO; choice: arrows and YES | a choice stops at its ends | `dialog_result/` | none yet (unit tests only) |
| **Text entry** (`TextField`) | the user types a name | level encoder picks the character, arrows move the caret | stops | `text_field/` (`char_set.rs`) | none yet (stories and tests only) |
| **Parameter page** (`CellPage`, `Cells`) | a grid of values the knobs turn | each encoder turns its cell by its feel; the page key cycles and peeks (`PagePeek`) | values clamp; LEFT and RIGHT stop at the first and last page (the page key's cycle is `PagePeek`'s, applied by the module) | `cell_page/`, `cells/`, `page_peek/` | none yet (mantra hand-rolls its cells) |
| **Toggle grid** (`TrackToggle`) | on/off cells over tracks | TRIG keys switch cells; UP and DOWN change page | stops | `track_toggle/` | none yet |

### Drawing components (`sdk/include/dk/ui/components`)

| Component | Role | Owner | Used by |
| --- | --- | --- | --- |
| title bar, hint strip | the top and bottom strips | `title_bar.h`, `hint_strip.h` | title bar: digikit-menu browser and INFO, mantra page view; hint strip: stories only |
| selection row, selection block, column row | one list row; the tall block; label and value columns (and the one character mark column of the shortcuts list: `dk_column_mark_*`) | `selection_row.h`, `selection_block.h`, `column_row.h` | selection row and block: MODULES browser (through side panel, check list, browser list); column row: INFO rows and the browser block; the mark column: the SHORTCUTS page (its own PR) |
| scroll bar | position of a window over rows (5 px, stock) | `scrollbar.h` | INFO, browser list (through `browser_list.h`) |
| page dots / tabs | page position (`PagePeek` peeks the page) | `page_dots.h` | mantra page view |
| filter / search bar | the browser's filter line | `search_bar.h` | MODULES browser |
| scroll text | a name that scrolls inside its row | `scroll_text.h` | MODULES browser |
| browser list | the stock browser list; the rows are an array or a row function (`dk_browser_view`), the draw returns the rows its box holds | `browser_list.h` (the draw is in `runtime/apps/ui-components`: `dk_browser_list_draw`, `dk_browser_list_advance`, `dk_focus_list_draw`, `dk_focus_list_advance`) | MODULES browser; the chooser next |
| plain list | the second look of a focus list: plain rows at pitch 8 under a title bar, the window follows the cursor (the stock sample browser, finding 234) | `focus/plain_list.c` of `runtime/apps/ui-components` (`dk_focus_list_draw_plain`, internal to the package) | chooser view (browser level) |
| scroll page | text lines that the page wraps by width and scrolls | `src/scroll_page.c` and `focus/focus_scroll_page.c` of `runtime/apps/ui-components` (internal to the package) | chooser view (INFO) |
| chooser view | composite: two list levels, a right side panel and an INFO page, with their key routing; the module owns the state, the rows and the events | `chooser_view.h` (`dk_chooser_view_*`, package imports) | chooser, sample picker |
| toggle grid track | the track grid | `track_grid.h` | stories (grid views hand-draw it) |
| settings pane, param page/row, value bar, check list, route | settings and parameter screens | `settings_pane.h`, `param_page.h`, `param_row.h`, `value_bar.h`, `check_list.h`, `route.h` | param row: mantra page view; check list: MODULES browser; route: the demo-fx test fixture; settings pane, param page, value bar: stories only |

### Firmware wrappers (`runtime/platform/ui`)

| Wrapper | Role | Owner |
| --- | --- | --- |
| confirm, message, toast, progress | the firmware's dialogs and progress window | `dialog_windows.c`, `progress_window.c`, `message_text.h` |
| chooser, sample picker | pick one of a set; pick a sample | `sdk/src/chooser/chooser.c`, `sdk/src/sample/picker.c` (SDK sources over the chooser view component, not `runtime/platform/ui`) |
| text page (`DK_UI_TEXT_PAGE`) | a read-only page on the firmware list | `menu_list.c` |

### Known deviations

| Deviation | Where | Fix |
| --- | --- | --- |
| The text page is a firmware list with the cursor hidden: UP and DOWN spend presses on a hidden cursor (dead zone) | modules' text pages (the digikit menu has none left) | text-page fix (#1400) |
| Mantra turns its cells by hand: no feel (`CellPage` gives each cell its role's feel; its LEFT and RIGHT stop at the first and last page, the page key's cycle is the module's through `PagePeek`) | `modules/tool/digikit/mantra` | move to `CellPage` |
| The track-manager grid wraps on the four arrows, `TrackToggle` stops | track manager | none: the grid picks one track with a cursor, `TrackToggle` has none, so it stays the module's own (2026-12-24) |
| Until the first draw, a list pages by the stock rows (`ListCursor::STOCK_VISIBLE` 5, `SidePanel::STOCK_VISIBLE` 8); every draw then reports the real number | `dkcontrols`, the menu | none: the key-script stories play without a draw |

How to add one: define the behaviour in `packages/dkcontrols` as one owner with private state and verb methods, list its `CHORDS` (the chord walk test checks them against what it acts on), unit-test it, add a key-script component to `sdk/stories/script.h` and a scenario that proves the keys and both ends, and add a row here. `dk_focus` serves a component to modules as a kind: the list (`dk_focus_add_list`) now; the side panel and the scroll view are components of the Rust `Focus` that the DIGIKIT menu uses, and their C verbs come with the first module that needs one.

### UI test rule (Em, 2026-12-22)

| Level | What it proves | Where |
| --- | --- | --- |
| Host stories | a component's contract: pixel goldens (dt2, dn2, st) and key-script stories (keys, both ends) | `sdk/stories` |
| Unit | the owner's decisions | beside the owner (`dkcontrols/src`, `runtime/core/menu-list/src`) |
| Device | only what the host cannot see: that the device canvas draws what the host draws (viewers; selected only by the canvas provider they prove, #1395, merged), and one step per seam: imports, view lifetime, firmware key routing | `*.device.test.ts`, each kept step names why it needs the device |

A change only in the host-proven paths (`packages/dkcontrols/src`, `sdk/include/dk/ui/components` and `metrics`, `sdk/stories`, `runtime/apps/ui-components/src`, `runtime/core/menu-list/src`, `runtime/apps/digikit-menu/src/*_screen.c`) selects no device run; the gate rule is added by the selection owner.
