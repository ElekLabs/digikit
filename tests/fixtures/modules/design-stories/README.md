# test/design-stories

A tool fixture (`.dkm`, loaded from the card, no DSP) that draws the stories of [`sdk/stories`](../../../../sdk/stories) on the **real `dk_canvas`** of a full-screen view (`dk_ui_view_open`). It is the on-device half of the canvas contract tests ([design system](../../../../docs/design/design-system.md) sections 8 and 12): the host reference canvas draws the same story into a golden, and the device test compares the two.

The stories are the C sources of the host runner (`packages/dkstories`, listed in `module.toml`): one source, no copy. The view clears the screen, draws a contract story (`dk_story_contracts`: the stories marked as the contract of a component) on a translated canvas at (25, 11) where the golden has the machines page canvas (99 x 53) and writes `n/N name` in the strip above it (rows 0 to 7). The fixture's SETTINGS row is **STORIES**.

Keys: RIGHT and DOWN show the next story, LEFT and UP the previous one (they wrap), NO closes the view. Encoders step the stories later, when the `dk_input_event` of milestone A exists.

## Look at it

```sh
mise run dk:dev -- --module test/design-stories --device dn2 --no-panel --keys 'shot:first,tap:RIGHT,wait:300,shot:second'
mise run dk:dev -- --module test/design-stories --stop
```

The module is a tool: it goes on the card and `--module` opens its SETTINGS row (the last of the list; `menu:last` reads the menu state and presses DOWN until the last row is selected) before the keys of `--keys` run. The frames are written to `out/runs/devreload/<dev>/` (`first.png`, `second.png`).

## The device test

`pnpm nx:pilot run design-stories-tests:test-device` (`tests/zero/design-stories.device.test.ts`, DSP zero). For each contract story it selects the story with the command 0x0f (a body byte), waits for a frame of it, reads the screen and compares the page rectangle with `sdk/stories/golden/<device>/<story>.png`:

- Outside the text boxes of the story the pixels must be equal: fills, frames, glyphs, blits and the place of every text.
- Inside a text box the pixels are not compared (the device draws the firmware font, the golden ours; the widths are the same). A box the golden has ink in must have ink on the device.
- The text boxes come from the fixture: its translated canvas records the box (x, y, measured width, 8 rows for the small font and 15 for the large one) of every `text` and `text_in` call of the story, and the command reports them.
- The strip above the page holds the fixture's label and is not compared.

A story must stay inside the page canvas (99 x 53): the translated canvas moves coordinates and does not clip to the rectangle.
