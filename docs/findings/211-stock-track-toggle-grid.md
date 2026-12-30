# 211: the stock track toggle grid (CONTROL ALL CONFIG, COMPRESSOR ROUTING)

Stock screens that show every track as a numbered cell and switch something per track with the TRIG keys. DT2 1.17 has two: CONTROL ALL CONFIG ("SELECT AFFECTED TRACKS:", paint `ControlAllMenuView::vfunc_4` `0x4007a752`) and COMPRESSOR ROUTING (`CompressorRoutingMenuView::vfunc_4` `0x40079bc2`; page 1 "SELECT TRACKS:", page 2 the stereo send). The same paint draws the transpose config and the routing views (the footer text "TRG 1-16" has nine users). Both are reached with FUNC + FLTR (the KIT SETUP menu, `KitTrackSetupMenuView`), rows CONTROL ALL CONFIG and COMPRESSOR ROUTING. They are modelled by `dk_track_grid_draw` (`sdk/include/dk/ui/components/track_grid.h`, numbers in `sdk/include/dk/ui/metrics/track_grid.h`) and `TrackToggle` (`packages/dkcontrols`); no module uses them yet. Method: the paint decompiled, then one bounded emulator run on DT2 1.17 (about 14 minutes with the menu search) with frames of both screens, the cells toggled and track 1 made a MIDI track, compared with the story renders pixel by pixel. Rows count from the top of the screen (the firmware's y_up is 63 - y).

## Geometry **[D]** (code and frames agree; every non-text pixel of the CONTROL ALL CONFIG story and the bracket, dots and cell boxes of the page 2 story match the frames; a second check against image bytes is open)

- 16 cells in 2 rows of 8. A cell is 13 x 13 pixels at column 5 + 15 c, row 21 (row 0) and 37 (row 1): pitch 15 across, 16 down. The paint passes the cell's right and top-edge numbers (`x1 = 17 + 15 c`, `y_up 42` and `26`; box `x1 - 12 .. x1`).
- Number: the narrow font, centred on the cell (`x1 - 6`), baseline `y_up - 8`, so capitals on rows 4 to 8 of the cell. Cell k shows k + 1.
- ON: the number drawn, then the 13 x 13 box inverted with its four corner pixels untouched (`0x401132c0`). OFF: the number and a one pixel outline of the same box without the corners (`0x40112f92`). Corners dark in both.
- Unavailable: the 13 x 13 bitmap `0x44f35fa0` at the cell's top-left instead of number and outline: a ring with four pins. **It marks a MIDI track** **[D]** (track 1 set to the MIDI machine in the emulator shows it in cell 1 on both screens; the cell test is a 16-bit mask at `+0x552e` of the project data, `0x4003618c`). Control All and the compressor routing leave MIDI tracks out; a cell with the picture is not switched by its key (the handler does not test the MIDI mask, so the key toggles the hidden bit; not modelled **[D]**).
- Empty (unused slot, routing page 2 from the 4th cell on): bitmap `0x44f34a0c`, 13 x 13, the dotted outline: a pixel in every second column of the top and bottom rows (the 2nd, 4th ... of the 13) and every second row of the sides, corners clear; the same rule as the empty knob cell of finding 203 section 7 (`dk_dotted_frame_draw`) **[D]**.
- Title bar: finding 203 section 3 (the stock bar, text centred at 64, `y_up` 58). Subtitle: UI font centred at 64, `y_up` 48, capitals on rows 11 to 15.
- Footer: the text "TRG 1-16" at column 38, `y_up` 0 (capitals on rows 59 to 63), and to its right a 4 x 2 pad of 2 x 2 pixel squares at columns 74 + 3 i, rows 59 and 62 (`0x401131ae` at y_up 0 and 3), 11 x 5 pixels. Not centred, no dotted rule above it. **[C]** finding 188 and `metrics/strips.h` say the stock has no footer strip: these screens have one, fixed at those columns.
- Page dots: `0x401131ae` 3 x 3 square at columns 125 to 127 for the current page and a single pixel at column 126 for the other, rows 33 (page 1) and 40 (page 2) (current page y_up 30 and 23): the dots of finding 203 section 7, pitch 7, count 2. Drawn only by the routing screen; the control-all screen has one page and no dots.

## Page 2 of the routing screen **[D]** (geometry), **[O]** (meaning of the join)

- Cells 1 to 3 hold the text L, R and FX (narrow font, as the numbers) and switch the mask bits 16, 17 and 18 (`FUN_40034b5e(mask, k + 16)`); cells 4 to 16 are empty. A TRIG key switches `trig + 16 * page` (`vfunc_2`, `0x4007a214`).
- Label "IN" (UI font, left column 16) over L and R, with a bracket: a 19 x 3 piece at column 9, row 16: the top line 4 pixels long from column 10 and from column 23, and a 3-row side at columns 9 and 27 (`0x44f3613c`, drawn at `y_up` 45). It spans the first two cells less 4 columns on the left and 5 on the right (cells at 5 to 17 and 20 to 32). "SEND" (left column 32) over FX, no bracket. The two labels sit on rows 14 to 18.
- A 3 x 4 fill at columns 17 to 19, rows 25 to 28 (`0x401131ae(0x11, 0x23, 0x13, 0x26)`) joins L and R when the kit's parameter 0x94 is 0: then L and R switch together (the same handler writes both bits for the keys 16 and 17). Not modelled **[O]**: what parameter 0x94 is.

## Keys (`vfunc_2` of both views) **[D]**

- TRIG key down and not a repeat (`0x40114a28`; FUNC is not tested): toggle `key + 16 * page`; its release and repeats are swallowed. UP (id 0xb) and DOWN (0xe) on any down: page - 1 and + 1, clamped to 0 and 1, then repaint. YES and NO on a tap close the screen. The encoder clicks (ids 0x29 to 0x30) are swallowed.
- CONTROL ALL CONFIG's paint reads a project mask word (`FUN_40036fcc`); the routing screen's (`FUN_40034b5e`) holds at least 19 bits. The CONTROL ALL CONFIG key handler was not read; the keys above are the routing view's **[O]**.

## DN2 and ST

- DN2 1.12: `ControlAllMenuView::vfunc_4` `0x40074c86` has the same constants (cell loop `0x11`, `0xf`, `0x89`; rows `0x2a`, `0x10`; footer `0x26`; pad `0x4a`, `0x56`) **[D]**; its `CompressorRoutingMenuView` uses the same "TRG 1-16" text. Not captured on the emulator.
- ST 1.42: `0x4004b6ee`, same title, subtitle, cell geometry and footer, but with 12 tracks: row 1 draws 8 cells and row 2 draws 4 (cells 9 to 12) and **no empty places** after them **[D]**. `dk_track_grid_draw` draws an empty place for every cell past the caller's cells (the stock DT2 page 2 does); a Syntakt screen that wants the bare grid would need a state for "not drawn", not added until one is used **[O]**.

## Host reference canvas

**[C]** (2026-12-25, replaces "the goldens are one row above the frames"): `dk_canvas.text` takes the top of the 6-row text box, and the capitals of the UI font start one row down in it, on the host canvas as on the device (`canvas_map.c`: baseline y_up = 64 - y - 6; `metrics/font_boxes.h`). In the goldens the footer "TRG 1-16" (`DK_TRIG_HINT_Y` 58) has its capitals on rows 59 to 63, the rows of the stock frames: it sits on the last screen row, as stock draws it (y_up 0). **[D]** (golden pixels read; the frames were not captured again). The contract story runs on the device viewer.
