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

### Sections

The sections are, in order: Glyphs, Text, Widgets, Components, Layout, Screens (empty until the demo fixtures give it templates). Nothing is listed by hand; `cli/components.mjs` derives both from the tree
(and `tools/nx/check-stories.mjs` reads the same discovery):

- A story's component is the leading component name of the story name (`title-bar-long` is `title_bar`; the longest match wins). The components are the headers `sdk/include/dk/ui/{widgets,components,layout}/<name>.h`
  by base name, and the section is the header's tier folder.
- A story whose name starts with no header (`glyph-*`, `text-*`, `widgets-all`, the sub-canvas) takes the place of its source: `sdk/stories/<tier>/<component>.c` is that tier and component, `sdk/stories/<section>.c`
  (`glyphs.c`, `text.c`) is a section of its own name.
- Within a section the stories are grouped per component, the component name as heading and its `-contract` story first, the others in list order.

`stories:check` prints one line per story and device (`pass`, `fail`, `missing`). It writes `out/stories/<device>/<story>.actual.png` for every story, a
`<story>.diff.png` (a lit pixel is a difference) next to a failing one, and `out/stories/manifest.json` (the list the preview reads). `out/` is ignored.
Goldens are `sdk/stories/golden/<device>/<story>.png`, 1-bit grayscale, lit pixel white; the comparison is on the pixels, exact.
`stories:check` is the `test-host` target of `@digi/dkstories` (with the unit test of the preview's difference image), so `mise run test:changed` and the gate run it when a story, an SDK header, the
renderer, the design root or the machines canvas changes.

## Reference canvas

One renderer: the story calls the real `dk_canvas` table, and every call goes to the machines page canvas (`services/machines/src/native_page/canvas.rs`)
driven by the production page path (`draw_page`), compiled for the host. Only the surface under it is the host's (`src/surface.rs`): the draw
routines of the firmware over the page bitmap, with the digikit font in place of the ROM fonts (`src/font.rs`, shapes and metrics from
`sdk/design/sets/digikit/fonts`; the widths are the firmware's, the letter shapes ours). `src/screen.rs` is the display, of the `[screen]` size of the
device file, that the page bitmap is composited on; a page canvas sits at its place on the screen (25, 11) with the area around it dark.
Because the text is our font, the letter shapes in goldens are not the device's: layout and metrics are.

## Adding a story

Write a function in the story file of its component, `sdk/stories/<tier>/<component>.c` (`widgets/` or `components/`, the file named after the header's base name; a new component is a new file with a `dk_stories_<tier>_<component>` list), list it in that file's `stories[]` with a name `<component>-<state>` (letters, digits, '-'; the header's base name with hyphens), and for a new file add its list to `index.c` and the file to the sources of `tests/fixtures/modules/design-stories/module.toml` (`check-stories` fails a file missing from either). `mise run stories:update`, look at the new PNGs. Every public
component (each `sdk/include/dk/ui/widgets/<name>.h` and `sdk/include/dk/ui/components/<name>.h`) needs at least one contract story: mark it with the component's name as the third field,
`{"tune-contract", tune_contract, "tune"}` (0 for the others). `tools/nx/check-stories.mjs`, a command of `patchkit:repo-check`, reads the components from the headers and fails one without a contract story.
Only contract stories run on the device. A story gets a glyph with `dk_story_glyph("widget/knob")` (any glyph of the default set on the host). The device viewer links only the glyphs its sources name, so a glyph a story draws needs a row in the table of `dk_story_glyph` in `tests/fixtures/modules/design-stories/src/design_stories.c`; `tools/nx/check-stories.mjs` fails a story glyph with no row.
`check` also fails on a `--story` that names no story, on a golden whose story is gone, and on an image of another size than its golden.

## On the device

`tests/fixtures/modules/design-stories` (module `test/design-stories`) draws the same C sources on the real `dk_canvas` of a full-screen view, and its device test compares the screen with the goldens: exact outside
the text boxes, which differ in letter shapes (the device draws the firmware font). See its README. It is the on-device half of the canvas contract tests (docs/design/design-system.md sections 8 and 12).
