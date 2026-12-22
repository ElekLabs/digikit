# Stock geometry 2: side panels, check lists, search bar, bank overlay, tag selector, waveform (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read once, **[O]** open. Companion to [203](203-stock-ui-geometry.md) (same conventions: the firmware counts y UP, `y_up`; screen row = 63 - y_up; text y is the baseline; rectangles are inclusive; font boxes from 203 section 1) and to finding 204 (which instance has which panel). A study read the paints; a second agent re-read the image bytes (`out/sections/<image>/section_3_MAIN_OS.bin`, base `0x40000400`) and re-hashed every pair claim with `dossier`. Where the two differ, this file takes the verified value. "Row" means screen row (top-down) unless written `y_up`. Addresses are DT2 1.17; DN2 and ST addresses only where named. "Pair equal" = strict hash equal on the other device (same code, addresses masked), the standard of 203.

Argument orders read from the code: `vline 0x40112848(bm, x, y0, y1, c)`, `rect 0x401131ae(bm, x0, y0, x1, y1, c)` (c > 0 set, 0 clear, < 0 xor), `pixel 0x401124fc`, `hline 0x40112660`, `dotted hline 0x401127bc`, `dotted vline 0x401129d2(bm, x, y0, y1, c)` (pattern 0xAAAAAAAA: lit at y0 and every second pixel), `outline 0x40112e7c` (corners kept), `0x40112f92` (corner-less), `0x401132c0` (= `0x40112f92` plus an inner fill: **the four corner pixels are not touched**). Bitmap constructor `0x401124b6(this, w, h, data, mask)`; blit `0x40114168` (dest bit offset = y_up).

A fourth font, the **header font** (object `0x44d2e6ec`, FontData `0x402a9674`), has the UI font's header words and box (h 6, bearing 1); its width table differs only at the space (1 px, UI font 2 px) **[V]**. The search bar, the waveform header and its messages use it.

## 1. Side panels (MenuWithPopoutSideBarsView)

Constructor `0x40115f7a` (DN2 `0x401178ee`, ST `0x400fad82`), paint `0x40115c26` (DN2 `0x4011759a`, ST `0x400faa2e`), compact paint `0x40110970` (DN2 `0x401122e4`, ST `0x400f572c`): pair equal on DN2 and ST, so one geometry for all three devices **[V]**.

- Three CompactVerticalMenuView objects, y 0..63, pitch 8: the main list at x0 = 2 if `has_left` else 0, x1 = 0x7d (125) if `has_right` else 0x7f (127); the left panel x 0..43 (44 columns); the right panel x 67..127 (61 columns). Panels pass title flag 0, so they have **no title bar and 8 rows**. The SoundManager main list passes title 1 (7 rows plus the bar). With only a left panel the main list is x 2..127 **[V]**.
- **Opaque and full height.** The panel paint clears x0 .. x0+w-1 over rows 0..63 first: an open panel is a 44 x 64 or 61 x 64 block **[V]**.
- **The main list is covered, not shifted.** It is painted first at its fixed rectangle (x 2..125 with both panels); an open panel is drawn over it. A closed panel draws nothing but its tab **[V]**.
- **Open panel, separator and gaps** (full height): left open: column 44 clear, 45 lit (separator), 46 and 47 clear; the main list shows from column 48. Right open: separator at column 65, columns 66, 64 and 63 clear; the main list shows to column 62 **[V]**.
- **Tab ("there is a panel") on the screen edge**, drawn at every paint only if the instance has that side (`has_left` at +0x544, `has_right` at +0x545) **[V]**. Two columns are cleared over rows 29..33 (y_up 30..34, **2 x 5**); then the lit part is one apex pixel and a 3-pixel base (**1 px apex, 3 px base**), not a 2 x 3 notch:
  - closed left: column 0 lit full height except the cleared rows (the line is broken at rows 29, 30, 32, 33), column 1 clear; base column 1 rows 30..32, apex column 0 row 31 (points left, off screen). Closed right mirrors: line 127, base 126, apex 127.
  - open left: columns 45..46 rows 29..33 cleared first (so the separator is dark at rows 29 and 33), base column 45 rows 30..32, apex column 46 row 31 (points at the main list). Open right: base 65, apex 64.
- **Rows, text, highlight** are the compact list's (203 section 3) at the panel's x0 and width w (44 left, 61 right): pitch 8, highlight 7 rows (y_up y-1 .. y+5), a cursor row that is not selected gets the 1 px outline. Text x = x0 + 1 (+5 with checks). Highlight x0 .. x0 + w - 6s - 1 (s = 1 when the scrollbar shows): left 0..37 with a scrollbar and 0..43 without, right 67..121 and 67..127. Scrollbar 5 columns at x0+w-5 .. x0+w-1 (left 39..43, right 123..127). Max text px = w - 6s - 2 (-5 with checks): left 36 (42 without), right 53 (59) **[V]** (slots 34, 35, 37 at `0x4011059a`, `0x401105be`, `0x401105fc`).
- **Panel title:** none (title flag 0). A title bar exists in the class (flag +0x1b8, setter `0x4011083c`'s neighbour `0x401108f0`) and the PRESET POOL builder sets it on its main list; that no panel title string exists anywhere is not proven **[V]/[O]**.
- **Pair equality:** DN2 and ST are pair equal to DT2 for the constructor, the paint and the compact paint, so geometry, separators and the tab are identical. The ST left panel is "smaller" only as an item list (slot 42, 948 B against 1704 B in 204), not as a rectangle; the byte sizes were not re-read **[V]** (geometry) / **[D]** (sizes).

## 2. Check lists

Compact paint `0x40110970`; the checks flag is the byte at Menu +0x34 (slot 27 `0x40114d2a`), the checked test slot 25 `0x40114d6c`.

- Glyph: UI font character 0x1b, the 1-char string `1b 00` at `0x40229d55`, drawn at `0x40110d0a`. Width 4, columns `10 20 10 08` (three rows, y+1 .. y+3 above the baseline, low point in column 1: a check shape), identical on DT2 (`0x402a9be0`), DN2 (`0x40294710`) and ST (`0x402aa114`) **[V]**.
- Position: x = text x - 5 = x0 + 1 (columns x0+1 .. x0+4), one blank column, text from x0 + 6. On an untitled row 0 (baseline y_up 58) the glyph covers rows 2..4 of the 7-row bar (2 above, 2 below) **[V]**.
- Checked draws the glyph; unchecked draws nothing, but the 5 px indent stays (the list's checks flag reserves it, not the item) **[V]**. The highlight inversion runs after the glyph, so a selected checked row shows a dark check on a lit bar. The item's own draw function (value, icon) runs afterwards at the text origin **[D]**.

## 3. Search bar

`SoundManager::vfunc_31` `0x400ae28a` (DN2 `0x400a8366`, hash `5e5d3d9cedb0` equal) and `KitManager::vfunc_31` `0x40086814` (DN2 `0x40080d48`, hash `5f276f5f459e` equal), after the base paint and after the bank overlay, when the search string length is non-zero **[V]**:

- Clear x 0..127, rows 55..63 (9 rows, **at the bottom**); header-font `SEARCH: "%.12s"` left at x 0 and `FN+NO: CLEAR` right-aligned at x 127 (flag 4), both baseline y_up 0 (capitals rows 59..63); a 1 px rule, colour 1, at y_up 7 = row 56 over x 0..127. No inversion. Rows 57..58 are blank, row 55 blank above the rule. Strings at `0x4023f798` and `0x4023f7a8` **[V]**.
- It overpaints the bottom 9 rows of everything, including the last row of a titled list (highlight rows 56..62) and the last panel rows **[V]** (arithmetic).
- **No filter indicator** exists in either paint (no string, no glyph): an active tag filter shows only inside the left panel (the FILTER sub-list with checks) and in the list contents. The string FILTER (`0x402a1aec`) is a menu label used by `0x400aefe6` only. A negative over the whole firmware is not provable **[V]** (within these paints).
- **ST: none** (no `SEARCH: "%.12s"` or `FN+NO`; an unreferenced "ENTER SEARCH STRING" is not a paint). DN2 equals DT2 **[V]**.

## 4. Bank overlay ("SELECT PRESET BANK:", "SELECT KIT BANK:")

Same `vfunc_31`, drawn when the bank flag is set (`[0x59a]` in SoundManager, `[0x25bc]` in KitManager; otherwise the same code and immediates) **[V]**:

- Clear columns 17..110 (94), rows 13..57 (45); a 1 px outline one inside (corners kept) at columns 18..109, rows 14..56.
- Title narrow font, centred x 64, baseline y_up 39 (capitals rows 20..24): `SELECT PRESET BANK:` or `SELECT KIT BANK:`.
- Value large font, centred x 64, baseline y_up 24 (capitals rows 31..39): `BANK ALL` (bank < 0) or `BANK %c` with 'A' + bank, **no leading space** (the format pointer is one past the space byte at `0x40229e69`).
- Hint row at baseline y_up 13 (capitals rows 46..50): icon 1 is the 7 x 7 Bitmap `0x44f36f68` at columns 35..41, rows 45..51; icon 2 is the 8 x 5 Bitmap `0x44f35fc8` at columns 47..54, rows 46..50 (both **blitted bottom-up**, dest bit offset = y_up); then header-font `TRG 9-16` left at x 60. Keys per 204: TRIG 8 ALL, 9..16 A..H.
- DN2 pair equal. **ST: none** (no bank strings) **[V]**.

## 5. Tag selector (full screen, 3 x 6)

Paint `0x4010af2e` (DN2 `0x4010c8a2`, ST `0x400f08b6`; hash `73fb79eb3972` equal), constructor `0x4010b1ee`; 18 visible cells, 36 items **[V]**.

- The whole screen is cleared first (`0x40113700(bm, 0, -1)`). Scrollbar when items exceed 18: columns 123..127, rows 0..63, offset = window start, visible 18, count rounded up to a multiple of 18 (`0x401143f2`).
- Grid: column c = 0..2, row r = 0..5; item = window start + 6c + r (column-major; the window moves by 1 row, LEFT and RIGHT by 6, per 204).
- Cell box: columns 1+41c .. 39+41c (39), rows 11r .. 11r+8 (9); pitch 41 x 11 (the six boxes use rows 0..8, 11..19, ... 55..63). The third column ends at 121; column 122 is a gap before the scrollbar.
- Text: UI font, x 3+41c, baseline y_up 57 - 11r (capitals rows 2+11r .. 6+11r), cut to 35 px by `0x401148be`, so it ends before column 38+41c; the item draw function runs at the same origin. The tag text (32 max) comes from the long name table (204).
- **Tri-state** only for ids <= 31 (tags; `<SAVE>`, `<RESET>`, `<CLEAR>` have no box). `0x4010aed0` over the edited files' masks returns 1 (bit in no file), 2 (some) or 0 (all). None: **nothing drawn**. Some: **dotted top and bottom** (lit at the left column, then every second pixel, `0x401127bc`) with **solid sides** (`0x40112d24`), through `0x401130bc`. All: **solid 1 px outline**, corners kept (`0x40112e7c`). The state is the frame, never a fill.
- Cursor: XOR rect columns 2+41c .. 38+41c, rows 11r+1 .. 11r+7 (the inside, 37 x 7) for any item including commands; no outline.

## 6. Waveform / slice editor (ManualSliceEditorView, DT2 only)

Paint `0x4001c53a` (1144 B); bitmap renderer `0x4001bffc`; blit `0x4001a5e6` -> `0x401142e0`; peak columns `0x4001a456` (mono), `0x4001a4da` and `0x4001a55e` (stereo). **DN2 and ST have no such view and no stock waveform component**: no `LOADING WAVEFORM`, `NO SAMPLE SELECTED`, `SLICE %02d` or `ManualSlice*` string on either **[V]**. The view is the slice editor behind the sample slot; SamplerView (recorder, `0x40022c6e`) was not read **[O]**.

- **Labels** (narrow font, baseline y_up 0, rows 59..63): `START` x 5, `ZOOM` x 39, `POS` x 74, `END` x 105 **[V]**.
- **Status row** (narrow font, baseline y_up 50, rows 9..13): an icon at x 8 (object `0x44f365c8`, a frame-list object, not a plain Bitmap; the frame follows the global byte `0x4099d5d9`), `---` x 43, `---` x 77, `LOOP` x 103. All are static strings; it is a value row above the labels (`---` over ZOOM and POS, `LOOP` over END, the icon over START). Meaning and icon size **[O]**. The zoom strip clears this row when shown.
- **Header bar** rows 0..6, columns 0..126: clear; header-font text at baseline y_up 58 (capitals rows 1..5): `<` x 2, `SLICE %02d/%02d` (or `SLICE --/--`) x 8, `>` x 54, length `%d.%02ds` x 64 ((end-start)/48000 s, hundredths = remainder/480), right-aligned `%d` at x 125 (the selected marker's sample position: `[0x9d0]` 0 start, 1 end, 2 loop). Then the box is inverted with `0x401132c0`: **127 x 7 minus the four corner pixels** **[V]**.
- **Waveform bitmap 129 x 43** (ctor args 0x81, 0x2b at `0x4001be2c`), outline (1, 0, 128, 42). It is blitted by `0x401142e0(dest, src, dx 0, dy 6, sx 1, sy 6, w 0x80, h 0x3f)` from **source column 1**: **dest column = local column - 1** (bitmap column 0 is padding). The box is columns 0..127, rows 15..57 (local y 0..42 -> y_up 6..48). The mask covers only the bitmap, so the blit cannot overwrite the header **[V]**.
- **Peaks:** 126 columns, local x 2+i -> dest 1..126. Per column an (hi, lo) pair, a vertical line from centre + lo*gain/div to centre + hi*gain/div clamped to the band (gain +0x7e8, divisor +0x7ee, 0 means 0x7f). No axis, grid or centre line; a silent column is one pixel. Stereo (byte +0x7ec zero): centres rows 26 and 46, clamp +/-9; mono: centre row 36, clamp +/-19, gain doubled **[V]**.
- **Slice lines** (every start and end, the selected slice's too): local x = (pos - viewStart) * 126 / viewLen + 1 when the quotient <= 126, so **dest column = idx**; a clear vline over local y 1..41, then a **dotted** vline (`0x401129d2`) lit on **rows 56, 54, ..., 16** (21 pixels) **[V]**.
- **Selected range:** x clipped to local 2..127, local y 2..40 (rows 17..55), XOR through `0x401132c0` (corner pixels stay un-inverted); drawn before the lines and flags **[V]**.
- **Slice flags:** rows 17..23 (local y 34..40): **outer 6 x 7 including the marker column** (5 x 7 beside it), **inner clear window 4 x 5** (local y 35..39); the arrow is one column of 3 pixels (local y 36..38) plus an apex pixel (y 37) at window columns 3 and 4. The start flag hangs left of its line when local x >= 6, else right; the end flag hangs right when local x <= 123 (threshold 0x7b), else left **[V]**.
- **Loop marker** (when the loop value `[0x10]` is non-zero and idx <= 126): XOR dashed vline, dashes 3 rows long at pitch 4, local y 4..6, 8..10, ..., 36..38 (9 dashes) **[V]**.
- **Zoom strip** (flag +0x194): clear columns 0..127, rows 9..13, then a checkerboard thumb (`0x401134c0`, 0xAAAAAAAA, XOR): x0 = (viewStart * 128 / total) with bit 0 cleared, width = ((total / 2 + viewLen * 128) / total) | 1, minimum 3, right edge clamped to column 126 (x0 shifts left by the overshoot). No frame, no track **[V]**.
- **Playhead** (a voice plays, position in view): XOR vline at **screen column idx + 1**, idx = (pos - viewStart) * 126 / viewLen, rows 16..56 (y_up 7..47). Slice lines sit at dest column idx, so at one sample position the playhead is one column right of a slice line and sits on the peak column of the same index (peak i is at dest 1 + i) **[V]**.
- **Empty states:** `[0x198] & 0x7f == 0` shows `NO SAMPLE SELECTED`; else `[0x18c] == 0` shows `LOADING WAVEFORM...`; header font, centred x 64, baseline y_up 30 (rows 29..33). Header bar, labels and status row stay (drawn first); box, zoom strip, markers and playhead are skipped. A BgWorker ("Manual Slice Waveform Cache") fills the bitmap **[V]**.

## Table

| element | property | DT2 | DN2 | ST | address | confidence |
| --- | --- | --- | --- | --- | --- | --- |
| left panel | box columns x rows | 0..43 x 0..63 | same | same | `0x40115f7a` | [V] pair equal |
| right panel | box | 67..127 x 0..63 | same | same | `0x40115f7a` | [V] |
| main list with panels | x range | 2..125 | same | same | ctor | [V] |
| open left panel | separator / clear | 45 lit; 44, 46, 47 clear | same | same | `0x40115c26` | [V] |
| open right panel | separator / clear | 65 lit; 66, 64, 63 clear | same | same | `0x40115c26` | [V] |
| closed tab | clear / lit | 2 x 5 rows 29..33; apex row 31 (1 px), base rows 30..32 (3 px) | same | same | `0x40115c26` | [V] |
| panel rows | pitch / rows / title | 8 / 8 / none | same | same | `0x40110624` | [V] |
| panel text | x, max px | x0+1, w-6s-2 (-5 checks) | same | same | `0x401105be` | [V] |
| panel highlight | x range | x0 .. x0+w-6s-1 | same | same | `0x40110970` | [V] |
| panel items | list | per 204 | same | shorter (slot 42) | slot 42 | [D] sizes |
| check glyph | size / x | 4 x 3 at x0+1, text x0+6, rows 2..4 | same | same | `0x40110970`, `0x40229d55` | [V] |
| unchecked row | drawing | nothing, indent kept | same | same | `0x40110970` | [V] |
| search bar | box | columns 0..127, rows 55..63, rule row 56 | same | none | `0x400ae28a` | [V] |
| search text | font / x / baseline | header font, left 0 / right 127, y_up 0 | same | none | `0x400ae28a` | [V] |
| filter indicator | exists | no | no | no | none | [V] in these paints |
| bank overlay | box | clear 17..110 x 13..57, outline inset 1 | same | none | `0x400ae28a` | [V] |
| bank overlay | texts | title y_up 39 narrow; `BANK %c` y_up 24 large; hint y_up 13 | same | none | `0x400ae28a` | [V] |
| bank overlay | icons | 7 x 7 cols 35..41 rows 45..51; 8 x 5 cols 47..54 rows 46..50 | same | none | `0x44f36f68`, `0x44f35fc8` | [V] |
| tag selector | cell box | 39 x 9 at (1+41c, 11r) | same | same | `0x4010af2e` | [V] pair equal |
| tag selector | text | x 3+41c, baseline y_up 57-11r, 35 px | same | same | `0x4010af2e` | [V] |
| tag selector | none / some / all | no frame / dotted top, bottom + solid sides / solid outline | same | same | `0x4010aed0`, `0x401130bc` | [V] |
| tag selector | cursor | XOR inner 37 x 7 | same | same | `0x4010af2e` | [V] |
| tag selector | scrollbar | columns 123..127, rows 0..63 | same | same | `0x401143f2` | [V] |
| waveform | bitmap / box | 129 x 43, blit from source column 1 (dest = local - 1); box cols 0..127 rows 15..57 | none | none | `0x4001bffc`, `0x4001a5e6` | [V] |
| waveform | peaks | 126 columns at dest 1..126; stereo +/-9 at rows 26, 46; mono +/-19 at row 36 | none | none | `0x4001a456` | [V] |
| waveform | header bar | 127 x 7 minus 4 corners, rows 0..6 | none | none | `0x4001c53a` | [V] |
| waveform | slice line | dotted, lit rows 56, 54, ..., 16, dest column idx | none | none | `0x401129d2` | [V] |
| waveform | slice flag | outer 6 x 7 incl. marker column, inner window 4 x 5, rows 17..23 | none | none | `0x4001bffc` | [V] |
| waveform | loop marker | dashes 3 on / 1 off, local y 4..38 | none | none | `0x4001bffc` | [V] |
| waveform | zoom thumb | rows 9..13, checker, min 3 wide | none | none | `0x4001c53a` | [V] |
| waveform | playhead | column idx + 1, rows 16..56 | none | none | `0x4001c53a` | [V] |
| waveform | empty states | header font, x 64, baseline y_up 30 | none | none | `0x4001c53a` | [V] |
| waveform | status row | icon, `---`, `---`, `LOOP` at y_up 50 | none | none | `0x4001c53a` | [D] meaning [O] |

## Proposed named metrics (`sdk/include/dk/ui/metrics`, screen coordinates top-down, style of `list.h`)

- `side_panel.h` (`DK_PANEL_`): `LEFT_X` 0, `LEFT_W` 44, `RIGHT_X` 67, `RIGHT_W` 61, `H` 64; `MAIN_X_WITH_LEFT` 2, `MAIN_X1_WITH_RIGHT` 125; `ROW_PITCH` 8, `ROWS` 8 (no title; compact list rules of 203); `SEP_LEFT_X` 45, `SEP_RIGHT_X` 65, gaps 44, 46, 47 (left) and 66, 64, 63 (right); `TAB_CLEAR_ROWS` 29..33 (2 columns x 5 rows), `TAB_BASE_ROWS` 30..32, `TAB_APEX_ROW` 31; closed tab base column 1 / 126, apex 0 / 127; open tab base 45 / 65, apex 46 / 64; the open left separator is also dark at rows 29 and 33; `SCROLLBAR_W` 5. Text and highlight reuse the compact list metrics with the panel's x0 and w.
- `check_list.h` (`DK_CHECK_`): `GLYPH_W` 4, `GLYPH_H` 3, `X` 1 (from x0), `TEXT_X` 6, `INDENT` 5, `ROW_Y` 2 (first glyph row inside the 7-row bar).
- `search_bar.h` (`DK_SEARCH_BAR_`): `TOP` 55, `H` 9, `RULE_ROW` 56, `TEXT_X` 0, `HINT_X` 127 (right edge), `TEXT_BASE_Y_UP` 0, `MAX_CHARS` 12; header font.
- `bank_overlay.h` (`DK_BANK_`): `X` 17, `W` 94, `TOP` 13, `H` 45, `BORDER_INSET` 1; `TITLE_BASE_Y_UP` 39 (narrow, centred 64), `VALUE_BASE_Y_UP` 24 (large, centred 64), text `BANK %c` (no leading space); `HINT_BASE_Y_UP` 13, `HINT_TEXT_X` 60; `ICON1_X` 35, `ICON1_W` 7, `ICON1_H` 7, `ICON1_TOP` 45; `ICON2_X` 47, `ICON2_W` 8, `ICON2_H` 5, `ICON2_TOP` 46.
- `tag_grid.h` (`DK_TAGS_`): `COLS` 3, `ROWS` 6, `CELL_X0` 1, `CELL_W` 39, `CELL_H` 9, `PITCH_X` 41, `PITCH_Y` 11, `TEXT_X` 3, `TEXT_MAX_PX` 35, `CURSOR_INSET` 1, `SCROLLBAR_X` 123, `SCROLLBAR_W` 5; states none (no frame), some (dotted top and bottom, solid sides), all (solid frame).
- `waveform.h` (`DK_WAVE_`): `BITMAP_W` 129, `BITMAP_H` 43, `BLIT_SRC_X` 1 (dest column = local - 1); `BOX_X` 0, `BOX_W` 128, `BOX_TOP` 15, `BOX_H` 43; `COLS` 126 (peaks at dest 1..126); `STEREO_CENTRES` {26, 46}, `STEREO_HALF` 9, `MONO_CENTRE` 36, `MONO_HALF` 19; `FLAG_OUTER_W` 6 (including the line column), `FLAG_H` 7, `FLAG_WINDOW_W` 4, `FLAG_WINDOW_H` 5, `FLAG_TOP` 17, start flag flips right at local x <= 5, end flag flips left at local x >= 124; slice line dotted, lit on rows 56, 54, ..., 16 at dest column idx; `LOOP_DASH` 3, `LOOP_PITCH` 4; `HEADER_H` 7, `HEADER_W` 127 (four corner pixels not inverted, same for the selected range); `ZOOM_TOP` 9, `ZOOM_H` 5, `ZOOM_MIN_W` 3; `PLAYHEAD_COL` idx + 1, `PLAYHEAD_TOP` 16, `PLAYHEAD_BOTTOM` 56; `LABEL_BASE_Y_UP` 0.

## Open

- The status row's meaning (`---`, `---`, `LOOP`) and the size of its icon `0x44f365c8` (a frame-list object, not a plain Bitmap) **[O]**.
- ST's exact left-panel item list (slot 42, 948 B) and the ProjectManager panel flags (204) **[O]**.
- SamplerView (recorder, `0x40022c6e`) and other waveform draws; LFO and envelope graphs are 204's P3 **[O]**.
- The sample browser (SampleManager over DesignerVerticalMenuView) is read in [233](233-stock-sample-browser.md); the geometry of `SampleBrowserPopupMenuView` (the file menu, seen only as a frame there) **[O]**.
- The plane semantics of `0x40113700` (data 0, mask on is the reading) **[O]**.
