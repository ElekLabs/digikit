# 241. The page lists of the main screen's effect views (DT2 1.17, DN2 1.12)

Marks: **[D]** read in the image or measured once in the emulator (no second agent yet), **[O]** open.

## The views

`MainScreenView` is a function-local static: `getInstance` (DT2 `0x4019ae1c`, DN2 `0x4018ea30`) builds it once and stores the pointer at DT2 `0x44f370f0`, DN2 `0x44648980` **[D]**. It holds three `ParameterPageView`s: the track FX key's at +0x124 (class `ParameterPageView`), the send effects' at +0x13c (`FxPageView`, FUNC+FX) and the master's at +0x144 (`MasterPageView`, FUNC+MOD) **[D]**. Each holds its page numbers in a `std::vector<u32>` (begin +0x7c, end +0x80, capacity +0x84) built with `operator new`, which the destructor frees, and the shown index at +0x90 **[D]**. The stock lists are {12} / {16}, {13,14,15} / {17,18,19} and {16..20} / {20..24} (DT2 / DN2) **[D]**.

- No destructor of the three views ran in the emulator over a project save and load, and the pointers and buffers stayed **[D]**. Nothing destroys a view that holds our buffer, as far as is known **[O]**.
- Every open of a view from another one calls `setPage(view, 0)` (**[C]** its own keys on a view already shown step to the next page, below), from the UI task or, during a project load, from BgWorker (DT2 return address `0x400645ca`) **[D]**. Render, encoder turns and the destructors never ran off the UI task **[D]**.
- `setPage` (`0x400691e2`, the master's `0x400754c8`) reads begin and end only to count the list, stores the index and calls slot 20, which does not read the list **[D]**. Slot 34 (the current page) and slot 47 read `begin[index]` **[D]**; whether BgWorker reaches them is not traced **[O]**.
- A page `first + k` works in the master view: it draws, its dots and title are right and a knob turn writes the effect's kit index (the page descriptor hook answers it) **[D]**.
- `MasterPageView::vfunc_4` draws a tab label only for its own pages; a page number it does not know ends in `jmp ParameterPageView::vfunc_4` (DT2 `0x40076424`, DN2 `0x4007093e`), which draws none, so the track's label showed through **[D]**. The label function of `FxPageView` (DT2 `0x40074d88`, DN2 `0x4006f4a8`) takes the same arguments **[D]**.

## What the fx service does

`services/fx/src/view_pages.rs` makes the three lists equal to `page_plan.rs`. The first change to a view moves its list into an 8-word buffer from `operator new`; later changes are written in place, and no buffer is freed, so a reader on BgWorker that holds an old `begin` still reads memory with page numbers in it. The list and the index are stored in one step with interrupts masked. At most 8 pages a view (the dots): a ninth page is left out.

## Read for the second change (both images)

- Operator new (DT2 `0x4011e954`, DN2 `0x401202c8`, one code hash) returns 0 when the buddy heap has no block of the size: the search leaves index -1 and the block of index -1 is address 0, with the mutex given back. It executes `illegal` only for a request of 0 bytes **[D]**. A refused view buffer therefore stops nothing; `ViewPages` asks for one buffer at most in an apply that the heap refused, and applies again only at a change of the placed effects or a new main screen.
- `setPage` of a view that is not open writes that view only: the index, then slot 20 (`0x4006c494`, DN2 `0x40066df0`, the same hash, the three classes share it), which closes the view's own popup if one lives and clears the knob motion words at view +0x94. The stock BgWorker calls `setPage(0)` this way at a project load **[D]**.
- `getInstance` stores the `MainScreenView` pointer after the constructor, so a pointer that is not 0 names built views **[D]**.
- The current page method is vtable slot 34 (offset 0x88); the port has it as `cf.view.struct.ParameterPageViewVtable`.

## When fx leaves

The loader takes the effect modules down before fx, and each `detach` takes the effect's page out of the views. So the views list stock pages only while the sites of fx are put back, also when a restore answers busy and goes on in a later pass, and a start of fx that fails after its hooks went in has placed no effect (`services/fx/tests/load_order.rs`; the order itself is `runtime/core/lifecycle` `manager/take_down.rs`) **[D]**.

## Cost

An idle UI pass reads the `MainScreenView` pointer and compares it with the one last applied to. Before, each pass read the three views and built two page lists for each.


## A master effect page next to a stock one (emulator, both devices)

The same keys on a master effect page and on the compressor page, with grid recording for the trig **[D]**:

- NO does not leave the master view, and FUNC+MOD on it shows its next page. A page key of a track leaves it.
- A held page key leaves the master view, so page copy, paste and clear act on the track page. No master page has a copy of its own.
- A knob turn with a trig held changes no word of the kit: there is no p-lock of a master parameter.
- Encoder push and NO changes nothing.
- The page dots and the title count the effect pages. The panel LEDs differ only in the lit page key.
- [O] These are panel checks by hand, with the kit's value words read back. The step data was not read, and nothing was tried on hardware.
