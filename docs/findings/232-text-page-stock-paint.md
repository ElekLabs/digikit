# 232: what the stock VerticalMenuView paint and key handler read (text pages of core/ui)

Static reading of DT2 1.17 and DN2 1.12 with `tools/coldfire/fw.py` (disasm, class). The device fact below was read on DN2.

## Paint reads the scroll word and the cursor word, not the selection **[D]**

`VerticalMenuView` slot 31 (the paint; DT2 `0x4011a234`, DN2 `0x4011bba8`) calls, through the Menu vtable of the view:

| Vtable offset | Role | DT2 | DN2 | Reads |
| --- | --- | --- | --- | --- |
| 0x0c | count | `0x40114a9c` | | items vector length |
| 0x30 | marked getter | `0x40114c66` | `0x401165da` | Menu +0x24 (init -1) |
| 0x38 | scroll getter | `0x40114cc2` | `0x40116636` | Menu +0x14 |
| 0x3c | cursor getter | `0x40114ccc` | `0x40116640` | Menu +0x18 |
| 0x40 | visible rows | `0x40114cd6` | | Menu +0x1c |

The row loop (DT2 `0x4011a32a`) draws row `scroll + i` for `i` below `min(visible, count)` (DT2 `0x4011a34e` to `0x4011a366`: the scroll getter plus the window index, then itemAt). With the marked word negative (DT2 `0x4011a3fe`, `blt`), a row is highlighted when the cursor getter equals the window index (DT2 `0x4011a43e` to `0x4011a44c`). The selection word (Menu +0x10) is not read by the paint.

So a page can set the scroll word (+0x14) and the stock paint draws from there; a row is highlighted unless the cursor word names no window row.

## The key handler reads the selection, not the cursor **[D]**

Slot 34 (DT2 `0x4011a660`, DN2 `0x4011bfd4`) reaches the selection through vtable offset 0x24 (getter `0x40114bf6`, Menu +0x10) and itemAt (offset 0x10); no call to the cursor getter (offset 0x3c) appears in its first 0x214 bytes (DT2 `0x4011a660` to `0x4011a874`).

## Consequence for core/ui **[D]**

`text_paint` writes the page's top row into +0x14 and sets the cursor word out of the window only around the one stock paint call, then puts the stock value back. The cursor word is never out of range outside that call.

## Device readback, DN2 **[D]**

DN2 1.12, read through the emulator: ABOUT has five rows and the screen shows five, so it cannot scroll. On HEALTH and MEMORY the first DOWN moves the scroll word (+0x14) from 0 to 1 and the frame changes; the selection (+0x10) and the cursor word (+0x18) stay 0. Proved by the device step "the first DOWN on a stock text page (MEMORY) moves the page" in `runtime/core/tests/reload/reload-menus.device.test.ts` and by the UI DEMO text page in `ui.device.test.ts`.

## Device run **[D]**

On DN2 1.12 (`reload-menus` and `ui` device runs, 2026-12-23), HEALTH and MEMORY of the DIGIKIT menu are text pages taller than the screen: the first DOWN moves the scroll word (Menu +0x14) from 0 to 1, the frame is redrawn, and the selection (+0x10) and cursor (+0x18) words stay 0, so no row is highlighted. A scroll-driven page never moves the selection word. ABOUT holds five rows, as many as the screen shows, so it cannot scroll. DT2 is not run.
