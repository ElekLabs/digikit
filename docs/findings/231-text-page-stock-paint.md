# 231: what the stock VerticalMenuView paint and key handler read (text pages of core/ui)

Static reading of DT2 1.17 and DN2 1.12 with `tools/coldfire/fw.py` (disasm, class). Not run on a device.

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

## Open **[O]**

Both reads are static. The one device step that proves them: open ABOUT in the DIGIKIT menu on DT2 and DN2, press DOWN on a page taller than the screen, and see the rows move from the first press with no row highlighted.
