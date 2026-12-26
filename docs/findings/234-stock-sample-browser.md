# 234: The stock sample browser (SampleManager, DT2 1.17): look and keys

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read or measured once, **[O]** open, **[C]** corrects an earlier claim. Section 6 (second reader, 2026-12-25) says what is **[V]**; a mark in sections 1 to 4 stands unless section 6 raises or corrects it. Answers the open item of [207](207-stock-geometry-panels-tags-waveform.md) section 8 (the sample browser was never read). Companion of [204](204-stock-side-panels-browsers-tags.md) (its menu and file-system select), [203](203-stock-ui-geometry.md) (compact list, scrollbar) and [209](209-stock-scrolling-text.md) (the scrolling selected row).

**DT2 only:** SampleManager, SampleFSSelectView and SampleBrowserPopupMenuView are in the DT2 image and not in DN2's class list (233 section 1; the DN2 has no sample pool). **[D]**

Method: `dk:dev` on DT2 1.17 (firmware screens, DSP `zero`) through a throw-away device test that boots, presses keys and saves the frame (not committed); the keys are `FUNC+SAMPLING` (key 50), `UP`/`DOWN`, `FUNC+RIGHT`, `FUNC+LEFT`, `RIGHT`, `LEFT`, `NO`, the level knob. The emulated card's `/factory` folders exist but their sample folders hold no files (the emulated +Drive has none), so **only folders were listed; a file row was not seen** **[O]**. Frames stay in the scratchpad (stock-checks/dt2/browse), not in the repository.

## 1. Opening **[D]**

- `FUNC+SAMPLING` opens the SAMPLES root: title bar `SAMPLES`, a large icon on the left (a plus-and-drive icon over `+DRIVE`, a memory block with `100% FREE` over `PROJECT RAM`) and two rows, `+DRIVE` and `PROJECT RAM`, the cursor one an inverted bar. YES on `+DRIVE` opens the browser; on `PROJECT RAM` the slot list `RAM > BANK A` (`A000:OFF`, `A001:---` ...).
- The same browser is reached from the SRC page: the slot encoder's push opens the slot list, FUNC+YES opens it titled `ASSIGN SAMPLE > A001` (a title bar of its own over the folder bar).

## 2. Look **[D]**

- **Plain rows, no tall block.** The compact list of [203](203-stock-ui-geometry.md) section 3: rows at pitch 8, text left, the selected row an inverted bar across the list width less the scroll strip. The paint is `DesignerVerticalMenuView::vfunc_31` (`0x4009021a`) over the compact list.
- **Header: a folder bar.** An inverted bar on rows 0..7 with a folder icon and the folder's name centred (`/` at the root, `Factory`, `1-Bass drums`); the root's only row is `Factory` followed by a lock icon. With 7 rows of 8 below it the list shows **7 rows**.
- **Folders:** the row's text, then a folder icon at the right edge before the scroll strip (drawn by the item's own call `0x40115808` after the text, 203 section 3). A checked row has a check mark 6 px left of the text (`0x40229d55`, drawn when slot `0x6c` and the row's check flag are set) **[D, from the paint; not seen]**. A file row's icon **[O]**.
- **Empty folder:** the header stays and `(THIS FOLDER IS EMPTY)` is centred on x 64, y_up 32 (`0x4023fbf7`); no scroll bar.
- **Scroll bar:** the stock bar (203 section 5), 5 px at x1-5 with the text 5 px narrower, drawn only when the folder has more than 7 rows: a list of 5 rows has none, a list of 9 has it (thumb at the top for the first window, at the bottom for the last).
- **A name wider than its room** scrolls in the selected row as in 209 (SampleManager ticks it); no long name was on the card **[O]**.

## 3. Behaviour **[D]**

| Key | What it did (9 folders under `1-Bass drums`, 7 shown) |
| --- | --- |
| DOWN / UP | cursor +-1 on the key down; the window follows the cursor by one row only at its edge (mode 0, minimal): the cursor moved down the 7 visible rows, the 8th press moved the window by one and the cursor stayed on the bottom row. **Window follows the cursor**, not a pinned cursor. Clamp at both ends, no wrap |
| FUNC + DOWN / UP | cursor by the visible rows (7): from item 1 to item 8 (cursor on the bottom row of the window), from item 9 to item 2 (cursor on the top row); at an end nothing |
| Level knob | **no effect**: +1, +3 and -1 detents did nothing with the cursor on item 1 and on item 9. **[C]** (section 6): the key handler (`0x400295b6`) does not see the knob; key code 9 is `TEMPO`, not level |
| RIGHT (no FUNC) | opens the SAMPLE FILE MENU as a right panel (`SELECT ALL`, `DESELECT ALL`, `RENAME`, `DELETE FOLDER`, `CREATE FOLDER`, `UPLOAD HERE`, an `AUTO-PREVIEW` check box) with the left panel `NO SAMPLE SELECTED` over a dotted waveform preview |
| LEFT | in the list nothing; in the file menu it closes it |
| FUNC + RIGHT | enters the highlighted folder (`/` to `Factory` to `1-Drum hits` to `1-Bass drums` to `BD Acoustic`) |
| FUNC + LEFT | up one folder (`Factory` to `/`) |
| NO | up one folder; the parent keeps its cursor on the folder just left (`1-Bass drums`) |
| YES, FUNC + YES | not tried on a file (no file on the card): YES selects or runs the row, FUNC+YES previews (manual, 204) **[O]** |

Static agreement: UP (11) and DOWN (14) act only on a key down (`0x401149dc`), with FUNC (`0x40114a18`) the step is the visible rows (vfunc `0x40`), else 1 (vfunc `0x18`); RIGHT, LEFT and NO follow 204.

## 4. Against a list that digikit would draw

The same compact rows and stock scroll bar as every other stock list; differences that matter: a folder bar title with an icon, a folder icon at the row's right edge, the cursor window (not pinned), paging by the visible rows with the cursor landing on the far row, and **no knob scrolling**. A tall selection block is the preset browser's ([210](210-stock-preset-browser.md)), not this one.

## 5. Open

- **[O]** A file row (icon, size or length text, check mark), the check mark after YES, the long-name scroll: need sample files on the emulated +Drive (the device test can upload through the stock file RPC; the card of a stock run is rebuilt at each boot, so the upload and the browse must be one run).
- **[O]** `PROJECT RAM` and the slot lists were seen only as the first frame.

## 6. Second reader (2026-12-25)

Method: instructions decoded from the DT2 MAIN OS section file (base `0x40000400`), RTTI names and strings searched in both section files. No emulator run.

- **[V]** DN2 1.12 has none of the type names `SampleManager`, `SampleFSSelectView` or `SampleBrowserPopupMenuView`. It does have `(THIS FOLDER IS EMPTY)`, which belongs to `DesignerVerticalMenuView`.
- **[V]** Geometry: the `SampleManager` constructor passes the box x 0..0x7d, y 0..0x3f, row pitch 8 and "titled", and the menu base gives (63 + 1) / 8 - 1 = **7 rows**.
- **[V]** Paint `0x4009021a`: the empty folder draws `(THIS FOLDER IS EMPTY)` centred on x 64, y_up 32 and no bar; else the stock bar `0x401143f2` 5 px wide, only when slot `0x48` is true, with offset = slot `0x38`, visible = slot `0x40`, count = slot `0x0c`, and the row text 5 px narrower; the check mark `0x40229d55` 6 px left of the text. The folder icon is the item's own draw call (`0x40115808`); which picture it draws was not read **[D]**.
- **[V]** `UP` (11) and `DOWN` (14) act only on a key down; with `FUNC` the step is the visible rows (slot `0x40`, 7), else 1, when the view's byte `+0x1ad` is set (the constructor of the menu base sets it).
- **[V] [C]** The key handler's codes are `[input.keys]` of `devices/digitakt-ii.toml`: 9 is `TEMPO`, not the level knob. The knob turns in the encoder code space (encoder 9, `[panel]`), not in this handler. The first dispatch takes 1..9, 12, 13 and 50 (on a press of 1..6 or 9 the list takes the focus back and the key is not consumed); 10 (`YES`), 11, 14, 15, 17 and the trig keys 25..40 are taken further on, so the old list "1..8, 11..15, 17 and 50" was incomplete. With the list focused, the other keys that reach the second part go to `View::vfunc_2` (`0x40029a60`). That the level knob does nothing stays **[D]** (seen once on the emulator); why is **[O]**.
- Not read again **[D]**: the folder bar's picture, the folder walk on `FUNC` + `LEFT`/`RIGHT` and `NO`, the `RIGHT` file menu, the opening screens.
