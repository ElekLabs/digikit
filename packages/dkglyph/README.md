# dkglyph: glyph authoring

Glyphs are 1-bit pixel icons and animated value glyphs (knobs, switches, waveforms) kept as source files in the SDK design root `sdk/design/`. The tool builds frames from them, checks them and shows them in a preview that reloads when a glyph file changes. It has no device integration; patchkit turns its JSON into C for the module build (below).

## The design root and its sets

The design root holds what every set shares; each set is a folder under `sets/`:

```text
sdk/design/
  design.toml         default_set = "digikit"
  tokens.toml         [sizes] classname = [w, h], [margins]  (shared by every set)
  catalogue.toml      [[glyph]] id, group, v1 = true|false, note  (the ids every set provides)
  sets/digikit/
    set.toml          name, title, description
    STYLE.md          drawing rules
    glyphs/widget/knob.glyph.mjs
    fonts/digits.glyph.mjs
```

The default set must provide every catalogue id (`check` reports a missing id as an error). Another set may be partial: its missing ids are reported as coverage. `glyphs/` is required in a set; `fonts/` is optional.

Every `glyphs/**/*.glyph.mjs` of a set is a glyph. Its id is the path under `glyphs/` without the suffix (`widget/knob`) and its group is the first path segment. Every `fonts/**/*.glyph.mjs` is a font glyph with the id `fonts/<path>` (`fonts/digits`). A file exports a definition as `default`; `glyph()` from `@digi/dkglyph` only types it. `draw` functions get a `Raster` (`px line rect frame circle arc poly plot invert flipX flipY blit`). Angles in `arc` start at the right and grow clockwise on the screen. `plot` takes `dotted: true` in its box for a secondary copy of a curve (even columns, no joins). One broken file shows as an error and never stops the rest of the set.

Size is `[w, h]` or the name of a class in `tokens.toml`. `[margins]` in `tokens.toml` gives the empty outer ring in px per class (missing class: 1) that `check` expects of an invertible glyph. Common optional fields: `title`, `tags`, `invertible` (default true: the glyph is meant to be shown inverted on a selection bar).

### Static

```js
export default { size: [3, 3], pixels: `
  ###
  #.#
  ###
` };
// or: draw(p) { p.plot((t) => Math.sin(2 * Math.PI * t), { x0: 1, y0: 1, w: 13, h: 7 }); }
```

### Value

```js
export default { size: 'knob', range: 'unipolar', frames: 25, draw(p, v) { /* v in [0,1], bipolar: [-1,1] */ } };
```

The frames are sampled evenly over the range; equal neighbours merge and `valueMap` says which kept frame each sample uses.

### States

```js
export default {
  size: [13, 7],
  states: ['off', 'on'],
  draw(p, i) { /* state i */ },            // or pixels: ['...', '...'] per state
  transition: { frames: 3, pairs: [['off', 'on'], ['on', 'off']], draw(p, from, to, t) { /* t in (0,1) */ } },
};
```

`pairs` (state names, from to) limits the transition frames to those pairs; without it every ordered pair is built. An unknown state name in `pairs` is an error in `check`.

## The digikit font

`fonts/small.glyph.mjs` and `fonts/large.glyph.mjs` are states glyphs with one state per printable ASCII character (0x20 to 0x7e), named by the character; the cell is as wide as the widest glyph and as high as the font's glyph box. The large font scales the shapes of the small one (`fonts/small-shapes.mjs`), so there is one drawing. `fonts/metrics.mjs` holds the stock metrics: the width of each character, the box height and the spacing, measured from the ROM font headers of every device's current image (identical; docs/findings/206-digikit-font-metrics.md). A font glyph (tag `font`) may have blank frames (the space). `glyphs:font` writes the data files `sdk/include/dk/ui/metrics/font_metrics_values.inc`, `font_widths_small.inc` and `font_widths_large.inc` from the metrics (`glyphs.mjs font data -o DIR`); the hand-written `font_metrics.h` includes them; `glyphs.mjs font json` prints them for the story runner, which draws the shapes and measures with the widths.

## Commands

From a clean checkout (`pnpm install` once). ROOT is a design root and defaults to `sdk/design`; `--set NAME` picks a folder under `sets/` and defaults to `default_set` in `design.toml`. `check` without `--set` checks every set and prints a line per set.

```sh
mise run glyphs                                   # no arguments: live preview of the default set (same as glyphs:dev)
mise run glyphs:dev [--set NAME] [--module DIR] [--no-open] [--port N]   # live preview
mise run glyphs:check [--set NAME] [--module DIR] # errors, warnings, coverage; exit 1 on errors
mise run glyphs:sheet [--set NAME] [-o PNG]       # contact sheet, default out/glyphs/<set>.png
mise run glyphs:json [--set NAME] [--module DIR]  # the built set as JSON on stdout (what dev serves)
mise run glyphs:font                              # regenerate sdk/include/dk/ui/metrics/font_metrics.h from fonts/metrics.mjs
```

### Module overlays

A module folder may hold its own glyphs as `glyphs/<family>/<name>.glyph.mjs`; the id is the path under that `glyphs/` folder, as in a set. `--module DIR` (on `check`, `json` and `dev`) resolves the set with those glyphs laid over it: a module glyph replaces the set glyph of the same id, and a new id is added (`loadOverlay(set, moduleDir)` in the API; each glyph's `origin` is `set` or `module`). A parameter resolves its own glyph id, then the module overlay, then the default set.

`check` reports as errors an override that changes the replaced glyph's size, its kind (static, value, states), a value glyph's range, or a states glyph's state names or their order. A new id must use a size class from `tokens.toml`; it is listed as an `info` line (module-local glyph). Build errors in module files are errors as in a set.

```sh
mise run glyphs:check --module modules/<kind>/<author>/<name>
```

The preview and every command run from the worktree you are in. A ROOT other than `sdk/design` goes after the options with `node packages/dkglyph/cli/glyphs.mjs COMMAND ROOT`.

Helper modules (any non-`.glyph.mjs` file in the set that glyph files import) are allowed; `dev` rebuilds the set in a fresh process, so helper edits reload too.

`check` prints one line per message and then the totals:

```text
digikit: 3 glyph files, 3 built, 0 errors, 3 warnings
coverage: 0 of 0 catalogue entries have a file
```

Errors: pixel rows not matching the size, draws outside the raster, duplicate ids, fewer than 2 value frames, an empty frame, a glyph that fails to load. Warnings: an invertible glyph touching its 1-pixel outer margin, a glyph missing from `catalogue.toml`. Coverage lists catalogue ids without a file, v1 ones first.

`dev` prints the local URL (opened in the browser unless `--no-open`). The page shows the set by group at 1x to 8x with optional pixel grid and inverted look, animates value and states glyphs, and has a detail panel (16x view, frames, value slider, state buttons with transitions, check messages) plus a mock 128x64 screen with a parameter page and a menu row. The mock layout is in `preview/layout.ts` and is a placeholder until measured. Editing any file in the set reloads it without a page refresh. `GET /set.json` returns the built set.

`json.ts` also writes the set as JSON (`setJson`, `glyphJson`; no Node or canvas imports): per glyph `frames` are hex strings of `w*h` bits, row-major, MSB first, and `origin` is `module` for a glyph of the module's own `glyphs/` folder (with `--module`) and `set` otherwise. The dev preview tags `module` glyphs.

### C output

Patchkit runs `glyphs.mjs json --module DIR` for every module build whose sources include `dk_glyphs.h` and writes `dk_glyphs.h` and `dk_glyphs.c` from it (`packages/patchkit/src/build/glyphs/`): `extern const dk_glyph dk_glyph_<family>_<name>` per glyph, with the type in `sdk/include/dk/design/glyph.h`. A glyph is at most 32 rows high; its frames are one `uint32_t` per column, bit 31 is row 0 (the firmware Bitmap layout). Transitions of a states glyph are not exported yet.

The browser and desktop module build makes the same JSON in its compile worker: `glyphJsonOf(memorySource(tree), designDir, { module })` from `@digi/dkglyph/build` reads the design root and the module's `glyphs/` from the build tree instead of the disk (`FileSource` in `source.ts`; `nodeSource` is the disk one the CLI uses). A `.glyph.mjs` runs as a `data:` module whose relative imports are rewritten to the helpers' `data:` URLs, so helper files need relative `./` or `../` imports with an extension and no cycles.
