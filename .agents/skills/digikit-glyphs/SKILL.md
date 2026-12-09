---
name: digikit-glyphs
description: Draw, check and preview 1-bit digikit glyphs (icons, knob tiles, animated value and state glyphs) as .glyph.mjs files under the SDK design root sdk/design, with mise run glyphs (preview) and glyphs:check, glyphs:sheet, glyphs:json. Use for new glyphs, glyph sets, redrawing a glyph, the glyph STYLE.md rules and the catalogue.
---

# digikit glyphs

Run every command from the repository root. Tool details: `packages/dkglyph/README.md`.

## Before drawing

Read, in full: `sdk/design/sets/<set>/STYLE.md` (the rules; follow them exactly), `sdk/design/tokens.toml` (size classes and margins, shared by every set), `sdk/design/catalogue.toml` (ids, groups, notes; the ids every set provides), and the accepted glyphs next to the one you draw, so it joins their family. The set is `default_set` in `sdk/design/design.toml` (now `digikit`); glyph files live in `sdk/design/sets/<set>/glyphs/<family>/`, fonts in `sdk/design/sets/<set>/fonts/`. Reuse the helper modules under `glyphs/` instead of copying code: `wave/shape.mjs` (`BOX`, `wavePlot`, `sine`, `tri`, `seeded`, `colPlot`), `filter/shape.mjs` (`baseline`, `lowPass`, `poly`), `env/node.mjs` (`node`), `play/arrow.mjs` (play-mode arrows). Only `*.glyph.mjs` files load as glyphs; any other `.mjs` in the set is a helper.

## Glyph file

`glyphs/<group>/<name>.glyph.mjs` exports one definition:

- static: `pixels` (rows of `#` and `.`) or `draw(p)`.
- value: `range` (`unipolar` or `bipolar`), `frames`, `draw(p, v)`; `v` is 0..1 or -1..1.
- states: `states` (names), `pixels` per state or `draw(p, i)`, optional `transition: { frames, pairs, draw(p, from, to, t) }`.

Common fields: `title`, `size` (a class name from `tokens.toml`), `tags`, `invertible`. `p` is a 1-bit raster with integer coordinates and no anti-aliasing: `px`, `line`, `rect`, `frame`, `circle`, `arc` (0 degrees is right, angles grow clockwise), `poly`, `plot(fn, box)` (`box.dotted` for a dotted copy, `box.period` for exact periods), `invert`, `flipX`, `flipY`, `blit`. Prefer `pixels` grids for 9x9 icons; use geometry for curves and value glyphs.

## Loop

1. Write or edit the glyph file. Add its id to `catalogue.toml` if it is new.
2. `mise run glyphs:check` (every set; `--set NAME` for one): fix every error and warning in your files.
3. `mise run glyphs:sheet [--set NAME] -o <png>` and read the PNG; for a closer look, `mise run glyphs:json [--set NAME]` gives every frame as packed bits.
4. Judge at 1x and enlarged: readable from its silhouette, clean 1 px strokes, smooth frames, same weight as its neighbours. Repeat.

`mise run glyphs` (no arguments, same as `glyphs:dev`) opens a browser preview, served from the worktree you are in, that updates when any file in the set changes: scale, pixel grid, inverted look, value slider, state buttons, and a 128x64 mock screen.

## Module glyphs

A module draws its own glyph in `<module>/glyphs/<family>/<name>.glyph.mjs` (for example `modules/<kind>/<author>/<name>/glyphs/play/mode.glyph.mjs`). The id is the path under that `glyphs/`. Same id as a set glyph: it replaces it and must keep its size, kind, a value glyph's range, and a states glyph's state names in order. New id: it is added and must use a size class from `tokens.toml`. Check with `mise run glyphs:check --module <module dir>`; `glyphs:dev --module <dir>` previews it.

## New set

Copy `sdk/design/sets/digikit/set.toml` to `sdk/design/sets/<name>/set.toml` and edit it, then draw glyphs under `sets/<name>/glyphs/` (ids are the catalogue's; fonts optional). A non-default set may be partial. `mise run glyphs:check --set <name>` must show full coverage before `default_set` in `design.toml` is flipped to it.

Glyphs are not yet drawn on the device: modules cannot use them until the SDK canvas has a bitmap call.
