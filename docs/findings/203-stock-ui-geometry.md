# Stock UI geometry: fonts, lists, scrollbar, parameter cells, dialogs (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read once, **[O]** open, **[C]** corrects an earlier claim. A study read the paint functions (`fw.py decomp/disasm`, FontData headers from `out/sections/*/section_3_MAIN_OS.bin`, base `0x40000400`); a second agent then re-read the same bytes, re-decompiled the DN2 paints and diffed them against DT2 after masking only absolute addresses. Where the two differ, this file takes the verified value. Addresses are DT2 1.17 unless a device is named. Companion to [188](188-stock-ui-components.md) (components) and [198](206-digikit-font-metrics.md) (font widths). The SDK values in `sdk/include/dk/ui/metrics/` cite the sections below.

All three screens are 128 x 64 (`[screen]` in `devices/*.toml`). The DN2 paints equal the DT2 paints (same constants, 0 differing lines after masking addresses) for the compact list, the settings lists, the scrollbar, the parameter cell, the page dots, Confirm, Message, MultiChoice, Progress and the overlay base **[V]**; the ST paints are strict-hash equal for the lists and the scrollbar, and its VMV paint constants were read **[V]**. Only the fonts and bitmaps they point at differ.

## 1. Coordinates and fonts

- The firmware Bitmap counts y UP from the screen bottom. Rectangle calls (`fill 0x401131ae`, `outline 0x40112e7c`, `invert 0x401132c0`, hline `0x40112660(bmp, x0, y, x1, colour)`) take y_up rows: screen row = 63 - y_up. Proven by the descender bit of 'p' and 'g' sitting in the lowest glyph bit and by the title at y_up 58 landing on the top rows. **[V]**
- **Text y is the baseline.** `0x40113a84` draws glyph data at base row `y - bearing` (`hdr >> 16`), most significant bit of each column first, so a font of height h and bearing b covers y_up rows y-b .. y-b+h-1. **[V] [C]** (the study took y as the bottom of the 6-row box).

| Font | DT2 FontData | DN2 | ST | h | bearing | glyph rows | box (clear/invert) | topmost glyph row on screen |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| UI | `0x402a9be0` (object `0x44d2e6f4`) | `0x40294710` | `0x402aa114` | 6 | 1 | y-1 .. y+4; capitals y .. y+4 (5 rows); descender row y-1 | y-1 .. y+5 (7 rows) | 59 - y |
| narrow | `0x402a7170` (object `0x44d2e70c`) | `0x40291ca0` | `0x402a76a4` | 5 | 0 | y .. y+4 | y .. y+4 (5 rows) | 59 - y |
| large | `0x402a764c` | `0x4029217c` | n/a | 15 | 2 | y-2 .. y+12; 'H' is 9 rows y .. y+8 | y-2 .. y+14 (17 rows) | 51 - y |

  Headers read from bytes: UI `00000003 00010006`, narrow `... 4 / 5`, large `00020 00f`. **[V]** The large font's use in a paint is unresolved **[O]**; its 17-row box equals the knob box. Glyph widths and the 1 px spacing are in finding 206.
- `draw_box 0x40113fd4(bmp, font, x, y, align 0/1/2 = left/centre/right, mode, text...)` first CLEARS the box, then draws; mode 1 inverts exactly that box, mode 2 one column wider on the left. **[D]**
- `draw_fmt 0x40113dc8(bmp, font, x, y, flags, fmt...)`: flag 2 centres on x, 4 right-aligns at x, 0x10 clears the text box with a 1 px margin (rows y-1 .. y+font height; the bearing is ignored), 0x08 clears, draws, then inverts that box, 0x20 centres on y using fh/2, 0x40 takes y as the top, 0x80 forces upper case. **[V]**
- **Which font where.** The font object `0x44d2e70c` is the NARROW font, not the UI font: Message (ctor field 0x19), MultiChoice (field 0x35), Popup (field 0x16), the off-cell short name in the page paint (`0x4006b0b0`) and the BANK strip of SampleListView use the 5-row narrow font. Lists, titles, Confirm (field 0x1e) and Progress (0x20) use the 6-row UI font. DN2 objects `0x44508ef8` (narrow), `0x44508ee0` (UI); ST `0x443db230`, `0x443db218`. **[V] [C]** Cell labels and values use the narrow font (section 6).

## 2. Text rules

- Alignment: left by default; centre = x - width/2 (toward zero for negative widths); right = x - width. Width includes the 1 px spacing between glyphs. **[D]**
- Truncation is a hard cut: `0x4011477c(font, max_px, str)` returns the count of characters whose widths plus 1 px spacing stay within max_px; the first character that would overflow, and the rest, are dropped. No ellipsis. Confirm cuts its lines at 0x50 characters before layout. **[V]**
- Title strings: `set_title 0x4011083c` measures the head of the string: n = characters that fit 120 px (0x78). A string that fits stays; a longer one becomes ".." (two dots, read from bytes) plus the last n-2 characters, n in total. **[V] [C]**

## 3. Compact list (CompactVerticalMenuView), paint `0x40110970`, ctor `0x40110624`

Popout menus and most lists. Callers (MenuWithPopoutSideBarsView `0x40115f7a`) pass x0 0 (2 with a side panel), x1 0x7f (0x7d), y 0..63, pitch 8, title flag. **[V]**

- Rows = (63+1)/8 - title = 7 titled, 8 untitled. A title costs 8 rows (7 bar + 1 separator row, empty). **[V]**
- Title bar, rows 0..6: clear rows 0..6 over x 0..127; text centred on x 64, y_up 58, flags 2; columns x0 and x1 lit on rows 1..5 only (1-px rounded ends); then INVERT x0+1 .. x1-1 over rows 0..6. Capitals sit on rows 1..5 (one row below the bar top, not 0). **[V] [C]**
- Row k: the highlight spans rows `8 + 8k .. 8 + 8k + 6` (7 rows) when titled; the capitals sit one row inside from the top (rows +1..+5), a blank row above and the descender row below. **[V] [C]** Pitch 8 leaves a 1-row gap.
- Text x = x0 + 1 (+5 with check marks, drawn 5 px left at x0+1); max text px = w - 6s - 2 (-5 with checks), s = 1 when the scrollbar is shown. **[V]**
- Highlight (selected row): INVERT `x0 .. x0 + w - 6s - 1`, y_up row-1 .. row+5, full list width less the scrollbar and its gap. A cursor row that is not the selected one gets a 1 px outline of the same rectangle (`0x40112e7c`, corners kept). **[V]**
- The item draw function (value, icon) is called at the row's text origin; the compact list has no value column of its own. **[D]**
- Empty list: nothing in the stock paint; the digikit paint centres the descriptor's empty text at x 64, y 0x1c (a digikit choice). **[D]**

## 4. Settings lists (VerticalMenuView, VerticalSettingsMenuView), paints `0x4011a234`, `0x4011ad24`, ctor `0x40119f6c`

- 5 rows (Menu ctor argument), pitch 13. Row k text y_up = H-8-13k = 56, 43, 30, 17, 4. **[V]**
- Row bar: x 39 (0x27) .. 120 (W-8), 11 rows (y-3 .. y+7), so screen rows 0..10, 13..23, ... with 2 gap rows. Both lists invert the selected bar through `0x401132c0`, which first outlines it WITHOUT the four corner pixels (`0x40112f92`) and then fills the rectangle shrunk by 1: the four corner pixels of every bar are never inverted. The plain VMV outlines every unselected bar (colour 1) with `0x40112f92`, also without corners. VerticalSettingsMenuView draws no outline on unselected rows; its bar starts at min(value_x, 0x2a)-3 = 39. **[V] [C]**
- Text sits 3 rows below the bar top: box top 2 below, capitals 3 below (rows 3..7), 3 rows of room above and below. **[V] [C]**
- VMV: label x 54 (0x36), max 66 px (W-0x3e); the item draw function is called at x 42 (0x2a), y row-2. VSMV: label x 42, value at x W-0x1c = 100. The VSMV label width formula is unresolved (`(81-3) - max(81-100, 70-W)` gives 97 px at x 42, longer than the screen, so the value column clips it). **[V] / [O]**
- Left pane (shown only for a non-empty title): icon blit at (1, 1); title `draw_box(font, x 3, y_up H-8 = 56, left)`: clear box rows 2..8, capitals 3..7; a 1-px hline under it at y_up H-12 = screen row 11, x 3..36. **[V]**
- ST: same constants (paint `0x400feff0`; field offsets differ); DN2 pair `0x4011bba8` (VMV), `0x4011c698` (VSMV), ctor `0x4011b8e0`. **[V]**

### Two inverts **[D]** (DT2 `0x401131ae` and `0x401132c0`; DN2 `0x40114b22` and `0x40114c34`; ST `0x400f7fb6` and `0x400f80c8`)

- The plain invert is the fill routine `0x401131ae` with colour -1 (a negative colour toggles; 1 sets, 0 clears): every pixel of the rectangle, corners in any order, clipped, nothing skipped. The compact list (paint `0x40110970` calls the fill and the outline `0x40112e7c`, never the wrapper) inverts its bar this way, square corners. **[D]** (read from the routines once; no second-agent byte check)
- The rounded invert is the wrapper `0x401132c0` (`cf.draw.fn.invert_rect`): it outlines the box with `0x40112f92` without the four corner pixels, then calls the fill on the box shrunk by 1. The settings lists, the sample and machine lists, the sampler and the main screen paint their bars through it (58 call sites, read from the callers of the DT2 image). **[D]**
- The wrapper is only right for a box 3 or more wide and high: at 2 the outline and the shrunk fill cancel and nothing flips, at 1 the outline strays one pixel outside the box on each side (read by simulating the routines). The digikit canvas offers the plain invert only (`invert_rect` = the fill routine); a component that wants the rounded look asks for it in its style (`round`). **[D]**

## 5. Scrollbar `0x401143f2(bmp, x0, y0, x1, y1, offset, visible, count)` (DN2 `0x40115d66`, ST `0x400f91fa`, strict equal)

- Strip width 5 (x1 - x0 + 1) in menus (argument x1-5), 4 in SampleList, MachineList and ModDest (x1-4); SoundSlot passes x1-6 .. x1-2. Shown only when rows < items (slot 0x48, `slt`). Nothing is drawn when the strip is shorter than 3 rows. **[V]**
- Order: clear the strip (colour 0); fill the inner columns x0+1 .. x1-1 over the full height with a checkerboard (`0x401134c0`, word 0xaaaaaaaa, flipped for each next column) = the track (3 columns of 5, 2 of 4); clear the thumb over the full width, then outline it (`0x40112e7c`, colour 1, corners kept). **[V]**
- Thumb, with count' = max(count, visible) and H the strip rows: `top = y_hi - (count'/2 + H*offset)/count'`, `bottom = top - (count'/2 + H*visible)/count' + 1`, integer division, so the size rounds half up. No minimum height: a thumb of 1 row draws one row, one that rounds to 0 draws 2 rows (`y2 = top + 1`). **[V]**
- The list text rectangle is 6 px narrower (1 px gap + 5 strip). **[V]**
- Sample-list strips: Sample x+w-4, y 0..H-11; Machine y 4..49; ModDest from its own rectangle; drawn after the rows, as in menus. **[V]**

## 6. Menu scroll window

Menu fields: [4] cursor, [5] window start, [6] row in window, [7] rows. Setter `0x40114f44(idx, mode)` with maxStart = max(0, count - rows): mode 0 scrolls minimally (row = clamp(idx - start, 0, rows-1)), mode 1 keeps the cursor row, mode 2 puts the cursor on the top row (start = min(idx, maxStart)); `0x40114bf6` clamps after a count change. Which mode each view passes is open. **[V] / [O]**

## 7. Parameter pages (knob grid), paint `0x4006b0b0`, cell `0x40069b8e`, dots `0x4006b02e`

- Grid 4 columns x 2 rows. Cell origin x' = 24 + 26c (the code passes 0x19 + 26c and the cell receives x-1); row y' = 27 (row 0) and 0 (row 1), the knob box bottom at y_up y'+7 = 34 / 7. **[V]**
- Knob box: 17 rows, screen 13..29 (row 0) and 40..56 (row 1), columns x'+1 .. x'+17, so its centre x'+9 is the label centre (finding 189 for the 17 rows). **[C]** The first reading, x' .. x'+16 with the centre one column left of the label, took the cell origin x' for the box's first column; the empty-cell measurement below (screen x 77..93 for x' = 76) and the padlock (x'+5 .. x'+13, centred in the box) both put it one column right. The stock picture of the plain knob is 19 columns, the box with one clear column at each side. digikit keeps the numbers once, in `sdk/decl/ui.toml` (`[knob_box]`). **[V]**
- Label and value: `draw_box(narrow, x'+9, y', centre, 0)`, rows y'..y'+4 = screen 32..36 (row 0) and 59..63 (row 1), 3 rows under the knob box. The value text replaces the name while the cell is peeked or selected. **[V]**
- Selection (default): INVERT x'-3 .. x'+21 (25 columns; ST x'-4 .. x'+22, 27 columns), rows y'+6 .. y'+24 (19 rows, screen 12..30 for row 0). Stock, measured on DT2 1.17: the last highlight row is 41 and the descender row of a lower-case value (g p q y j) is 42, outside it. **[V]** Design choice (Em, 2026-12-19; not stock, not [V]): digikit's own cell highlight is one row taller, 26 rows in all (25 x 26 pixels), so that descender row is drawn inside it; a row or cell box is `DK_PARAM_ROW_H` (26) high, and layout positions and the pitch stay on `DK_PARAM_LAYOUT_H` (25). Text, fonts, widths and the row pitch of 27 are unchanged. With descriptor flag 0x10 the label is inverted instead, rows y'-1 .. y'+5 (7); with param_11 the larger box y'-3 .. y'+5 (9 rows). **[V]**
- Unavailable cell: "off" bitmap blit at (x'+5, y'+11); with the view flag on but the cell off, `draw_box(UI, x'+9, y'+13, centre, "...")`; empty cell: the empty bitmap at (x, y), measured below. ST has no "off" path; its empty cell is the same outline as DT2 and DN2 (measured below), and it skips the label bar when the row has no knob. **[V] / [D]**
- Empty cell picture (DT2 1.17 and DN2 1.12, the same on both): a 17 x 17 dotted outline on the knob box (x'+1 .. x'+17, y'..y'+16 of the cell, so screen x 77..93 and y 13..29 for column 2 of row 0; x 106..122, y 40..56 on DN2 row 1). Lit pixels: the top and bottom edge at offsets 1, 3 .. 15 (8 each), the left and right edge at rows 1, 3 .. 15 (8 each); corners and everything else clear; no label bar. 32 pixels. **[D]** Measured once on the emulator (DSP zero, no module, default sample track): `mise run dk:dev -- emulator --device dt2 --keys 'tap:SRC,tap:SRC,shot:src2'` (the second SRC page, 3rd cell; also the 2nd and 3rd cells of FLTR page 2/2), read from `out/runs/devreload/dt2/src2.png` (4x, one sample per 4 x 4 block); DN2 on `tap:SRC,tap:SRC` (FM Tone 3/4, row 1 last cell). The bitmap bytes in RAM were not read. digikit draws it as `dk_param_empty_draw` (<dk/ui/components/param_row.h>).
- Empty cell on Syntakt 1.42 **[D]**: the same 17 x 17 dotted outline, pixel for pixel (top and bottom edges at offsets 1, 3 .. 15, left and right edges at rows 1, 3 .. 15, corners clear, no label), so no device data is needed. Measured once on the emulator (DSP cold, no module): `mise run dk:dev -- emulator --device st --keys 'tap:FLTR,tap:FLTR,shot:fltr2'` ("Multi-mode Filter (2/2)", 6 empty cells; the outline of row 1 cell 2 is at screen x 51..67, y 40..56), read from `out/runs/devreload/st/fltr2.png`.
- Unavailable ("off") cell on DT2 1.17 and DN2 1.12 **[D]**: the cell paint takes the off path when the code's type word (RAM row `0x4293c040 + 0x44 code`, word 0, read with `FUN_4003b548`) has bit 1 set and the view byte at `+0x268` (`FUN_4005ab0e`) is clear. Read from the running DT2: the codes with bit 1 are 23 (Micro Timing, `uTM`), 24 (Trig Condition, `COND`) and 33 (Trig Fill, `FILL`); the byte is set by `FUN_4005ab18(view, 1)` from key handlers (a trig held, not traced **[O]**). The picture is a padlock, shown on the "Trig Parameters (1/2)" page (`tap:TRIG`, no trig held) in the FILL and COND cells, the label kept: a lock 9 pixels wide and 10 rows high at screen x 81..89, y 43..52 for the FILL cell (column 2 of row 1, x' = 76, knob box x 77..93, y 40..56), that is 4 columns in from the knob box's left edge (x' + 1 = 77; the lock starts at x' + 5, centred in the 17 columns) and 3 rows below its top. [C 2026-12-23] Checked again: 4 is right. Shackle: the top row has 5 pixels (columns 2..6), the 3 rows under it one pixel at columns 1 and 7; body: a full 9-pixel row, 4 rows with pixels at columns 0 and 8, a full 9-pixel row; a one-pixel keyhole at column 4 in the 2nd and 3rd body rows. Identical on DT2 and DN2 (`mise run dk:dev -- emulator --device dt2 --keys 'tap:TRIG,shot:t1'`, and dn2; `t1.png`, one sample per 4 x 4 block). The "..." variant (view byte set, argument 8 zero) was not reached and stays **[O]**; so does what sets the byte. digikit draws the padlock as `dk_param_off_draw`, the state `DK_CELL_UNAVAILABLE`.
- FX tab: cleared rectangle x 0..14, screen 13..36 (15 x 24), text centred at x 7, y_up 0x24, 1-px outline; paint `0x40074d88`. **[D]**
- No page title and no stock hint or footer strip on parameter pages (finding 188 section 3); absence cannot be shown statically. **[O]**
- Page dots `0x4006b02e(view, bmp, count, current, pitch 7)`, only for count > 1: column x 125..127; y_up of page i = count*7/2 - 7 + 30 - 7i (page 0 on top); the current page is a 3 x 3 fill (y-1 .. y+1), the others one pixel at (126, y). For count 2 the dots sit on screen rows 33 and 40. **[V]**

## 8. Dialogs

Centred overlays. The box CLEARS the outer rectangle, then outlines (colour 1, `0x40112e7c`, corners kept) one pixel inside it, leaving a 1 px clear margin. No title bar and no icons. Rectangles are INCLUSIVE on both ends, so a nominal width w covers w+1 columns. **[V] [C]**

| Dialog | Box | Text | Source |
| --- | --- | --- | --- |
| Overlay base (Message, Progress) | x 64 - w/2 .. 64 + w/2, y_up 31 - h/2 .. 31 + h/2 | none | `0x40118bb0` **[V]** |
| Message | 80 x 27 (81 columns), grows to max line px + 20, capped (0x3d - 5) * 2 = **112** (field 0x16 = 5) | 2 lines centred at x 64, y_up 34 and 24 (pitch 10), narrow font; auto-closes on the counter at +0x68 | ctor `0x401163b6`, paint `0x40116272` **[V] [C]** |
| Confirm | w = 2 * floor(tw/2) + 21 columns: x max(54 - tw/2, 0) .. min(74 + tw/2, 128); rows 17 (one line, h 16) or 27 (two lines, h 26) | UI font; line 1 y_up h/2 + 21 (29 or 34), line 2 37 - h/2 (24); YES/NO are keys, no button row | `0x40111234`, ctor `0x4011139a` **[V]** |
| MultiChoice | w = 11 + max px, h = 9 + 13 x lines, NO minimum (the ctor overwrites the 64 x 32 overlay defaults) | narrow font, centred x 64; param_5 = 0 is the HORIZONTAL layout (one line, step = px + 4 + the font's default char width), non-zero the vertical list, pitch 13; choice text drawn at y - 1; the chosen item inverted at x cx - tw/2 - 2 .. cx + tw/2 + 2, y_up line - 3 .. line + 5 (9 rows) | `0x40116b1e`, paint `0x4011693c` **[V] [C]** |
| Popup | h = 20 (27 with pips) + (lines-1) x 9, w = max px + 20, centred on y_up 32 | narrow font, pitch 5 + 4 = 9 (not 10); optional bitmap at (x_left, top - 14); pips: up to 4 cells, 5 x 5 at pitch 8, filled for elapsed, outlined for remaining, starting 16 px left of centre | `0x40118cb0` **[V] [C]** |
| TextWindow | w +0x64, h +0x68, centred on (64, 32), clamped to the screen | line gaps inferred | `0x4011983c` **[O]** |

Dialogs on DN2 are identical (Confirm `0x40112ba8`, Message `0x40117be6`, MultiChoice `0x401182b0`, Overlay `0x4011a524`). The ST dialog font objects were read (Message narrow, Confirm UI) but its dialog paints were not re-read. **[V] / [O]**

## 9. Progress bar `0x401194cc` (DN2 `0x4011ae40`)

Sized as Message (80 x 27, wider to title px + 20), margin 5. The UI-font title is drawn at x = 64 - w/2 + 5, 5 rows below the box top. The bar starts at x = 64 - w/2 + 5, is w - 10 (+1 column) wide and 7 rows high at y_up 23..29 (screen 34..40): a frame outline (colour 1), then a fill x0 .. x0 + n over the same 7 rows, so it overwrites the frame rows. n = floor((w-10) * current / max), clamped, at least 1 column, 0 for a zero max. The indeterminate mode draws animated pips instead. **[V]** The stock firmware has no other bar and no value-meter class; absence of a hint strip or meter cannot be shown statically. **[O]**

## 10. Open

- Toast position: the set side (`0x4005b23a`, string +0x48, timer +0x4c) is known, no paint function was found by xref or body search. **[O]**
- Which scroll mode (section 6) each view passes; the VSMV label width; the ST "unavailable" outline; the ST dialog paints; the TextWindow gaps; use of the large font. **[O]**
