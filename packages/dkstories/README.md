# dkstories: stories of the SDK components

A story is a C function that draws one SDK component in one named state on a `const dk_canvas *` (`sdk/stories/story.h`). The runner draws every
story per device into a 1-bit image and compares it with the committed golden. Components draw only through `dk_canvas` (design-system.md section 12),
so a story's image is a pure function of the component's code.

## Run

From a clean checkout (`pnpm install` and a Rust toolchain; no firmware, no emulator):

```sh
mise run stories                       # live preview of the stories: golden, current and difference per device; reloads when a story, a header or a golden changes
mise run stories:check                 # render every story on every device in devices/*.toml with a [screen] and compare with the goldens; exit 1 on a difference
mise run stories:check -- --device ID --story tune-fraction
mise run stories:update                # accept: write the goldens (the explicit step; the PR shows the changed images)
mise run dk:stories                     # the same contract stories drawn by the firmware on the emulator, in a browser faceplate (DN2; -- --device dt2)
mise run dk:ui-demo                     # the firmware components (confirm, choice, toast), which have no host story
```

`stories` opens a small Vite app (`preview/`, from this worktree; `--no-open`, `--port N`). It builds no site: it renders the stories at start and again when a `.c` or `.h` under `sdk/stories` or `sdk/include/dk`
changes (the renderer's output is in the terminal), and a golden change reloads the images. The app takes its data and image URLs from a host object (`createApp(document, host)`) and keeps no module state.

The page is a catalogue by tier, with an index of the sections and their components beside it. Per story it shows one image, the current one, at the chosen scale; the golden and a difference image (blue lit only in the golden,
red lit only in the current image) appear beside it when the story differs from its golden or has none, or for every story with the "compare" button. Buttons: device, scale, "changed only" (stories that differ), "compare".

### Adding a story file

Nothing is registered by hand. `packages/dkstories/build.rs` compiles every `.c` under `sdk/stories` and `runtime/apps/ui-components/stories` and writes the index from the same list:
`sdk/stories/<tier>/<name>.c` exports `dk_stories_<tier>_<name>`, and `runtime/apps/ui-components/stories/<name>.c` exports `dk_stories_components_<name>` (a file without its function does not
link). The contract stories come first, then the others by tier and name. A `.c` at the root of `sdk/stories` is one of the runner's helpers, named in `ROOT_HELPERS` of `build.rs`; any other fails the build. So does a component without a story file, named: `sdk/include/dk/ui/{widgets,components}/<name>.h`,
or a `.c` or `.h` of the package's own in `runtime/apps/ui-components/{src,focus}`, whose story is its own or the SDK's of that name. An exception is one line with its reason in `NO_STORY` of `build.rs` (a source that draws nothing, or one another story draws).

### Sections

The sections are, in order: Foundation (the glyph sheets and the text specimens; the metrics follow), Widgets, Components, Layout, Contexts, Scenarios. A story is a static snapshot; a scenario is a flow (screen sequences driven by key scripts, routed through the real behaviours: [Key-script stories](#key-script-stories)). `sdk/stories/scenarios/<fixture>.c` holds one per demo fixture: it includes the fixture's own page sources, so its stories are the module's pages; the first is `test/demo-machine` (`tests/fixtures/modules/demo-machine`, its README). A scenario's frames are stories named `<fixture>-scenario-<n>-<key>`, the key in the caption. Nothing is listed by hand; `cli/components.mjs` derives them from the tree
(and `tools/nx/check-stories.mjs` reads the same discovery):

- A story's component is the leading component name of the story name (`title-bar-long` is `title_bar`; the longest match wins). The components are the headers `sdk/include/dk/ui/{widgets,components,layout}/<name>.h`
  by base name, and the section is the header's tier folder.
- A story whose name starts with no header (`text-*`) takes the place of its source: `sdk/stories/foundation/text.c` is the text subsection of Foundation.
- **Contexts** is generated, not declared: `sdk/stories/host/contexts.c` (host only: not a contract story, not in the device viewer, outside `check-stories`'s source list) lays out a few standard contexts (a parameter cell, a list row, a settings row, a title bar, a hint strip) as tiny layouts over the stock styles, each with a slot for a widget. The samples come from the glyph set (the first value glyph and the first states glyph of each category, the first icon family of three or more glyphs for `choice_icon`, a status glyph for `indicator`, the slot and the zoom). A sample goes into a context when its extent (the glyph's size; the slot and zoom from their metrics) is not larger than the context's slot, so nothing is declared by the widgets and a context whose slot is too small for every sample (the 7 row title bar, the 8 row hint strip with 9x9 glyphs) has no page. Pages are `contexts-<context>-<n>` (as many as the tiles need) with goldens per device; each is held to the clip guard like a showcase.
- **Glyphs are not stories.** The Glyphs section is generated from the glyph set (`sdk/design/sets/digikit`): `cli/glyph_set.mjs` serves the set as the glyph tool's own export (`packages/dkglyph` `setJson`: kind, size, frames) in `stories.json`, and
  the preview draws each glyph as its own tile per category, crisp at the page's scale (`preview/glyph-tile.ts`, drawing with the glyph preview's `bitmap.ts`). At rest a glyph shows its default frame (the middle value frame of a value glyph, else the first);
  hover or keyboard focus plays it by kind (`preview/glyph-play.ts`): a value glyph sweeps min -> max -> min, a states glyph steps through every state (the glyph model declares no frame rate, so a state shows for 500 ms and a sweep takes 2 s);
  leaving resets it. The tooltip gives the id, kind and frame count. The font glyphs are in the Text section. A change under `sdk/design` reloads the glyphs.
- Within a section the stories are grouped per component. A component's **showcase** (`<component>-showcase`) is listed first; every other story is an edge case in the collapsed "Edge cases" fold,
  the contract story first. Each story has a one-line caption (its `desc`) and the contract story is marked "contract (runs on the device)".

`stories:check` prints one line per story and device (`pass`, `fail`, `missing`, `clipped`). It writes `out/stories/<device>/<story>.actual.png` for every story, a
`<story>.diff.png` (a lit pixel is a difference) next to a failing one, and `out/stories/manifest.json` (the list the preview reads). `out/` is ignored.
Goldens are `sdk/stories/golden/<device>/<story>.png`, 1-bit grayscale, lit pixel white; the comparison is on the pixels, exact.
`stories:check` is the `test-host` target of `@digi/dkstories`, so `mise run test:changed` and the gate run it when a story, an SDK header, the
renderer, the design root or the machines canvas changes.

## Manifest

`mise run stories` and the checks read the renderer's own list; the SDK docs read the stories' facts as data: `node packages/dkstories/cli/stories.mjs manifest` (the `manifest` Nx target) writes `dist/stories/manifest.json` (`STORIES_MANIFEST` in
`cli/manifest.mjs`) from the tree and the committed goldens, with no render: the devices (id, screen size and `page`, the box of the screen that a page story draws in, read from the machines canvas), and per story its name, component, section, caption (the `desc`), `contract`, `showcase`, `canvas` (`page` or `screen`) and the golden path per device.

## Reference canvas

One renderer: the story calls the real `dk_canvas` table, and every call goes to the machines page canvas (`services/machines/src/native_page/canvas.rs`)
driven by the production page path (`draw_page`), compiled for the host. Only the surface under it is the host's (`src/surface.rs`): the draw
routines of the firmware over the page bitmap, with the digikit font in place of the ROM fonts (`src/font.rs`, shapes and metrics from
`sdk/design/sets/digikit/fonts`; the widths are the firmware's, the letter shapes ours). `src/screen.rs` is the display, of the `[screen]` size of the
device file, that the page bitmap is composited on; a page canvas sits at its place on the screen (25, 11) with the area around it dark.
Because the text is our font, the letter shapes in goldens are not the device's: layout and metrics are.

A **screen story** is drawn on the whole screen instead: a component that places itself on the screen (a side panel at the edge, a search bar on the last rows; tool views get a full-screen canvas) is storied at the device's `[screen]` size, so its coordinates are finding 207's screen coordinates.
A story says so as the fifth element of its declaration, `{"name", draw, 0, "desc", DK_STORY_SCREEN}` (`story.h`; chosen over a folder convention because the section and the contract file are already derived from the place). The runner draws it on the production canvas
(the same canvas over a surface of the screen's size, the digikit fonts), the clip guard still counts the screen's edge, and the device viewer draws it on its full-screen canvas without the label and compares the whole screen.

## Writing a story

A story is written the way a module is: screen box -> layout (`dk_layout_strips`, `list_area`, `list_rows`, `knob_grid`, `rows`/`cols`, `inset`, `place`) -> boxes -> components, which fill the box they are given. A literal number
is a value or a text, never geometry (docs/design/design-system.md "Composition"). Write a function in the story file of its component, `sdk/stories/<tier>/<component>.c` (`widgets/`, `components/` or
`layout/`, the file named after the header's base name; a new component is a new file with a `dk_stories_<tier>_<component>` list), and declare it in that file's `stories[]` as
`{"<name>", <draw>, <contract or 0>, "<caption>", DK_STORY_PAGE}` (`story.h`; one statement, plain string literals):

- `<component>-showcase`: exactly one per component (each header of `widgets`, `components` and `layout`): the clean story, typical use, centred through the layout tier, nothing clipped. A layout showcase draws the boxes
  the functions produce as outlines with short labels (`sdk/stories/outline.h`), so the Layout section documents the tier. Every other story of the component is an edge case; it may offset a box explicitly to clip on
  purpose, and its caption says so.
- The contract story is the one the device viewer draws: marked with the component's name as the third field (`"tune"`), exactly one per widget and component (a showcase may be the contract story, as `tune-showcase`). It stands in its own file, `sdk/stories/<tier>/<component>.contract.c` (list function `dk_stories_<tier>_<component>_contract`, added to the tier's `contracts.c`), and no other file holds a marked story: the ast-grep rules `stories-contract-in-contract-file` and `stories-contract-file-only-contracts` (`tools/lint/rules`, run by `lint`) fail a mark outside such a file and an unmarked story (`0`) inside one. A helper that the component's other stories share with its contract story is declared in `stories.h` and defined in the contract file (compiled once; the viewer has no other story file).
- Names are the header's base name with hyphens, then the state (letters, digits, '-').

Then `mise run stories:update` and look at the new PNGs. A story gets a glyph with `dk_story_glyph("widget/knob")` (any glyph of the default set on the host). The device viewer links only the glyphs its sources name, so a
glyph a story draws needs a row in the table of `dk_story_glyph_list` in the `section.c` of its section, and a new contract file is listed in the `module.toml` of its section (`tests/fixtures/modules/design-stories-<tier>`: the section compiles the tier's contract files, its `contracts.c`, `run.c` and `gather.c` only), its glyphs in that section's `section.c`, and in the tier's `contracts.c`; `tools/nx/check-stories.mjs`
fails (the cross-file rules: one contract file and one contract story per component, the viewer's sources and the lists equal to the files, a glyph row that is missing or that no contract story draws) a missing row, file, showcase or contract, and an empty caption. `check` also fails on a `--story` that names no story, on a golden whose story is gone, and on an image of another size than its golden.

### Guards

- **Clip guard.** Every story is drawn in a counted box over the page (`sdk/stories/run.c`, `dk_canvas_sub_counted` of `sdk/include/dk/platform/sub_canvas.h`). Each box counts what it cuts, where it cuts: the lit pixels of a fill, inversion, frame, blit
  or glyph outside it, and the visible characters of a text it leaves out (a text is cut by whole characters, or dropped by whole lines; a line cut by the screen bitmap's own edge is let through and not counted, as the firmware cuts it); a box made inside a counted box counts into the same record, and the page edge is the outermost box. A
  showcase story with any pixel or character counted fails `stories:check` (`clipped` in the output; `clipped` and `showcase` are in `out/stories/manifest.json`); edge-case stories may clip. The stories are built as one C translation unit
  (`build.rs`), because a box finds its parent's count by the address of the box functions.
- **Cut text.** A story also fails (`cuts-text`) when a text loses characters: a box that leaves them out, or a component that cuts before it draws and says so with `dk_text_left_out` (`sdk/include/dk/ui/layout/text_fit.h`; the story build defines `DK_TEXT_CUT_COUNTED`, on the device the call does nothing). A text that scrolls is not cut. A story that cuts on purpose declares it: `DK_STORY_PAGE | DK_STORY_CUTS_TEXT` (or `DK_STORY_SCREEN | ...`) as its canvas. A story that declares a cut and has none fails (`no-cut`). A component that shortens a text calls `dk_text_left_out`.
- **Geometry rule.** The ast-grep rule `tools/lint/rules/stories-showcase-no-geometry.yml` fails an integer literal, also nested in an expression (`x + 3`), and a local capitals constant in the arguments of `dk_canvas_sub`, `dk_layout_place`,
  `dk_layout_place_at` or a canvas call (`fill_rect`, `text`, `glyph`, ...) inside a `*_showcase` function. Literals stay allowed in the other layout calls (margins, gaps) and style initialisers; the rule file lists what it still misses.

## Key-script stories

A screen file (`*_screen.c` of the menu or of a module) is proven by its stories: the build fails a screen file that no story includes, and the check fails one whose draw, `<file name>_draw`, no story calls. The folders that hold screen files are in `tools/lint/ui-layers/screen-dirs.txt` ([design system](../../docs/DESIGN-SYSTEM.md)).

The DIGIKIT menu's stories are the device's own screens (`runtime/apps/digikit-menu/src/{browser_view,browser_screen,root_screen,rows_screen}.c`) over the rows its Rust decides (`dkrt-menu-list`): `scenarios/menu.c` drives the MODULES view by keys over a fake card (a status word without a picture does not compile), `scenarios/menu_root.c` draws the DIGIKIT root over a fake module registry, and `scenarios/menu_proposed.c` draws the other pages from facts the story states.

A key-script story proves an interaction on the host: a script of `dk_input_event` values and clock advances is routed through the real behaviours of the `dkcontrols` crate (a parameter page of cells and a side panel through the `Focus` route that `dk_focus` serves; the browser through the device's own `Browser` of `dkrt-menu-list`, driven through the C entry points the MODULES view calls, so its rows on screen, sensitivity, stock list feel and sort are the device's), with the story's own block clock under them, and the real component draws the state after each named step into a golden. A change to a component or a behaviour is then proven by `stories:check`, with no device run. This is the format of every scenario, there is no second one: the demo machine and the demo effect scenarios (`scenarios/demo_machine.c`, `demo_fx.c`) played their own step lists that only changed the view the way the module does; they now route the same turns and page keys through the real parameter page behaviour (the old per-file step structs and `play` functions are gone, their goldens unchanged). Interaction is a scenario: the files are `sdk/stories/scenarios/<fixture>.c`, the frames `<fixture>-scenario-<n>-<key>` (a name must not start with a component header's name, or the story goes to that component's section).

What it proves: the behaviours and the model (what a key or a turn does, over time) and the drawing of the state. It does not prove the C view's own wiring of keys to the behaviour, which still needs its device test.

Layers: the script and the frame functions are C (`sdk/stories/script.h`); the player is Rust (`packages/dkstories/src/script/`): `Player` (one `Focus` over the component the script declares, or the `Browser` of `list_browser.rs`; the cells a page reads, the clock reading), `dk_story_script_play` (the one C entry), `story_clock.rs` (`dk_time_blocks`: 0 at the start of every story, moved by the player, put back by the runner). `dkcontrols::control_event` is the one map from the fields of a `dk_input_event` to the behaviours' event. A frame replays the first n steps on a fresh player, so a frame is a pure function of the script.

A SHORTCUTS script (`scenarios/shortcuts.c`) drives the DIGIKIT > SHORTCUTS page model of `dkrt-menu-list` over its fake source (`shortcuts::fake`, made-up modules and keys); `DK_STEP_CAPTURE` plays the other side of the source, the chord the user completes while the page waits for one (`blocks` indexes the script's `chords`), and `DK_STEP_ANSWER` the user's answer to the stock confirm the page asked for (the firmware's dialog; the frame does not draw it). The frame draws the page with the one draw function of the view (`runtime/apps/digikit-menu/src/shortcuts_draw.c`) over the page that `dk_story_shortcuts_page()` returns after the play.

A script (`scenarios/cells.c` has the value peek and the page change, `browser.c` the list, `panel.c` the side panel, `demo_machine.c` and `demo_fx.c` the module pages):

```c
static const dk_story_step peek_steps[] = {
    {DK_STEP_EVENT, {DK_INPUT_ENCODER, 1, 0, 5, 0}, 0},                  /* encoder B, +5 counts */
    {DK_STEP_ADVANCE, {0, 0, 0, 0, 0}, 2 * DK_BLOCKS_PER_SECOND},        /* 2 s of the block clock */
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_PRESS, 0, 0}, 0},   /* a key press, then */
    {DK_STEP_EVENT, {DK_INPUT_KEY, DK_KEY_RIGHT, DK_STORY_RELEASE, 0, 0}, 0}, /* its release (a tap) */
};
static const dk_story_script peek_script = {
    .component = DK_SCRIPT_CELLS, .own_page_key = DK_FOCUS_NO_PAGE_KEY,
    .cells = cells, .cell_count = 6, .steps = peek_steps, .step_count = 4,
};
```

A step is `{kind, {kind, control, flags, delta, coarse}, blocks}`: the event is a `dk_input_event` (a key with the firmware's flag bits, `<dk/input/gen/input_consts.h>`: press `DK_INPUT_FLAG_DOWN`, the release of a tap `DK_INPUT_FLAG_TAP`, repeats `DK_INPUT_FLAG_REPEAT`; a turn of encoder A to H in counts, `DK_INPUT_ENCODER_LEVEL` for the list's encoder, `coarse` 1 while pushed); `blocks` is a clock advance (1500 a second, `DK_BLOCKS_PER_SECOND`), what components read as `dk_time_blocks` (a settle or peek period is 150 blocks). A frame function plays the first n steps and draws the state with the component:

```c
static void frame(const dk_canvas *c, const dk_story_script *script, uint32_t n)
{
    dk_story_state state;
    dk_story_script_play(script, n, 0, 0, &state);   /* the observe callback follows a component that keeps state between redraws */
    /* build the component's view from `state` (the module's own mapping) and draw it with the component */
}
```

Declare one `dk_story` per frame (`"cells-peek-scenario-2-turn"`, a caption that names the key), export the file's list as `dk_stories_scenarios_<file>` (nothing else registers it), then `mise run stories:update`. Unity build: file statics and enumerators are prefixed with the file's name. The cell feel of a script is `DK_FEEL_STEPPED` or a `DK_ROW_*` role, resolved by `dkcontrols::curve_of_feel` (the one map). Both are stock feels: a resting knob swallows its first event, so a script turns a knob once to wake it (8 counts) and then 6 counts for each stepped step. The player handles the browser, a page of cells and a side panel; a component with no behaviour in `dkcontrols` has none to script.

## On the device

`tests/fixtures/modules/design-stories-<section>` (modules `test/design-stories-widgets` and `test/design-stories-components`, one viewer source) draw the same C sources on the real `dk_canvas` of a full-screen view, and its device test compares the screen with the goldens: exact outside
the text boxes, which differ in letter shapes (the device draws the firmware font). See its README. It is the on-device half of the canvas contract tests (docs/design/design-system.md sections 8 and 12).
