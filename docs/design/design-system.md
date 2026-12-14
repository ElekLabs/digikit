# Digikit design system

Status (2026-12-10): phases R, 1 and 4 done (#1020, fixes #1037); next: knob drawing per service (section 11), then phase 2. Section 9 holds the status of each phase.

## 1. Goal

A digikit design system for module UI on the device and in the apps.

- One glyph set, authored in TypeScript (`.glyph.mjs`, previewed live). It is generated into the SDK as C and into the apps as JSON.
- SDK UI components with two styles. The stock style is the firmware's own components, the default look of each device. The digikit style is drawn with our glyphs and looks the same on every device.
- Our own machines and FX default to the digikit glyphs for their parameters, with overrides.

## 2. Vocabulary

| Term | Meaning |
| --- | --- |
| glyph | 1-bit artwork from the set. Kinds: static, value, states. |
| row template | The stock parameter row a param borrows (`DK_ROW_*`; formerly `DK_GLYPH_*`, kept as deprecated aliases). |
| component | An SDK UI element with a device-neutral API. |
| stock style | A component drawn by the firmware's own code. |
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
| `sdk/design/sets/<name>/fonts/` | Digits now; a letter font later. Font ids are `fonts/<name>`. |
| `sdk/design/project.json` | Its own Nx project, so a change there selects no device tests. |
| `packages/dkglyph` | The tool: `check`, `sheet`, `json`, `dev`; later the TS `<Glyph>` component. It renders pixels only; it writes no C. |
| `sdk/include/dk/design/glyph.h` | The `dk_glyph` type (hand-written). |
| `packages/patchkit/src/build/glyphs/` | Generation of `dk_glyphs.h` and `dk_glyphs.c` from the glyph JSON (below). |
| `sdk/include/dk/ui/<component>.h` | One header per component, device-neutral API. Replaces `widgets.h` in phase 3. |
| `runtime/platform/ui/src/stock/<component>.c` | Stock implementation of a component. |
| `runtime/platform/ui/src/digikit/<component>.c` | Digikit implementation of a component. |
| `ports/fw/ui.toml` | Firmware declarations for stock components. Per-device differences live in `devices/*.toml` `[ui]` and `[capabilities]`; code branches on capabilities, never on a device name. |

Nothing derived from firmware is copied: the stock style calls the firmware at run time.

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
- Layout: `build/glyphs/bitmap.rs` is the one packing function (one `u32` per column, bit 31 is row 0, as `services/lfo/src/graph.rs`); `c_files.rs` writes the C text; ids become `dk_glyph_<family>_<name>`. Fonts (`fonts/<name>`) use the same shape.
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

Stock style wraps the firmware components that finding 188 verified on DT2 1.17, DN2 1.12 and ST 1.42:

- confirm, multichoice, message, popup, progress, text window, name view, lists, toast, scrollbar, draw primitives.
- Large confirm (DT2, ST) and blocker (DT2) sit behind `[capabilities]`.
- ST's vertical menu has its own implementation.

The knob cell grid, page dots and FX page tab are paint code inside the stock parameter page, not components. The SDK reproduces their geometry from primitives (stock style) or with glyphs (digikit style).

Canvas gains `blit` and `glyph` (built, step 1). `dk_page_canvas_v1` is gone: `dk_canvas` (`sdk/include/dk/platform/canvas.h`) is the one drawing surface, with nothing machine-specific in it, and both providers hand it out: `runtime/platform/ui` for tool screens (C: `blit` and `glyph` turn the glyph's rows bottom-up, as the firmware's Bitmap holds them, and call the stock blit; a thin wrapper, no glyph format beyond the row order) and the machines service for a canvas page (`native_page`: every call, over the clipped bitmap, through the one blit of `dkrt-svc-bitmap` that the knob cells use too). A page's own data moved to `dk_page_state` (version, size, track, PARAM values, parameter snapshot, level), and the draw callback is `draw(arg, const dk_canvas *, const dk_page_state *)` (machines 0.12.0, a clean break). A canvas has no size or version field: a module that calls the new calls needs the provider that has them, through the `since` of the import that hands out the canvas (`dk_ui_view_open` runtime 0.18.1, `dk_machine_page_set_canvas` machines 0.13.0). Every call takes the canvas it is called on as its first argument, `c->text(c, x, y, s)` (section 12): a provider embeds `dk_canvas` as the first member of its own struct (`ui_canvas` in `runtime/platform/ui`; `CCanvas` in `services/machines`, the C face of the page `Canvas`) and finds its state through `self`, so no provider keeps a static, and `dk_canvas_sub` (`<dk/platform/sub_canvas.h>`) makes a box of any canvas, itself a canvas. The value-to-frame rule is in the C header (`dk_glyph_frame_at`) and in `services/bitmap` (`Shape::frame`), both tested against `sdk/tests/glyph/frame-at.golden`. The knob glyph drawing of section 11 uses the shared crate's blit, which the page canvas also uses, so a glyph looks the same in a stock cell and on a custom page. Steps 2 and 3 (`widgets.h` generated and split; migrations of shot, track-manager and the menu) are not built. Long term, a service may draw a whole stock page with these components (section 11, rejected for now).

Device components: title bar, selection row, page dots, scrollbar, value bar, progress, toast/hint, knob-page cell.

Param metadata (units, enum labels) is not in this phase: it belongs to [module value labels](../plans/module-value-labels.md) (one text formatter per parameter row).

The digikit menu is not migrated: it is a firmware component (`dk_ui_menu_*`) and draws nothing itself. The services' knob drawing (section 11) does not go through a canvas: it draws inside the firmware knob method, straight into the firmware bitmap.

The pattern behind these calls is section 12. A sub-canvas (`dk_canvas_sub(parent, x, y, w, h)`, built) is the box a component draws in: its own coordinates, cut to the box, nesting to any depth; the conformance cases of `sdk/tests/canvas/canvas.contract.test.txt` run it over both providers.

## 7. Lifetimes

- Views own their components. A component made in a view is registered with it and released when the view closes. Modules never free UI objects.
- Release means close, then let the firmware sweep run detach and release the `shared_ptr` (finding 188).
- A wrapper reads the control-block shape (`make_shared` or `_Sp_counted_ptr`) per instance, never per class.
- No push, pop or close from a destructor or a detach callback.
- Pop-top skips detach, so wrappers close or remove by pointer.
- Short-lived handles are released by an explicit `dk_<component>_close`; there is no cleanup macro (SDK rule: no macros).
- Each wrapped firmware component has a destructor test (section 12, rule 6).

## 8. Tests

| Level | Test | Proves |
| --- | --- | --- |
| unit | `packages/dkglyph` | Overlay resolution, override rule, export. |
| unit (`sdk:test-host`) | Host build | Generated headers compile; drawing stays in bounds. |
| unit (`runtime/platform/ui/host`) | Fake firmware | Stock wrapper calls, lifetime order, both control-block shapes. |
| integration | patchkit | Glyph record round trip. |
| e2e | `ui-demo` fixture extended into a component gallery | Components on dt2, dn2 and st, `dsp: 'zero'`. |

- Module device results replay from the cache when their built bytes do not change.
- Renames are proven by identical pack bytes, the moved-lines check and the test ledger.
- Open: whether a machine page can be drawn with `dsp: 'zero'`.
- The canvas is the pilot seam contract: its cases are `sdk/tests/canvas/canvas.contract.test.txt`, run through both providers by the Nx project `canvas-contract` (`test-host-c`, in CI), checked by `test-contract.mjs` and measured by line coverage ([TESTING.md](../TESTING.md) "Seam contracts").

Phase 3, per step (lowest level first; a device test asserts only what the screen or firmware shows):

- Step 1: C host test of the ui canvas `blit`/`glyph` over a fake firmware blit; Rust unit tests of every page canvas call into the clipped buffer, edges included; one golden frame table for the C and Rust frame helpers; shot's page pixels byte-identical before and after the move (host); device: the native-page and ui-views fixtures each draw a glyph and their tests assert its pixels on screen.
- Step 2: the reference canvas is tested against the device by conformance stories (layout exact; letter shapes inside text boxes may differ, device text is the firmware font); goldens are byte-exact 1-bit PNGs, updated only by an explicit step, the PR shows changed images.
- Step 3: host tests of the event translation from each firmware input path into `dk_input_event`; device: ui-views (keys) and native-page (encoders) assert the events a module receives.
- Step 4: stories with goldens per widget; device: shot's page on screen (SMP and ZOOM icon + text).
- Step 5: stories with goldens per drawn component and for the sub-canvas clip; ui-demo gains popup and progress rows; an assembly destructor test per wrapped firmware component (open, close, unload, destructor ran, heap back to its start); track-manager's existing device tests keep their assertions.

## 9. Phases

| Phase | Status | Scope |
| --- | --- | --- |
| R | Done | Renames and moves: `sdk/glyphs/digikit` to `sdk/design`; glyph families by concept; `DK_GLYPH_*` to `DK_ROW_*` with deprecated aliases; docs and skills updated. No behaviour change. |
| 1 | Done | Overlays, C and JSON export, `<Glyph>` component, gallery knob-page mock. Missing glyphs: filter/cutoff, env/amount, wave/select, voice/pick or tone/colour (per review), pitch/ratio, mod/direction, fx/density, media/sample; module icons. |
| 2 | Deferred (2026-12-14) | Packed glyph data: a low payoff (tooling, one import less, nothing visible on the device). Units and enum labels belong to [module value labels](../plans/module-value-labels.md); units follow its DT2/DN2 milestone. |
| 3 | Steps 1 and 3 built, in review; first component and conformance suite built | Step 1: one `dk_canvas` with `blit` and `glyph`; machine pages take `draw(void *arg, const dk_canvas *, const dk_page_state *)`; clean break for page modules (shot rebuilt). Split 1a (canvas + tool views) / 1b (machine pages) only if the gate estimate is over 60 minutes. Step 2: stories, goldens and gallery (section 8): a host reference canvas (machines' page canvas compiled for the host, one renderer), stories per component and state, exact 1-bit goldens per device, a gallery page in apps/web (golden, current, diff overlay), a gate check that every public component has a story, device conformance for a few stories. Includes the digikit font: our own 1-bit small and large font in sdk/design with the stock metrics (widths, height, baseline, spacing; measured, not copied pixels), used by the reference canvas and the gallery, the single width table in place of `dk_ui_px_of`, and the font of the safe-mode screen. Step 3 (built): one `dk_input_event` (`<dk/platform/input_event.h>`: kind key or encoder, control, pressed, delta, coarse; no version or size field), passed next to the owner's context (section 12). Tool views get it through the new import `dk_ui_view_set_input(view, input)` (runtime 0.18.1; a new call, not a new desc field, so the layout and old modules stay valid): `input` takes the keys instead of `key` and, new, the encoder turns, which the firmware offers to the EncoderHandler sub-object at View + 4 (vtable slot 2; default `clr.b d0; rts`; same on DT2 1.17 `0x40111f30`, DN2 1.12 `0x401138a4`, ST 1.42 `0x400f6cec`), stack top first until one returns nonzero; a view with `input` takes every turn, one without passes turns on as before. The tool view `key` path stays: it is replaced only when the tool modules migrate (milestone C, part 2), and until then a view with `input` simply has `key` unused. The input contract is proven on the device by the `ui-views` fixture (it takes keys and turns through `input` and reports the events; DT2, DN2 and ST) and statically in finding 71 ("Encoder input of a module view"); a parameter row cuts a text wider than its cell to the characters that fit. Machine pages: `input(arg, event, state)` replaces the event callback (machines 0.13.0, clean break; shot and the native-page fixture rebuilt). A parameter row (`<dk/page/param_row.h>`, step 5 component, no state) and the canvas contract suite (`sdk/tests/canvas/canvas.contract.test.txt`: exact pixels for every `dk_canvas` call, run against the C and the Rust provider) are built; text clips the same on both providers (a text whose box misses the canvas draws nothing, otherwise the firmware text call cuts it). Step 4: `widgets.h` rebuilt on `glyph`, generated and split; shot moves over; SMP and ZOOM icon + text. Step 5 (the sub-canvas is built, milestone A: every `dk_canvas` call takes `self` as its first argument, runtime 0.18.1 floor on `dk_ui_view_open` and machines 0.13.0, a clean break; `dk_canvas_sub` in `<dk/platform/sub_canvas.h>` returns a box value, its cases run through both providers): drawn components (title bar, selection row, hint strip, page dots, value bar, scrollbar); firmware popup and progress wrappers with destructor tests; one text measure; track-manager, project-manager and mantra move over. |
| 4 | Done (#1020); its ownership is replaced by section 11 | One hook on the stock knob-drawing call (finding 189) draws a parameter's digikit glyph when it has one and the stock knob otherwise, for machine and FX pages alike. The machines service owns the glyph table, keyed by the parameter's firmware code, unique per loaded parameter (the knob call carries the code, not the page or the cell, and the geometry differs per caller; machines take codes from their claimed row range and FX from `fx_param_rows` and `send_param_rows`, disjoint ranges of the image, proven by an assembly test of the loader), the frame choice, the blit and the hook. It already owns the page hooks on DT2/DN2, the only Bitmap/blit code and the machine-type reader, and loads from the card (nothing flashed). The FX service passes its entries to machines through one small named export ("register a glyph for a page cell") on load and removes them on unload; FX depends on machines, not the reverse. A cell with no glyph draws the stock knob unchanged; label, value text and highlight stay stock. If a dedicated page service is needed later, the table and drawing move behind the same builder calls. Why not `runtime/platform/ui`: it is C flashed into the image with no Bitmap/blit code, and a single `dk_param_set_glyph` across services would need a shared handle registry. Order: SDK versioning V3 (per-service loader checks, `docs/plans/sdk-versioning-by-service.md`) lands first; then the row-template call `dk_machine_param_set_glyph(prm, u32)` is renamed `dk_machine_param_set_row` (machines 0.9.0), freeing the name; then the glyph build (DT2/DN2), then the 8 modules' mapping, then Syntakt after its missing hooks. **Status (2026-12-08):** DT2/DN2 drawing is committed (machines and fx 0.10.0; the hook on the stock knob call, finding 189). The frame follows the value (the cell paint repaints with the current value on every change), the glyph sits in the stock knob's 17-row box, the fixture `glyph-params` proves a glyph and a stock knob in one page, and the fixture `glyph-set` proves every glyph of the default set on a machine page and an effect page. The 8 content modules carry their parameter mapping (the table above section 10), except the stock-knob entries; SMP and ZOOM need icon and text drawing. Syntakt: the same 8-byte knob call exists in its cell paint (finding 189), the machines object is the peer-audio file with the one hook added, and `glyph-peer.device.test.ts` proves a glyph in its cell on the ST screen (proof PNGs under `out/runs/glyph/st/`). |
| 4b | Done | Knob drawing per service (section 11): machines and fx each patch their own `ParameterSet` class's knob slot word (finding 189, "Per-class patch"); fx no longer needs machines. |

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
- Callback types live in the runtime's shared `sdk/decl/imports/handles.toml`. The surface check reads only their typedef names, so a changed argument list is versioned by the provider of the import that takes the callback (step 1: machines 0.12.0 for the page draw callback; step 3: machines 0.13.0 for `page_input_fn`, and `ui_view_input_fn` is new with the import `dk_ui_view_set_input`, runtime 0.18.1). Em (2026-12-14) defers the sequencer pass struct (`pass<<4|track` packed in one int) until callback types are owned by their providers; then such a change breaks only its own surface.

## 11. Knob drawing per service (agreed 2026-12-10)

Services depend only on the platform layer, never on another service. #1020 broke this: the stock cell paint draws the knob of machine and FX pages through one call site, one hook per firmware site is allowed, the hook went to machines, so fx hands its glyphs to machines (`dk_machine_glyph_set`) and needs it.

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
| Surface | `dk_canvas`: size, clip, text, fill, invert, frame, measure, `blit`, `glyph`; every call takes the canvas as its first argument. One type for every screen, and for a box inside one (`dk_canvas_sub`). | The owner of the screen region: `runtime/platform/ui` for tool views, machines for its page area, any later service the same way | Borrowed for one call; never kept |
| Input | One `dk_input_event` (key or encoder, press or release, delta), replacing `dk_page_event`; a tool view takes it through `dk_ui_view_set_input` next to its `key` callback, a page through `input` (phase 3 step 3, built) | The same owner | Borrowed for one call |
| Owner context | The caller's own state, extended by its owner only: `dk_page_state` for machine pages (track, knob values, parameter snapshot, level), the view `arg` for tool views | The owning service or the platform | Borrowed for one call |
| Callbacks | `draw(void *arg, const dk_canvas *, const <owner state> *)`, `input(void *arg, const dk_input_event *, const <owner state> *)` (a tool view has no owner state: `input(arg, event)`, returning 1 for a used key); `arg` is the module's own pointer, given at registration | Module | |
| Drawn components (digikit style) | Plain functions over `dk_canvas`: title bar, selection row, hint strip, page dots, value bar, scrollbar, the knob, level, tune and sample widgets. No state of their own; the caller passes it | SDK | None to manage |
| Firmware components (stock style) | Wrappers over the firmware's own objects (finding 188): confirm, message, toast, choice, popup, progress, text window, list | `runtime/platform/ui` | Owned by a view (section 7) |
| Text | The firmware font on the device (stock look). The digikit font (sdk/design: our own 1-bit shapes with the stock metrics) for the host reference canvas, the gallery and goldens; its width table is the one text measure | Firmware (device), SDK (host) | Static data |
| Glyphs | Assets compiled into the module; drawn by `dk_canvas.glyph`; the frame for a value from one C helper and the Rust `dkrt-svc-bitmap`, both checked against one golden table | Module (pixels), SDK (frame choice) | Static data |

Rules:

1. A generic resource is passed separately from the owner's context. Nothing generic is embedded in service data (the old machine page frame embedded a reduced canvas; removed in step 1).
2. Growth is versioned per surface by the provider's since floor on the import that hands the resource out; an older provider refuses the module at load (E_IMPORT). New structs get no version or size field for this; existing ones keep theirs.
3. One concept, one type: one canvas, one input event, one text measure (the canvas measure, and a no-canvas helper over the same font data in place of the hand-kept width table `dk_ui_px_of`).
4. Components draw only through `dk_canvas`, so a component works on every screen whoever provides it. A sub-canvas (a clipped box inside a canvas) lets a component draw in a region without knowing where it sits.
   - **Canvas calls take `self`.** Every `dk_canvas` call takes the canvas it is called on as its first argument (`c->text(c, x, y, s)`, `c->fill_rect(c, ...)`), as the calls of a C toolkit do. A provider embeds `dk_canvas` as the first member of its own struct and reaches its state by casting `self`; it keeps no static, so any number of canvases can exist and one can be built from another. The layout of `dk_canvas` is fixed (width, height, ten calls); a canvas is used where its provider made it and is never copied.
   - **A sub-canvas is a value.** `dk_canvas_sub(parent, x, y, w, h)` (`<dk/platform/sub_canvas.h>`, plain C, no state but the value) returns a `dk_sub_canvas` that lives on the caller's stack: a box with its own coordinates that translates and cuts to itself and calls its parent's calls with the parent as `self`. A box cuts a text by whole lines and whole characters: a text whose glyph box (`text_height_in` rows from its y) is not wholly inside the box is not drawn. Boxes nest to any depth, and a component is handed `&box.canvas` like any canvas. Text is cut to whole characters; the canvas has no font height, so a box does not cut the rows of a text whose top row is inside it.
5. Lifetimes follow section 7. Nothing a module receives in a callback outlives the call. Firmware components are owned by their view and released with an explicit `dk_<component>_close`; there is no cleanup macro.
6. Destruction is tested: each wrapped firmware component has an assembly test that opens it, closes it, unloads the module and checks that the firmware destructor ran and the heap is back to its starting state.

Not in this pattern: the digikit menu is a firmware component (`dk_ui_menu_*`) and draws nothing itself. The services' knob drawing draws inside the firmware's knob method, straight into the firmware bitmap (section 11), not through a canvas.

Testing follows the pattern: because components draw only through `dk_canvas`, a component's output is a pure function of its inputs. Stories (a component in a named state) render on the host reference canvas into exact 1-bit goldens per device, the gallery shows them for review, and a few conformance stories prove on the emulator that the reference canvas lays out as the firmware does (section 8).
