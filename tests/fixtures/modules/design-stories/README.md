# test/design-stories-<section>

The viewer is one module per section of the catalogue (the tier of a contract file: `test/design-stories-widgets`, `test/design-stories-components`), because a module image is limited to 131072 bytes and one module with every story was at 130980. All sections are built from the same viewer source (`src/design_stories.c` here); a section is the directory `tests/fixtures/modules/design-stories-<tier>/` with its `module.toml` (the contract files of `sdk/stories/<tier>`, its `contracts.c`, `run.c`, `gather.c`) and its `section.c` (the list of the section and the glyph rows its stories draw). A new tier with contract files is a new directory of the same shape; `check-stories` fails a section without one. Sizes of the DN2 `.dkm`: widgets 57440, components 88860 bytes.

A tool fixture (`.dkm`, loaded from the card, no DSP) that draws the stories of [`sdk/stories`](../../../../sdk/stories) on the **real `dk_canvas`** of a full-screen view (`dk_ui_view_open`). It is the on-device half of the canvas contract tests ([design system](../../../../docs/design/design-system.md) sections 8 and 12): the host reference canvas draws the same story into a golden, and the device test compares the two.

The stories are the C sources of the host runner (`packages/dkstories`): a section compiles only the contract story files `sdk/stories/<tier>/<component>.contract.c`, `<tier>/contracts.c`, `run.c` and `gather.c` (listed in its `module.toml`, kept equal to the files by `check-stories`): one source, no copy. The view clears the screen, draws a contract story (`dk_story_section`: the stories marked as the contract of a component) in a box (`dk_canvas_sub`) at (25, 11) where the golden has the machines page canvas (99 x 53) and writes `n/N name` in the strip above it (rows 0 to 7). A screen story (`DK_STORY_SCREEN`, for a component that places itself on the screen) is drawn on the view's whole canvas with no label, and compared over the whole screen. The fixture's SETTINGS row is **STORIES**.

Keys: RIGHT and DOWN show the next story, LEFT and UP the previous one (they wrap), NO closes the view. Any encoder steps the stories too (a clockwise turn forward, counter-clockwise back): the view takes keys and turns through the desc's one `input` callback (`dk_input_event`).

## Look at it

```sh
mise run dk:dev -- --module test/design-stories-components --device dn2 --no-panel --keys 'shot:first,tap:RIGHT,wait:300,shot:second'
mise run dk:dev -- --module test/design-stories-components --stop
```

The module is a tool: it goes on the card and `--module` opens its SETTINGS row (the last of the list; `menu:last` reads the menu state and presses DOWN until the last row is selected) before the keys of `--keys` run. The frames are written to `out/runs/devreload/<dev>/` (`first.png`, `second.png`).

## The device test

`pnpm nx:pilot run design-stories-<section>-tests:test-device` (`design-stories-<section>/tests/zero/<section>.device.test.ts`, one file per section, the body shared in `tests/section-test.ts`; DSP zero). Each section runs alone, so a change to a widget story selects the widgets section only. For each contract story of the section it selects the story with the command 0x0f (a body byte), waits for a frame of it, reads the screen and compares the page rectangle (the whole screen for a screen story) with `sdk/stories/golden/<device>/<story>.png`:

- Outside the text boxes of the story the pixels must be equal: fills, frames, glyphs, blits and the place of every text.
- Inside a text box the pixels are not compared one by one (the device draws the firmware font, the golden ours; the widths are the same, a few corner pixels of the letters differ). The box must have the same ink rows (rows with a lit pixel, rows with a dark one) and the same first and last lit column as the golden, so a text one row high or low, or a column off, fails.
- The text boxes come from the fixture: a recording canvas over the box records the box (x, y, measured width, 8 rows for the small font and 17 for the large one: the box and the rows the firmware draws its glyphs below it) of every `text` and `text_in` call of the story, and the command reports them.
- The strip above the page holds the fixture's label and is not compared.

The box cuts a story to the page canvas (99 x 53), with the whole-character rule of `dk_canvas_sub`.
