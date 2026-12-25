# 233: Is there a stock page that scrolls with no selection? (DT2 1.17, DN2 1.12)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read or measured once, **[O]** open, **[C]** corrects an earlier claim. Section 4 (second reader, 2026-12-25) says what is **[V]**; a mark in sections 1 and 2 stands unless section 4 raises or corrects it. Companion of [209](209-stock-scrolling-text.md) (text that scrolls inside a row), [203](203-stock-ui-geometry.md) sections 5 and 6 (scrollbar, window) and [202](202-stock-interaction-conventions.md) (list keys).

Question: does the stock have a read-only page taller than the 128 x 64 screen that scrolls with no selection (a text, info or help page), so that digikit's `ScrollView` (`packages/dkcontrols/src/scroll_view.rs`: UP/DOWN move the page from the first press, FUNC pages by `fit`, the level knob by the stock list feel, both ends clamp, NO closes) has a stock behaviour to copy?

## 1. Result: no such page **[D]**

Static, on both images (`tools/coldfire/fw.py`, class and paint decompiles):

- **The scroll bar is drawn only by lists with a cursor.** The 18 DT2 call sites of the scrollbar draw `0x401143f2` (DN2 `0x40115d66` has 17, section 4) are SampleListView, MachineListView, ModDestListView, GroupedModDestListView, SoundSlotListView, TagSelector, the Sysex send and receive lists, KitTrackSetupMenuView, the compact, designer, vertical and settings menus, the song browser's two-column list and one more list paint (`0x40060a92`, no named class). Every one has a selected row; none is a text page. A second drawer (the inner fill `0x401134c0`, 10 sites) draws the preset and kit browsers, the manual slice editor and the sequencer's note and swap views: also all cursor lists or graphs. **[D]**
- **Every text screen paints a fixed layout.** ShowMsgView (`0x400ce65c`: centred lines from a fixed top, no offset), TextWindow (`0x4011983c`: a box centred on the screen, lines at fixed gaps, clamped to the screen; the key handler is the View default `0x4011afe0`, no scroll), FancyErrorView (images), EncoderTestView, TestCompletedView, SysexObjectCounterView, FreeSpaceMenuView (the STORAGE page), OsUpgradeMenuView (progress) and the ENTER NAME help block (eight fixed lines, seen on the DN2 emulator: `FUNC+ARROW:EDIT`, `SETTINGS:RANDOM`, `U/D:CHAR +/-` ...). None reads an offset. **[D]**
- **Help text is cut, not scrolled.** HelpBubbleView cuts at 108 px (209). No string of the images names an OS-info or about page (`OS`, `BUILD`, `ABOUT`, `CREDITS`, `DIAGNOSTIC` were searched; the only matches are `OS UPGRADE` and the update messages). DT2 has 85 view classes with a paint and DN2 83; the seven DN2-only classes (ArpSetupMenuView, CenterPositionMenuView, ChordMemoryEditorMenuView, MultiSourcePageView, NoteEditorMenuView, TrigToChordMemoryView, VoiceMenuView) are editors. **[D]**
- Not run on the emulator: a negative cannot be captured. The emulator showed the ENTER NAME help block (DN2, fixed) and the SAMPLES browser (234); no screen scrolled without a cursor. **[D]**

So the stock has no scroll view to copy. What it does have for "more rows than the screen" is the cursor list.

## 2. The nearest stock behaviour (the cursor list), against `ScrollView`

Seen on the DT2 emulator in the sample browser (234: 9 items, 7 rows shown) and read from [202](202-stock-interaction-conventions.md) and [203](203-stock-ui-geometry.md) section 6. **[D]**

| Point | Stock cursor list | `ScrollView` | |
| --- | --- | --- | --- |
| First DOWN | moves the cursor one row inside the window; the window stays until the cursor leaves it (6 presses on 7 rows, the 7th scrolls) | moves the page one row from the first press | **different** (no selection to move first; by design) |
| Step per scroll | 1 row, the window moves by 1 at the edge (mode 0, minimal) | 1 row | same |
| UP/DOWN on repeats | acts on every down, repeats too (202) | acts on `down()` | same, if `down()` includes the repeats **[O]** |
| FUNC + UP/DOWN | moves the cursor by the visible rows (7); window minimal: from item 1 to item 8 the cursor lands on the bottom row, from item 9 to item 2 on the top row | moves the page by `fit` | same distance; the page has no cursor row |
| Ends | clamp, no wrap (202) | clamp, no wrap | same |
| Level knob | compact menus: the cursor by the class E feel, 6 counts per row, push x8 (202). **The sample browser ignores it**: +1, +3 and -1 detents changed nothing (234) | `TurnCurve::stock_list`: the compact menu's feel on the page | same as the compact menus; the sample browser differs |
| Scrollbar | 5 px strip at x1-5, checkerboard track, outlined thumb, only when rows < items; thumb from (offset = window start, visible, count) (203 section 5) | holds `top`, `fit`, `count`, which are those three; the look is the owner's draw | same if drawn with the stock bar |
| NO | closes, or goes up a folder in a browser | `Back` on a tap | same |

Differences to carry into any design decision: (1) the first press moves the page, not a cursor (no stock page to copy; the closest stock look is a cursor list whose cursor is hidden, which the stock never does); (2) the knob scrolls a page by the compact menu's feel, which the stock does only for cursor lists and not at all in the sample browser. No code was changed.

## 3. Open

- **[O]** `ScrollView::handle` takes `event.down()`; whether it is true for the repeats of a held key (the stock acts on every down, repeats included).
- **[O]** A stock screen not found by the class list (a screen built by a lambda with no named class). The class lists above are complete for named views.

## 4. Second reader (2026-12-25)

Method: the two MAIN OS section files (base `0x40000400`) scanned at every even offset for `jsr`, `jmp`, `bsr`, `bra` and `lea` (absolute and PC-relative 16-bit) to each drawer, and searched for the strings.

- **[V]** DT2: exactly 18 call sites of `0x401143f2`.
- **[V] [C]** DN2: exactly 17 call sites of `0x40115d66`, not the same set: `NoteEditorMenuView` (`0x4001df6c`) is added, and there is no `SampleListView` or `SampleBrowserPopupMenuView`.
- **[V]** The second drawer has 10 sites on DT2 (`0x401134c0`: 8 calls, one of them from the scrollbar draw, and 2 `lea`) and 7 on DN2 (`0x40114e34`). Some of the calling functions have no class name, so "all cursor lists or graphs" stays **[D]**.
- **[V]** No call site of either drawer is in `ShowMsgView` or `TextWindow`. That every text screen is a fixed layout with no offset stays **[D]**.
- **[V]** Neither image has the strings `CREDITS` or `DIAGNOSTIC`; `ABOUT` occurs only in `IS ABOUT TO INCREASE`, `BUILD` only in `BUILD`, `BUILDER` and `BUILDUP`.
- **[V]** `FUNC` + `UP`/`DOWN` moves the cursor by the list's visible rows ([234](234-stock-sample-browser.md) section 6).
- The view class counts (85 and 83), the seven DN2-only classes and the 108 px cut were not read again **[D]**.
