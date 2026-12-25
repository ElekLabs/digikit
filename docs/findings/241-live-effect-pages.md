# 241. The page lists of the main screen's effect views (DT2 1.17, DN2 1.12)

Marks: **[D]** read in the image or measured once in the emulator (no second agent yet), **[O]** open.

## The views

`MainScreenView` is a function-local static: `getInstance` (DT2 `0x4019ae1c`, DN2 `0x4018ea30`) builds it once and stores the pointer at DT2 `0x44f370f0`, DN2 `0x44648980` **[D]**. It holds three `ParameterPageView`s: the track FX key's at +0x124 (class `ParameterPageView`), the send effects' at +0x13c (`FxPageView`, FUNC+FX) and the master's at +0x144 (`MasterPageView`, FUNC+MOD) **[D]**. Each holds its page numbers in a `std::vector<u32>` (begin +0x7c, end +0x80, capacity +0x84) built with `operator new`, which the destructor frees, and the shown index at +0x90 **[D]**. The stock lists are {12} / {16}, {13,14,15} / {17,18,19} and {16..20} / {20..24} (DT2 / DN2) **[D]**.

- No destructor of the three views ran in the emulator over a project save and load, and the pointers and buffers stayed **[D]**. Nothing destroys a view that holds our buffer, as far as is known **[O]**.
- Every open of a view calls `setPage(view, 0)`, from the UI task or, during a project load, from BgWorker (DT2 return address `0x400645ca`) **[D]**. Render, encoder turns and the destructors never ran off the UI task **[D]**.
- `setPage` (`0x400691e2`, the master's `0x400754c8`) reads begin and end only to count the list, stores the index and calls slot 20, which does not read the list **[D]**. Slot 34 (the current page) and slot 47 read `begin[index]` **[D]**; whether BgWorker reaches them is not traced **[O]**.
- A page `first + k` works in the master view: it draws, its dots and title are right and a knob turn writes the effect's kit index (the page descriptor hook answers it) **[D]**.
- `MasterPageView::vfunc_4` draws a tab label only for its own pages; a page number it does not know ends in `jmp ParameterPageView::vfunc_4` (DT2 `0x40076424`, DN2 `0x4007093e`), which draws none, so the track's label showed through **[D]**. The label function of `FxPageView` (DT2 `0x40074d88`, DN2 `0x4006f4a8`) takes the same arguments **[D]**.

## What the fx service does

`services/fx/src/view_pages.rs` makes the three lists equal to `page_plan.rs`. The first change to a view moves its list into an 8-word buffer from `operator new`; later changes are written in place, and no buffer is freed, so a reader on BgWorker that holds an old `begin` still reads memory with page numbers in it. The list and the index are stored in one step with interrupts masked. At most 8 pages a view (the dots): a ninth page is left out.
