# Stock UI components on DT2 1.17, DN2 1.12 and Syntakt 1.42

Marks: **[V]** verified here, **[D]** read once, **[O]** open, **[C]** corrects
an earlier claim. A second agent checked the claims marked **[V]** against the
image bytes (section 1, "Verification"); everything else is still **[D]** or
**[O]**. Extends [finding 71](71-ui-components-1-17.md). Purpose: the facts the
digikit SDK needs to wrap the stock UI components (stock look by default,
view-owned lifetimes), and the reason module params look different per device.

## 1. Scope and method

- Static only, `tools/coldfire/fw.py` and the cfdb of each image. No emulator run.
- Anchor device: DT2 OS 1.17. Paired: DN2 OS 1.12 and Syntakt OS 1.42.
- **same** (S) = strict function hash equal. The hash masks absolute addresses
  (image and RAM literals, call targets) and keeps displacements and small
  immediates. So field offsets and layout constants are identical; bitmaps,
  fonts, strings and callees may differ.
- **loose** (l) = only the loose hash is equal: a displacement or immediate
  differs (often key ids). Read the diff before relying on it.
- **diff** (D) = different code. **none** = no counterpart. **?** = no function
  record.
- Pairs come from typeinfo plus vtable slot of both images, not only from
  `pair_addr`. Slot numbers are byte offset / 4 in the View vtable (45 = 0xb4).
- Three reports fed this finding (DT2, DN2, Syntakt). Where they disagree it is
  said so.
- **Verification** (second agent, 2026-12-04, static only): for every class in
  2.1 the RTTI vtable (cfdb `vtables`) gave the ctor, slots 0, 1, 2, 4, 7, 10
  and, for menus, 31..36 on all three images, and `func_hash` strict and loose
  hashes paired them (S/l/D below are from that join, not from the reports). I
  read the raw bytes (`out/sections/*/section_3_MAIN_OS.bin`, base
  `0x40000400`) of the close, detach, sweep, pop-top, remove, page-dot, grid
  and slot 46 routines, the descriptor rows, the `devices/*.toml` templates, and
  swept each class's control-block vptr literals with `datarefs`, `callers` and
  `tools/coldfire/refscan.py`. **[V]** below names the devices the bytes
  confirmed; a claim with no mark was not rechecked.

## 2. The framework is shared

Addresses: DT2 1.17 unless a column names another device. All Syntakt addresses
are ST 1.42. DN2 cells say the pairing; DN2 addresses are in section 2.2.

### 2.1 Components

| Component | DT2 1.17 ctor / dtor slots 0,1 / paint (slot 4) / key (slot 2) | DN2 1.12 pairing | ST 1.42 pairing | Wrapped by runtime/platform/ui | Mark |
| --- | --- | --- | --- | --- | --- |
| Confirm (ConfirmWindow, 0x7c) | `0x4011139a(this, title*, text2*, func<void(bool)>*, flag)` (anchor `cf.window.fn.confirm_ctor`) / `0x401d0f3a`, `0x401d0fdc` / `0x40111234` / `0x401114f0` | all same | ctor 0x400f6156, paint 0x400f5ff0 S, key 0x400f62ac l (ids differ) | `dialog_windows.c:57` `dk_ui_confirm` | **[V]** DT2, DN2, ST (ctor S; slots 1, 4, 7, 10 S; key l on ST; ST slot 0 dtor is different code, ST dtors `0x4016dc2c`, `0x4016dcbc`) |
| Large confirm (0x88) | B `0x4010ff9c(this, text*, cb*)`, A `0x4010fdcc(this, vector<12-byte item>*, cb*)` / `0x401d0936`, `0x401d09fc` / `0x4010fbee` / `0x4010ff0e`, enc `0x4010fbe4` | all same, A pairs too (DN2 `0x40111740`) | B ctor 0x400f4d58, paint 0x400f49aa S, key 0x400f4cca l | no | **[V]** pairing on DT2, DN2, ST (ctors A and B S, ST dtors `0x401aa054`, `0x401aa11a`, key l). **[C]** usage: DT2 calls only ctor A (3 sites, make_shared); ST only ctor B (1 site `0x4006c9b2`, make_shared); DN2 has no static caller of either ctor (refscan 96.6% coverage, 0 hits) and no control-block type **[O]** dead on DN2 |
| Multichoice (0xd8) | `0x40116b1e(this, vector<string>*, title, func<void(int)>*, horizontal)` / `0x401d18da`, `0x401d199e` / `0x4011693c` / `0x40116e44`, enc slot 17 `0x40116aa8` | all same | ctor 0x400fb916 S, paint 0x400fb734 S, key 0x400fbc3c D (306 vs 312 B, key ids) | `dialog_windows.c:108` `dk_ui_choice_at`, `:149` | **[V]** DT2, DN2, ST (key D on ST, ST dtors `0x401ab016`, `0x401ab0da`) |
| Message (0x70) | `0x401163b6(this, line1, line2)` / `0x401d181e`, `0x401d18a2` / `0x40116272` / `0x4011631e`, tick `0x401162de`, enc `0x40116268` | all same | ctor 0x400fb1bc S, paint 0x400fb07a S, key 0x400fb126 D (ids) | no | **[V]** pairing on DT2, DN2, ST (key D on ST, ST dtors `0x401aaf5a`, `0x401aafde`); DT2 internals still **[O]** |
| Popup (0xa0) | `0x40119054(this, int, text, char, n, func a, func b)`, helpers `0x401191c8`, `0x40119234`; `cf.window.fn.popup_make` / `0x401bc8a0`, `0x401bc958` / `0x40118cb0` / `0x40119434`, enc `0x4011939e` | all same | ctor 0x400fde54, paint 0x400fdab0 S, key 0x400fe234 l; anchor `popup_make` has no ST row (11 hash candidates) | no | **[V]** DT2, DN2, ST (key l on ST, ST dtors `0x401a5992`, `0x401a5a4a`) |
| Progress (0x88) | `0x401196c4(this, const char* title)` / `0x401d1dd2`, `0x401d1e54` / `0x401194cc` / `0x40119498`, tick `0x401194a6`, enc `0x4011949c`; setter `0x4011962a` | all same | ctor 0x400fe4c4, paint 0x400fe2cc S, key 0x400fe298 S | no | **[V]** DT2, DN2, ST (all slots S, ST dtors `0x401ab55e`, `0x401ab5e0`) |
| Text window (TextWindow, Blocker) | TextWindow ctor `0x40119a2c`, dtors `0x4011995c`, `0x401199f6`, paint `0x4011983c`, key `0x4011afe0`; BlockerWindow ctor `0x4010fb6a`, dtors `0x401d089a`, `0x401d08fe` | TextWindow ctor `0x4011b3a0` same; BlockerWindow class and vtable `0x402063dc`, no ctor record | TextWindow ctor 0x400fe82c, paint 0x400fe63c S; Blocker vtable 0x40240974, ctor none | no | **[V]** TextWindow pairs on all three (ctor S; slots 0, 1, 4, 7, 10 S; key l on ST); BlockerWindow class and slots 0, 1, 2, 4 pair S on all three but only DT2 has a ctor record **[O]** |
| Name view (NameView, 0xb0) | `0x40117ac2(this, prompt, initial, number, maxlen, show_number, number_fmt, func<void(std::string)>)`, 7-arg wrapper `0x40117c70` (21 callers) / `0x401d1ba8`, `0x401d1c5c` / `0x40116f7c` / `0x40118260`, enc `0x401178ca` | all same | ctor 0x400fc8b6, wrapper 0x400fca64, paint 0x400fbd70 S, key 0x400fd054 l | `name_view.c:43` `fwt_push`, `text_input.c:63` `ui_text_open` | **[V]** DT2, DN2, ST (ctor S, key l on ST, ST dtors `0x401ab2e4`, `0x401ab398`) |
| Vertical menu (VerticalMenuView, 0x1ac, View sub-object at +0x38) | `0x40119f6c(this, name, reserve, title*, icon)`; Menu ctor `0x401151be(this, rows, cols, reserve, marked)` / `0x401b3952`, `0x401b3a34` / sub-object slot 31 `0x4011a234` / slot 34 `0x4011a660`, enc slot 35 `0x4011a990` | same (slot 36 LED loose) | ctor 0x400fed6c "none" by hash (316 vs 334 B), paint 0x400feff0 l, key 0x400ff360 D (812 vs 806 B, ids), enc 0x400ff696 l | `menu_list.c` (`ui_list_vtable_own` :144, `list_paint` :52, `list_key` :93), `settings_list.c:43`, `menu.c`, `menu_rows.c` | **[V]** DT2 and DN2 pair S (ctor, dtors, slots 31..35; slot 36 LED loose). **[C]** ST does not pair: ctor 316 B vs 334 B (no strict or loose match), dtor 0 different, RTTI bases are `Menu, View` without `LedHandler` (DT2 and DN2: `Menu, View, LedHandler`), 35 slots not 37; slots 31, 32, 33, 35 loose, 34 different. ST needs its own layout. The View sub-object (offset -56) slots 2 and 4 are this-adjusting thunks into Menu slots 34 (key) and 31 (paint), slot 10 into slot 32 which runs one callback and tail-jumps to the View close (DT2 `0x4011b1ca`) |
| Compact menu (CompactVerticalMenuView, 0x1c0) | `0x40110624` / per class / paint `0x40110970` / key `0x40110ec6` | all same | ctor 0x400f53e0 S, paint 0x400f572c S, key 0x400f5c82 l; `compact_set_rect` (DT2 `0x40110798`) has no pair [O] | `menu_list.c` `open_panel` :76 | **[V]** DT2, DN2, ST (ctor DT2 `0x40110624`, which the cfdb mislabels `Font::ctor_dtor`; paint slot 31, key slot 32; ST key l, rest S; dtors DT2 `0x4019b43c`, `0x4019b4fa`, ST `0x40184ebe`, `0x40184f7c`) |
| Popout-sidebar menu (MenuWithPopoutSideBarsView, 0x548) | `0x40115f7a` / per class / key `0x401160bc` | all same | ctor 0x400fad82, paint 0x400faa2e S, key 0x400faec4 l | `menu_list.c` panel path (`DK_UI_LIST` page on ST) | **[V]** DT2, DN2, ST (paint slot 31 DT2 `0x40115c26`, DN2 `0x4011759a`, ST `0x400faa2e`; key slot 32 ST l; dtors DT2 `0x401b8c6c`, `0x401b8d0a`, ST `0x40184fc0`, `0x4018505e`) |
| Toast (header text, no view) | `UIStates` singleton `0x401998c0` (`*0x44f370c0`, 0x2f8 B); `0x4005b23a(ui, fmt, ...)`, `0x4005b1e0(ui, const string*)` | same (DN2 `0x4018b2a4`, `0x400562e6`, `0x4005628c`) | `0x400c347c`, string form `0x400c3422`, getter `0x4016ea6e`, all S | `dialog_windows.c:155` `dk_ui_toast` | **[V]** DT2, DN2, ST (both entry points strict-equal) |
| Scrollbar (pure draw) | `0x401143f2(bitmap, x0, y0, x1, y1, offset, visible, count)`; frame `0x401131ae`, inner `0x401134c0` | same (DN2 `0x40115d66`) | `0x400f91fa` S, inner fill `0x400f82c8` S | no (`canvas_fw.c` has fill, text, invert only) | **[V]** DT2, DN2, ST (strict-equal; inner fill `0x401134c0` pairs DN2 `0x40114e34`, ST `0x400f82c8`) |
| Drawing primitives | text `0x40113d60`, draw_fmt `0x40113dc8`, draw_box `0x40113fd4`, width `0x4011467a`, height `0x4011480e`, outline `0x40112f92`, fill `0x401131ae`, invert `0x401132c0`, blit `0x40114168`, clear `0x40113700`, pixel `0x401124fc` | all same | text 0x400f8b68, draw_fmt 0x400f8bd0, draw_box 0x400f8ddc, width 0x400f9482, outline 0x400f7d9a, fill 0x400f7fb6, invert 0x400f80c8, blit 0x400f8f70, clear 0x400f8508, all S | `canvas_fw.c`, ports `cf.draw.*`, `cf.text.*` | **[V]** all strict-equal on DN2 and ST. Semantics read on DT2: `fill` `0x401131ae(bitmap, x0, y0, x1, y1, color)` clips, color < 0 XORs, even color clears, odd sets; `0x401132c0` (the `invert` row) orders the corners, draws `outline` then `fill` on the inset box with the same color, so it inverts only for color < 0; pixel `0x401124fc(bitmap, x, y, color)` |
| View manager ops (see 2.3) | push `0x4011c08a`, remove by pointer `0x4011c1e8`, pop top `0x4011c314`, sweep `0x4011c36c`, close slot 10 `0x4011b1ca` | all same | push 0x40100d86, view_push 0x400fff26, invalidate 0x400ffe22, mgr 0x40008392, all S | push, close, invalidate yes; find, remove, pop, sweep no | **[V]** DT2, DN2, ST (section 2.3 and 5) |

### 2.2 DN2 1.12 addresses

| Component | ctor | dtor / deleting dtor | paint | key |
| --- | --- | --- | --- | --- |
| Confirm | 0x40112d0e | 0x401b9dd4 / 0x401b9e76 | 0x40112ba8 | 0x40112e64 |
| Large confirm | A 0x40111740, B 0x40111910 | 0x401b97d0 / 0x401b9896 | 0x40111562 | 0x40111882 |
| Multichoice | 0x40118492 | 0x401ba774 / 0x401ba838 | 0x401182b0 | 0x401187b8 |
| Message | 0x40117d2a | 0x401ba6b8 / 0x401ba73c | 0x40117be6 | 0x40117c92 |
| Popup | 0x4011a9c8 (helpers 0x4011ab3c, 0x4011aba8, 0x4011ac1a, 0x4011ac9e) | 0x401ac506 / 0x401ac5be | 0x4011a624 | 0x4011ada8 |
| Progress | 0x4011b038 | 0x401bac6c / 0x401bacee | 0x4011ae40 | 0x4011ae0c (4 B) |
| TextWindow | 0x4011b3a0 | 0x4011b2d0 / 0x4011b36a | 0x4011b1b0 | View default 0x4011c954 |
| Blocker (0x78) | none recorded | 0x401b9734 / 0x401b9798 | 0x4011b1b0 | 0x401114d0 |
| NameView | 0x40119436 | 0x401baa42 / 0x401baaf6 | 0x401188f0 | 0x40119bd4 |
| VerticalMenuView | 0x4011b8e0 | 0x401a3068 / 0x401a314a | slot 31 0x4011bba8 | slot 34 0x4011bfd4, enc 35 0x4011c304 |
| CompactVerticalMenuView | 0x40111f98 | 0x401a8654 / 0x401a8712 | slot 31 0x401122e4 | slot 32 0x4011283a |
| MenuWithPopoutSideBarsView | 0x401178ee | 0x401a8756 / 0x401a87f4 | slot 31 0x4011759a | slot 32 0x40117a30 |
| View framework | View ctor 0x4011c9e2, close 0x4011cb3e, push 0x4011d9fe, remove 0x4011db5c, pop top 0x4011dc88, sweep 0x4011dce0, find by class 0x4011d7ba, find by pointer 0x4011d878, render 0x4011d60a, frame tick 0x4002e322 | | | |

Other DN2 views read: Menu base ctor 0x40116b32, MenuItem ctor 0x401173b8 and
builder 0x40117504, TextWindow, TimeoutView ctor 0x4010e9aa, HelpBubbleView
ctor 0x400f8922, all S. Not wrapped, left [O].

### 2.3 View manager lifetimes common to all components [D]

- A pushed View is held by a `shared_ptr<View>` in a node of the ViewController
  list (manager = Brain+0x40, sentinel mgr+0x14; node 0x10 bytes: +8 View*,
  +0xc control block).
- Brain global: DT2 `0x44f37098`, DN2 `0x44648900`.
- **[V]** DT2, DN2, ST (strict hashes and callee sets pair one to one: lock
  `0x4019e3ca` / DN2 `0x4018e83a` / ST `0x4016e92e`, unlink `0x401e4114` /
  `0x401cad52` / `0x401bb5b8`, release `0x40197d26` / `0x401883ac` /
  `0x4016dfac`, relayout `0x4011bfa6` / `0x4011d91a` / `0x40100ca2`): the
  sweep (DT2 `0x4011c36c`, DN2 `0x4011dce0`, ST `0x40101068`) locks mgr+4,
  walks the list from mgr+0x14, and for each node whose View has +0x30 set
  calls vtable slot 7 (displacement 0x1c), unlinks, releases the control block
  at node+0xc, frees the node; relayout only if one was removed; then clears
  mgr+0x22. Remove-by-pointer (`0x4011c1e8` / `0x4011db5c` / `0x40100ee4`)
  runs slot 7 on the matching node. Pop-top (`0x4011c314` / `0x4011dc88` /
  `0x40101010`) unlinks the last node and releases it with no slot 7 call.
  Close (slot 10, `0x4011b1ca` / `0x4011cb3e` / `0x400ffec6`) sets View+0x30
  = 1 and mgr+0x22 = 1 (mgr = View+0x2c).
- **[C]** Close is skipped when the view's list at View+0x1c..+0x20 holds the
  value 7 (`0x4011b1a6(view, 7)` returns true); what fills that list is **[O]**.
- **[C]** Slot 7 (`0x4011b422`) takes the view only; the sweep's second argument
  (mgr) is ignored. It runs each 16-byte std::function at View+0x40..+0x44 with
  (view, View+0x2c) and then clears View+0x2c, so a second detach is harmless
  and a detach callback sees the manager through its argument.
- Menus: the View seen by the manager is the sub-object at -56; its slot 10
  (`0x4011ac7e` on DT2) adjusts this and runs the Menu's slot 32 (one callback)
  before the View close, so close on a menu still sets the flag **[V]** DT2
  (bytes), DN2 and ST pair by RTTI slot only **[D]**.

### 2.4 Message window: construction, closing and lifetime (2026-12-11, static, DT2 1.17 / DN2 1.12 / ST 1.42)

Read for `dk_ui_message` (a title and two lines, dismissed by the user). DT2 addresses; DN2 and ST pair as in 2.1.

- **Class** [D]: `MessageWindow : OverlayWindow : View`, RTTI vtable `0x4021d304` (ST `0x40241268`). Object 0x70 bytes (`make_shared` block 0x80: the caller `0x401bd180` news 0x80). Slot 0 dtor `0x401d181e` (restores the base vptrs, runs the std::string dtor `0x401e63ca` on the members at +0x5c and +0x60, then the OverlayWindow dtor), slot 1 deleting dtor `0x401d18a2` (slot 0, then operator delete). Nobody calls them directly.
- **Constructor** [D]: `0x401163b6(this, const std::string *line1, const std::string *line2)` (DN2 `0x40117d2a`, ST `0x400fb1bc`; strict hash `f40636c37594...` equal on all three, so one shared rule resolves it everywhere). It takes COW `std::string` pointers (not `char *`). It **copies**: it copy-constructs a temporary from each argument (`0x401e7570`), assigns it into the member (`0x401e7652` into +0x5c and +0x60) and destroys the temporary. So the caller's strings are not kept: destroy them right after the ctor (`dk_fw_string_std_string_dtor`), exactly as for ConfirmWindow. The members start as the shared empty rep (`0x44f37244`). Line 1 is drawn at y 0x22, line 2 at y 0x18, both at x 0x40 with font `0x44d2e70c` and the Overlay frame; there is no title row, so "title and two lines" is the two lines of the stock window [D].
- **Close** [D]: key slot 2 (`0x4011631e`): on press (key event +0x10 bit 4) of key id 10 or 12 (DT2, DN2) when bit 1 is clear, calls slot 10 (close: View+0x30 = 1, as in section 5). ST `0x400fb126`: ids 12 or 13 (the ST ids differ, same shape). It returns 1 for every key, so the window is modal. It does not pop itself: the manager's sweep removes it. **It also auto-closes**: the ctor stores a countdown `0x3c` (the helper `0x4005aa8e` returns 0x78, halved) at +0x68; tick slot 11 (`0x401162de`, ST `0x400fb0e6`) decrements it while it is above 0 and the closing byte +0x30 is 0, and closes at 0. A store of 0 at +0x68 after the ctor ends the countdown (the test `0 < +0x68` fails) and the window stays until a key closes it [D, same technique as `selected` of the multichoice; device-proven by the new device test, not by bytes alone].
- **Control block** [D]: inplace `_Sp_counted_ptr_inplace<MessageWindow>`: block {vptr, 1, 1, block+0x10}, ctor `0x401b8a40`, vptr literal `0x401fdcc0` stored by `move.l #vptr,(A0)` at `0x401b8a68` (the strict hash `2bc7ae85...` with offset 0x2a resolves it on all three: DN2 function `0x401a8428`, ST `0x401a8c2e`, whose literal is `0x4023f17c`). The block's dispose (slot 2, `0x401b823c`) calls the object's slot 0 (dtor, in place); destroy (slot 3) frees the block. Same shape as Confirm: our code builds the block by hand, pushes it on the view manager (`0x4011c08a`), releases its own count, and the firmware frees it in its sweep. Both stock make_shared helpers (`0x4008ee66`, `0x401bd180`) use this one block type, so no raw `_Sp_counted_ptr` shape exists for Message [D].
- **Detach** [D]: View slot 16 adds a detach callback (the same `VT_DETACH_ADD` the confirm uses; the vtable entry `0x4011b55c` is the View default), run by slot 7 in the sweep (section 5.1). Any close ends in it. Our code keeps no pointer into the window: only the dialog slot serial, freed by the detach callback.
- **Marks**: all [D] (read from decompilation and the vtable words of DT2, the DN2/ST pairs by strict hash of the ctor, the inplace ctor and the tick; the ST key handler is a different function with other ids). DN2 and ST tick (slot 11) have the same size (64 B) and ST's decompilation is the same text. [O]: the zero-countdown store is proven by the device test only.

### 2.5 Popup and progress: what the wrappers use (2026-12-15, static, DT2 1.17 / DN2 1.12 / ST 1.42)

For `dk_ui_popup_open` and `dk_ui_progress_open` (runtime 0.17.5). DT2 addresses; the strict hashes of the three functions below resolve on all three images (DN2 and ST in the table of the declarations, `ports/*/window.toml`).

- **Popup text helper** [D]: `0x401191c8(this, const std::string *text)` (DN2 `0x4011ab3c`, ST `0x400fdfc8`; hash `236d91c5...`; 36 stock callers) copy-constructs the text into a temporary, calls the full constructor `0x40119054(this, 0, tmp, 0, 1, empty fn, empty fn)` and destroys the temporary and the two empty `std::function`s. The constructor copies the text again (slot 19), so our own string is destroyed right after the helper, as for the message. The object is 0xa0 bytes. Countdown at +0x60 = timeout helper / 2 times n (n = 1), decremented by the tick (slot 11) while above 0 and the closing byte +0x30 is 0; at 0 it calls slot 10 (close). Key (slot 2, `0x40119434`): key id 12 (NO) on press, with bit 1 of the flags clear, calls slot 10; the result is the byte at +0x94 (stored 1 by the constructor), so every key is swallowed; any other key id goes to the View default. The destructor `0x401bc8a0` (vtable `0x4021d8c8`) destroys two `std::function`s (+0x74, +0x84) and a vector of strings (+0x4c..+0x50), then the View.
- **Progress** [D]: constructor `0x401196c4(this, const char *title)` (DN2 `0x4011b038`, ST `0x400fe4c4`) builds the OverlayWindow of 0x50 x 0x1b, then copies the title through `0x4011967e` into a `std::string` at +0x7c (a null title leaves it empty) and grows the width to the title width + 0x14. Fields: +0x6c value, +0x70 max, +0x74 indeterminate byte (0 after the constructor), +0x58 the lock. Setter `0x4011962a(this, value, max)` (DN2 `0x4011af9e`, ST `0x400fe42a`) writes +0x6c and +0x70 under the lock and invalidates. Paint (slot 4): with +0x74 clear, the bar fills `value * width / max` (0 when max < 1, at most the full width). Key (slot 2, `0x40119498`, 4 B): returns 1 for every key, and the tick only redraws an indeterminate window, so only a close (slot 10) removes it.
- **Block** [D]: both windows are pushed in a make_shared block of the confirm control-block type, as module views are: the block's dispose calls slot 0 of the object in place and its destroy frees the block, whatever the object's size, so the wrappers reuse `cf.window.site.confirm_cb_vptr_lit` instead of declaring a vptr literal per class (the inplace vptrs of Popup and Progress, 5.1, are not needed). What is proven where. The reuse is shown for a View by the `ui-views` device test; for Popup and Progress it is [O] until the `ui-demo` windows device test has run (written, run at the gate): that test reads the free heap (the debug module's heap monitor) before a window opens and after it closed and the firmware swept it, and after an unload with a progress open, and asserts it is back at its start, which is the evidence that the block's dispose ran the destructor and the destroy freed the block. The host test `window_life.rs` proves only our side: pool slots and handles, call order, one close call per window, our use count released once, our strings destroyed, the bar's range; it models neither the destructor nor the heap. Close (slot 10) is idempotent: on DT2 `0x4011b1ca`, DN2 `0x4011cb3e`, ST `0x400ffec6` are the View default (Popup and Progress inherit it): a guard (DT2 `0x4011b1a6`) returns without storing when the u32 vector at this+0x1c..+0x20 holds 7; otherwise it sets byte +0x30 = 1 and, when +0x2c is non-null, mgr+0x22 = 1 (through `0x4011bc54`, `0x4011d5c8`, `0x40100950`). No frees, callbacks or counters; the sweep zeroes +0x2c. **[V]** checked against the image bytes by a second agent (2026-12-15), **[C]** correcting the earlier "only stores 1": calling it twice is harmless, but a call on a freed view would be a use-after-free, so core/ui never calls it, or any firmware function, on a window after the detach notice (host test `a_popup_that_closes_itself_frees_its_handle...`). So core/ui calling it on a window the firmware flagged but did not sweep yet changes nothing (host test `a_close_after_the_firmware_flagged_the_popup...`). NO closing the popup: DT2 and DN2 key handlers are strict-hash pairs (key id 12, read statically, not run); ST's is a loose-hash pair (key ids differ), so NO on ST is [O] until the windows device test has run on it.

## 3. Paint-only elements (not components) [D]

These are paint code inside page Views. They have no constructor and no
lifetime. A module must reproduce them from the drawing primitives. Do not call
vslot 45 on a foreign view: it needs a live page view (`view+0x68` object and
`view+0x6c` state).

| Element | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| Knob cell paint, `ParameterPageView` vslot 45 (0xb4) | `0x40069b8e(view, bitmap, x, y, code, v1, v2, f_a, f_b, f_c, f_d)`, 586 B | `0x4006448a`, same | `0x4003842c`, 432 B: one argument fewer, highlight 1 px wider each side (x-4..x+0x16 vs x-3..x+0x15), adds an inverted "param unavailable" bar over the label when `0x4000d870(track, code, page)` is true |
| Grid paint, slot 4 | `0x4006b0b0` (432 B) | `0x40065a0c` (432 B), loose: clamp 0x141 vs 0x113 codes | `0x4003a244` (542 B), same loop |
| Geometry | 4 columns x 2 rows; x = 0x19 + 0x1a*c; y = 0x22 and 0x07; pitch 26 x 27 px; knob index = col + 4*row; cell paint at (x-1, y-7); label `draw_box` at (x+9, y) | same (**[C]** the paint is loose-hash, not strict; the constants match) | same constants; ST label offsets differ (x+0x15 and x-0xd forms) |
| Geometry verdict | **[V]** DT2 (`0x4006b0b0`: `moveq 0x19`, `+0x1a` x 4 columns, `moveq 0x22`, step `-0x1b` until `-0x14`, slot 45 call with (x-1, y-7)) | **[V]** DN2 `0x40065a0c`, same constants | **[V]** ST `0x4003a244`, same constants; it indexes 505 rows of 0x34 bytes at `0x4022d83c` for the off-cell label (short name at +0x30) |

| Empty / off cell | empty blits `0x44f34a78`; off blits `0x44f34768` and prints the label from `0x4020f5cc + code*0x3c` at (x+8, y-7) font `0x44d2e70c`, flags 2 | empty blits a bitmap, off blits another and prints the short name | not read |
| Page dots | `0x4006b02e(view, bitmap, count, current, pitch)` (130 B), called from slot 4 when count > 1, count = (page vector +0x7c..+0x80) / 4, current = view+0x90, pitch 7 | `0x4006598a`, same | `0x4003a1c2` (paint tail), same algorithm, dot primitive `0x400f7304` |
| Dots shape | vertical at x 0x7d..0x7f; y0 = count*pitch/2 - pitch + 0x1e, step -pitch; current page = 3x3 `fill_rect(0x7d, y-1, 0x7f, y+1, 1)`; others = one pixel at (0x7e, y) via `0x401124fc` | same | same |
| Dots verdict | **[V]** DT2 (bytes of `0x4006b02e`: `muls count*pitch`, `asr 1`, `- pitch`, `lea 0x1e`; fill args 0x7d, y-1, 0x7f, y+1, color 1; pixel args 0x7e, y, color 1); ten DT2 callers, all this routine | **[V]** DN2 (strict-equal, callees are the paired pixel and fill) | **[V]** ST (strict-equal, callees `0x400f7304`, `0x400f7fb6`; caller `0x4003a244` passes 7) |
| FX page tab | `0x40074d88(view, bitmap)`: clear `fill_rect(0, 0x1b, 0xe, 0x32, 0)`, page number from view slot 34 (+0x88; 0xd DEL, 0xe REV, 0xf CHO), text via `0x40113dc8` font `0x44d2e6cc` at (7, 0x24) flags 2, outline `0x40112f92(0, 0x1b, 0xe, 0x32, 1)`; tab 15 x 24 px at x 0..14, y 27..50; patch point `cf.page.site.tab_label_test` | FxPageView paint `0x4006f5e4` (1514 B), ctor same, paint loose | FxPageView paint `0x40042ce0` vs DT2 `0x40074ec4` [O]; `fx_slots = 0` so no FX module pages exist |
| Page title bar | none on parameter pages; MachineParameterPageView draws none (read from `0x4006b0b0`) [O] | none | none; slot 46 `0x40037b3c` draws the position-8 cell at (-2, 0) and a dotted rule (6, 10..0x16, 8) when code is 10 |
| Value bar / level meter | no class or function found [O] | none found [O] | none found; the stock "fader" look is a sprite sheet chosen by the value-class painter [O] |

- **[V]** Dot mismatch (shape settled, origin open): `services/machines/src/native_page/dots.rs`
  draws two dots only, with color -1 (XOR): page 0 = 4x4 at x124..127,
  y31..34 plus 2x2 at x125..126, y24..25; page 1 = 2x2 at y32..33 plus 4x4 at
  y23..26. The stock routine for count 2, in the same bitmap coordinates, sets
  (color 1) page 0 = 3x3 at x125..127, y29..31 plus pixel (126, 23), page 1 =
  pixel (126, 30) plus 3x3 at y22..24, and it handles any count at pitch 7.
  Shape, size, color mode and rows all differ on DT2, DN2 and ST. All ten DT2
  callers use `0x4006b02e`; no other stock dot routine was found. **[C]** Resolved 2026-12-08: the Rust shape was a hand-drawn
  stand-in, not another caller. `dots.rs` now reproduces the stock routine for any
  count (color 1, pixel or 3x3 per page); the count is the view's page vector
  length, `(+0x80 - +0x7c) / 4`, which the page-count hook already extends by the
  native page.
- **[C]** Slot 46 is not an empty stub on DN2 and not missing on DT2. DT2
  `0x40069400` and DN2 `0x40063cfc` are the same 106-byte function (bytes equal
  except two call operands) with no cfdb function record (Ghidra missed it; the
  vtable lists it on both). It asks slot 47 for the code at position 8, and when
  non-zero calls slot 45 (cell paint) at (-2, 0): the ninth-cell paint. ST
  `0x40037b3c` has the same opening (slot 47 with 8) **[V]** DT2 and DN2 bytes,
  ST opening only.

### 3.1 Scrollbar geometry and title height (2026-12-15, static, DT2 1.17 / DN2 1.12 / ST 1.42)

Scrollbar draw: DT2 `0x401143f2(bitmap, x0, y0, x1, y1, offset, visible, count)`, DN2 `0x40115d66`, ST `0x400f91fa`
(strict hash equal). The rectangle is inclusive, so the strip is x1-x0+1 pixels wide (it needs 3 or more). Drawn
by the caller only when the list has more items than rows.

| List | Strip | Where | Source |
| --- | --- | --- | --- |
| CompactVerticalMenuView | 5 px | x+w-5 .. x+w-1, y .. y+h'-1 (h' = h-8 when titled); text width w-6, so a 1 px gap | DT2 paint `0x40110970`, call `0x40110ada`; DN2 `0x401122e4` @ `0x4011244e`; ST `0x400f572c` @ `0x400f5896`; text width `0x4011059a` |
| VerticalMenuView | 5 px | x 123..127, full height 0..H-1 | DT2 `0x4011a234` @ `0x4011a2fa`; DN2 `0x4011bba8`; ST `0x400feff0` |
| VerticalSettingsMenuView | 5 px | flush right of its own width and height fields | DT2 `0x4011ad24` @ `0x4011adf2` |
| TagSelector | 5 px | x 123..127, y 0..63 | DT2 `0x4010af2e` @ `0x4010afda` |
| SampleListView, ModDestListView, MachineListView | 4 px | x+w-4 .. x+w-1 | DT2 `0x4001e78a`, `0x401046c2`, `0x4005e7b4` |

Title height: the compact menu constructor sets +0x84 = 7 (DT2 `0x401106d0`, DN2 `0x40112044`, ST `0x400f548c`).
The paint clears 7 rows and the list area loses 8 (scrollbar height h-8 at `0x40110996`; row count
(h+1)/pitch minus the title flag), so the title is 7 rows plus a 1 row separator. **[D]** read once on each
device; DN2 and ST callers have the same argument setup as DT2 (compared by push lines, not by a second agent).

**[O]** No stock hint or footer strip found (atlas search for hint, footer and statusbar, not exhaustive); a hint
strip in the SDK is a digikit choice.

## 4. Parameter rows and templates

### 4.1 What `tpl[6]` holds

`Profile::tpl[6]` (`services/machines/src/build/profile.rs:22`, written at
`build/lower.rs:140`, `lower.rs` picks `tpl[glyph]`) holds six stock parameter
codes: encoder, fader, pan, onoff, tune, play. The source is
`[modules.templates]` in `devices/*.toml` (DT2 `devices/digitakt-ii.toml:644`).
A module param copies the stock descriptor row of that code; the row's value
class decides the knob graphic and value text [D].

| Template | DT2 code | DT2 row (min, max, default, kind) | DN2 code | DN2 row | ST code |
| --- | --- | --- | --- | --- | --- |
| encoder | 0xcc CFADE | 0, 0x7f00, 0, kind 129; formatter `0x400e1588` | 0xd5 | 0, 0x7f00, 0x2000; formatter `0x400e3030`; "A Env Decay" | 0xd5 DEC |
| fader | 0xd1 LEV | 0, 0x7f00, 0x6400, kind 135; formatter `0x400e1588` | 0xd7 | 0, 0x7f00, 0; formatter `0x400e3030`; "A Level" | 0xd5 |
| pan | 0x47 PAN | 0, 0x7f00, 0x4000, kind 166; formatter `0x400e1972`, owner 13 | 0x47 | same range; formatter `0x400e341a`, owner 11 | 0xd5 |
| onoff | 0x32 RSET | 0, 0x100, 0, kind 196; formatter `0x400e1ac0`, owner 15 | 0xdd | 0, 0x100, 0x100; formatter `0x400e3568`; "A Trig" | 0xd5 |
| tune | 0xca TUNE | 0x400, 0x7c00, 0x4000, kind 128, flag 1; formatter `0x400e177c` | 0xee | 0x400, 0x7c00, 0x4000, flag 1; formatter `0x400e3224`; "Osc1 Tune" | 0x9e |
| play | 0xcb PLAY | 0, 0x300, 0x300; formatter `0x400e182e`; pictogram painter `0x400c2040` (an immediate stored at `0x401beb00` in the static init; text REV, REV.L, FWD.L, FWD) | 0xd5 (shares the encoder row; no 4-state row on DN2) | none | 0xd5 |

- **[V]** Template codes and rows, read from the image bytes with row 0 at the
  anchor (see 4.2): DT2 0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb (names CFADE, LEV,
  PAN, RSET, TUNE, PLAY) match the toml and the table above (range, default,
  kind word 0x81, 0x87, 0xa6, 0xc4, 0x80, 0x81, owners 13 and 15, formatters
  as listed; CFADE and LEV share formatter `0x400e1588`). DN2 0xd5, 0xd7, 0x47,
  0xdd, 0xee match too (formatters `0x400e3030`, `0x400e3030`, `0x400e341a`,
  `0x400e3568`, `0x400e3224`; owner 11 for PAN). **[V]** DN2 has no PLAY row:
  no row with max 0x300 and default 0x300 (0xcb is "Ratio B", max 0x2d0, the
  only 0x300-max rows are "Osc Mod" 0xf8 and "Bool Operator" 0x13c), so
  `play = 0xd5` is a fallback. ST: `devices/syntakt.toml [modules.templates]`
  maps encoder, fader, pan, onoff and play to 0xd5 and tune to 0x9e **[V]**;
  ST row 0xd5 = owner 6, mirror 0x19, 0..0x7f00, default 0x2100, kind 0x84,
  "Decay"/DEC and row 0x9e = 0x2800..0x5800, default 0x4000, flag 1, kind 0x81,
  "Tune"/TUNE **[V]** from bytes at `0x4022d83c` + code * 0x34.
- DT2 report gives kind numbers per row; the DN2 report does not decode kind
  words for DN2 rows. The DT2 default of the toml comment for PLAY (768) matches
  the DN2 report's DT2 row max 0x300 [D].
- Codes shared across devices (pan 0x47) belong to different owners (DT2 13,
  DN2 11). Copy by code, never by owner [D].

### 4.2 Value classes, formatters, painters

| Item | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| Descriptor (rodata) row | 60 B (0x3c), words: 0 owner type, 1 mirror index, 2 min, 3 max, 4 default, 5 flag, 6 kind<<16 style, 7 kind, 8 and 9 further, 10 long name, 11 owner name, 12 short name, 13 formatter (+0x34), 14 label (+0x38). **[C]** Old claim: anchor `cf.param.data.descriptor_table` `0x4020f59c` = word 2 of row 0, so row 0 at `0x4020f594`. New: the anchor is the start of row 0 (word 0), row 0 = `0x4020f59c` **[V]**: with it, rows 0xcc, 0xd1, 0x47, 0x32, 0xca, 0xcb decode as owner, mirror, min, max, default, flag, `kind<<16 | 0xffff`, kind, word 8, word 9, long name, owner name, short name pointers and the formatter at word 13 (+0x34) exactly as listed in 4.1; with `0x4020f594` word 0 is a code pointer. Word 14 is the empty string pointer `0x4023f81c` on the rows read; the earlier "14 label (+0x38)" is not shown. The off-cell label at `0x4020f5cc + code*0x3c` is therefore word 12, the short name (the stock print reads `0x4020f59c + code*0x3c + 0x30`) | **[C]** same layout; anchor `0x401f83a4` is row 0 (not `0x401f839c`) **[V]** | **[V]** 52 B (0x34) rows, 505 of them, row 0 at `0x4022d83c` (anchor); words 0..12 as DT2 (short name +0x30), no formatter word; the ST grid paint indexes it with `muls #0x34` |
| Value-class (RAM) row | base `0x4293c040`, stride 0x44, 0x113 (275) codes; accessor `0x400c892e` | base `0x4243425c`, stride 0x44, 0x141 codes | base `0x41ba0a24`, stride 0x54, 505 codes; accessor `0x4007ba2a` (`cf.param.fn.value_class`), second table `value_class_b` |
| Built by | static initialiser `0x401be1be` (28518 B); painter write at `0x401bf6aa` | `0x400c2c4e` (35712 B) | `0x40188796` (58 KB); 99 painters stored, 70 hash-equal to a DT2 painter, 18 ST-only |
| Graphic painter | `ParameterSet` slot 24 (+0x60) `0x4003a768`: calls std::function at row +0x14 (manager +0x1c, invoker +0x20) only if manager is not 0 | slot 24 invokes the std::function at row +0x14 when manager at +0x1c is not 0 | `vfunc_24` `0x40011e74` calls std::function at object +0x2c/+0x30 |
| Value text formatter | slot 23 (+0x5c) `0x4003a89a`, 1272 B: one `switch(code)`; default formats `v>>8` plus fraction | slot 23 `0x40036692`, 1870 B (about 600 B larger, DN2-specific kinds, **diff**) | `vfunc_23` `0x40011edc`: std::function at +0x1c/+0x20, one lambda per code |
| Descriptor flags | `0x4003b548(code)`; absolute setter `0x4003b570` | read via `FUN_400372fe` | not read |

- Which glyph a template draws is **[O]** on DT2 and DN2 (per-code functors are
  built through helper calls, not immediates). The ST report traced one: plain
  0..127 knob ST `0x400701b4` picks frame `(v*0x48+0x3f80)/0x7f00 + 0xc` of sheet
  `0x444e0618` then blits via `0x400f8f70`; DT2 `0x400c1902` uses sheet
  `0x44f366e0` with about 27 frames [D].
- ST-only painters (hash not on DT2): 0x400706f8 0x4007091c 0x40070a4c
  0x4007246c 0x40077fb8 0x4007b1a6 0x4007b1f4 0x4007b31e 0x4007b43a 0x4007b686
  0x4007b712 0x4007b792 0x4007b888 0x4007b918 0x4007bf40 0x4007c016 0x4007c0ee
  0x4007c6ca. `0x4007b1a6` is a `v >> 7` step selector, `0x4007b888` prints text [D].
- Other DN2 value-object slots that differ from DT2: slot 13 (240 vs 490 B),
  slot 31 (222 vs 470 B), page view slot 28 (282 vs 186 B) [D].

### 4.3 Why Syntakt looks different

- `devices/syntakt.toml` maps every template but TUNE to row 0xd5 (DEC, class
  0x84, range 0..0x7f00, default 0x2100, unipolar). The file's own comment:
  "One stock row (213 Decay, a plain 0..127 word) serves every glyph except TUNE
  until the Syntakt has rows of its own". So pan, fader, onoff and play render
  as the plain unipolar encoder knob with a number [D].
- Syntakt machine pages are `MachineParameterPageView` with paint `0x40030b84`
  (718 B). It calls `ParameterPageView` slot 4, then draws a type badge: bitmap
  at (0x1b, 0x1d), text "DIGITAL" or "ANALOG" at (0x25, 0x0d or 0x10), rules
  (0x15, 7, 0x34) and (0x15, 0x17, 0x34). Machine types 0x11, 0x20, 0x26, 0x28,
  0x2b add curve or envelope overlays via `0x4003acdc`, `0x4003ab44`,
  `0x40030436`, `0x40030874`, `0x400309fe`. A runtime type (64..71) takes the
  `default` branch: badge only. The badge is in the page paint, so row data
  cannot reproduce it [D].
- DT2 machine pages use the plain `ParameterPageView` paint and per-source
  pages (`SourcePageView` paint `0x40016eac`); ST `SourcePageView` reuses
  `0x40030b84` [D].
- Candidate Syntakt rows, not traced to painters **[O]**: PAN 0x50 (0..0x7f00,
  default 0x4000, kind 0x9e), VOL 0x51 (default 0x6e00, kind 0x9f), LEV 0x0a
  (default 0x6400, kind 0xe4), 0x1b8 LEV (kind 0x88), TUNE rows (kind 0x81, range
  0x2800..0x5800, flag 1) **[V]** as row data from the bytes (kinds are new).
  **[C]** Old: "No on/off or play row found". New: ST has 0..0x100 rows (36 of
  them), the on/off candidates being 0x45 and 0x8e "Env. Reset"/FENR (kind 0xb8,
  default 0), 0x55 and 0x9d "Amp Env Reset"/AENR (kinds 0xb7, 0xa4, default
  0x100), "Trig" rows 0x24, 0x29, 0x2e, 0x34 (kind -1); the DT2 on/off row 0x32
  (kind 0xc4) has no same-kind ST row. Painters are untraced, so which row gives
  the stock on/off look is **[O]**. No 4-state play row exists on ST (max 0x300
  rows: 0x1a5 "Cymbal Type" kind 0x82, 0x1cf "Bool Operator").

## 5. Lifetime and destructor rules [D]

Rows marked **[V]** were read from the image bytes on all three devices
(section 2.3 has the DN2 and ST addresses); the others are [D].

| Rule | Detail (DT2 1.17 addresses; DN2 pairs same, ST pairs same per 2.1) |
| --- | --- |
| Slots 0 / 1 | Destructor and deleting destructor per class (2.1). Nobody calls the destructor directly. |
| Close | **[V]** View slot 10 (`0x4011b1ca`): sets View+0x30 = 1 and mgr+0x22 = 1 (mgr = View+0x2c). Nothing is destroyed yet. **[C]** Skipped when View+0x1c..+0x20 holds the value 7. |
| Sweep | `0x4011c36c(mgr)`, under the manager lock (mgr+4, `0x4019e3ca`): for each closing View (`0x4011b216`, tests View+0x30) call slot 7 (`0x4011b422`; **[C]** old "detach(mgr)": it takes only the view, the mgr argument is ignored; it runs the 16-byte std::function entries at View+0x40..+0x44 with (view, View+0x2c) and clears View+0x2c), unlink the node (`0x401e4114`), release the shared_ptr (`0x40197d26(node+0xc)`), free the node (`0x4011eb5a`); then relayout `0x4011bfa6`, clear mgr+0x22. **[V]** DT2, DN2, ST. |
| Dtor timing | The destructor runs from the control block's dispose, when the last count drops, inside the sweep. |
| Remove by pointer | **[V]** `0x4011c1e8(mgr, sp)`: detach slot 7, unlink, release, relayout. Takes the lock. Returns whether a node matched. |
| Pop top | **[V]** `0x4011c314(mgr)`: unlink the last node, release, free it, relayout. Slot 7 is not called, so detach callbacks do not run. Takes the lock. |
| On-close hook | Detach callbacks only: View slot 16 (`0x4011b55c` default) adds one (runtime `VT_DETACH_ADD`). |
| NO on MultiChoice | Closes without calling the cb. Detach is the only signal. YES (10 or 0x31) calls cb(index) then closes. |
| Confirm | Callback runs after the window closed itself. YES = cb(true), NO = cb(false). |
| Popup | Auto-closes: tick slot 11 (`0x401193bc`; DN2 `0x4011ad30`) decrements +0x60 while > 0 and byte +0x30 is 0; at 0 calls slot 10, then runs and clears the std::function at +0x74. Initial counter = timeout helper / 2 (DN2 `0x40055b3a`); pip counter +0x70 = `(period - 1 + 4*counter) / period`. |
| Progress | Setter `0x4011962a(win, value, max)` (DN2 `0x4011af9e`, same hash) writes +0x6c and +0x70 under the window lock and invalidates. Byte +0x74 = indeterminate, animated by tick slot 11. Title setter DN2 `0x4011aff2`, DT2 `0x40119680` [O]. |
| Menu with filter | VerticalMenuView holds an `EncoderFilter` at +0xb0 whose block ctor starts a refill timer (`0x40111b68`), so the destructor must run. |
| NameView | Clipboard cleared on close (`0x40117d18`). |
| Page views | Never pushed or destroyed by the runtime: members of the live MainScreenView set, built once at boot. |
| ParameterPageView dtor | 152 B on DN2 vs 130 B on DT2: the virtual call (slot 0) is fine, never assume a member list. |

### 5.1 Control-block shapes

**[C]** Old claim: classes are `make_shared` inplace except ProgressWindow, which
is an explicit `_Sp_counted_ptr<T*>`; DN2 has no inplace Progress type; ST
Progress unknown. New, from RTTI typeinfos, vptr-literal datarefs and call sites
**[V]** on DT2, DN2 and ST: both shapes exist for ConfirmWindow, PopupWindow,
NameView and ProgressWindow on every device. The raw shape (`new T`, then a
0x10-byte block {vptr, 1, 1, T*}) is used at: Progress DT2 4 sites, DN2 3, ST 4
(e.g. ST `0x40058af8` "FORMATTING DRIVE": `new 0x88`, ctor `0x400fe4c4`, `new
0x10`); the inplace shape (block 0x98 = 0x10 + 0x88, vptr literal = inplace
vtable + 8) at: Progress DT2 8 sites (helper `0x401b86b4`, block vptr
`0x401ed378`), DN2 6 (vptr `0x401e6910`), ST 1 (helper `0x4017d6c4`, vptr
`0x401c8904`). Other classes: MultiChoiceWindow, MessageWindow: inplace only on
all three; LargeConfirmWindow: inplace on DT2 and ST, no control-block type on
DN2; BlockerWindow: inplace on DT2 only; TextWindow: no control-block type on
any device **[O]** (how it is pushed is unread). Menus: [D], not rechecked. A
wrapper must not assume one shape per class; either shape is accepted by the
manager because release goes through the block's own vptr.

| Shape | Layout | Classes with sites (DT2 / DN2 / ST raw sites; inplace sites) |
| --- | --- | --- |
| `make_shared` inplace | block 0x10 + object, block = {vptr, 1, 1, ptr = block+0x10}, object at block+0x10 | Confirm (DT2 48 refs, DN2 37, ST 30), Popup (46, 50, 35), NameView (20, 17, 6), Progress (8, 6, 1), MultiChoice (1, 1, 1), Message (1, 1, 1), LargeConfirm (3, 0, 1), Blocker (3, 0, 0). VerticalMenuView 0x1ac: the shared_ptr holds the View sub-object, so the runtime converts [D] |
| `_Sp_counted_ptr<T*>` | `new T`, block {vptr, use 1, weak 1, ptr at +0xc}; dispose deletes via slot 1 | Confirm (1, 1, 4), Popup (1, 1, 10), NameView (3, 3, 5), Progress (4, 3, 4); DT2 example `0x40028b54` ("UNLOADING %d SAMPLE%s": new 0x88, ctor `0x401196c4`, vptr `0x401f0740`, push `0x4011c08a(*(owner+100), &sp, 0)`) **[V]** |

Control-block vptr literals (the ConfirmWindow, MultiChoiceWindow and NameView
inplace literals of all three devices equal the typeinfo-derived inplace vtable
+ 8 **[V]**):

| Type | DT2 | DN2 | ST |
| --- | --- | --- | --- |
| ConfirmWindow | 0x401ed3b0 (`cf.window.site.confirm_cb_vptr_lit`) | 0x401dd7e4 (the DN2 `confirm_vptr_lit` anchor is not declared) | 0x401c2548 |
| MultiChoiceWindow | 0x40204fb4 | 0x401edba4 | 0x401d1df4 |
| NameView | 0x401ef190 (`cf.window.site.name_cb_vptr_lit`) | 0x401e0fd8 | 0x401cbb0c |
| Progress `_Sp_counted_ptr` (raw) | 0x401f0740 | 0x401e6884 **[C]** (the finding said none for Progress; the literal is stored at DN2 `0x40085d36`, `0x400aec26`, `0x401a7cf6`) | 0x401cf474 **[V]** |
| Progress inplace | 0x401ed378 | **[C]** 0x401e6910 (the type exists) | 0x401c8904 **[V]** |
| PopupWindow, TimeoutView, TapTempoView | inplace | inplace type exists, vptr not declared | not read |
| LargeConfirm | inplace 0x401ed394 | **[V]** no control-block type and no static ctor caller | inplace 0x401d43ec **[V]** |
| Blocker | inplace 0x401edf98 | **[V]** no type, no ctor record | **[V]** no type, no ctor record |

Class pairing note: ST literal = vtable address + 8 (ConfirmWindow 0x40240cb4,
MultiChoice 0x4024138c, Progress 0x402418e4, View 0x40241efc).

### 5.2 Reentrancy and modality

- Remove-by-pointer, pop-top and the sweep take the manager lock. A close or
  detach callback must not push, remove or sweep from inside them [D, from the
  lock use; not tested **[O]**].
- The toast is drawn by the main screen only. It is not visible while a menu or
  dialog is open [D].
- Confirm key handler is modal: 10 = YES, 12 = NO, TRIG keys 0x19..0x28
  swallowed unless the flag is set, everything else swallowed.
- MultiChoice: vertical UP 11 / DOWN 14, horizontal LEFT 13 / RIGHT 15; YES
  selects, NO closes without cb.
- VMV key: YES id 10 or 0x31 = action, UP 11, DOWN 14.

## 6. Per-device differences a device-neutral API must absorb

| Area | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| Key ids (event+0xc word) | YES 10 or 0x31, NO 12, UP 11, DOWN 14, LEFT 13, RIGHT 15 | same (dialogs strict-hash equal) | YES 12, NO 13, RIGHT 17, second YES (LEVEL push) 48; decoder table `0x401d7a48` is not the identity; cursor keys 15..17 act on flag bit 0, YES / 0x30 on bit 4. Already device data in `[input.keys]` |
| Machine page class | `SourcePageView` (paint `0x40016eac`, 532 B) | `MultiSourcePageView` (`0x400165a4`, 512 B; DT2 `0x40018118` 440 B; key 292 vs 720 B), no pair; MasterPageView and ParametersSeqNoteView paints differ; MachineParameterPageView key 6 B (delegates) vs 818 B | `MachineParameterPageView` paint `0x40030b84` with type badge; SourcePageView reuses it |
| Parameter code count | 0x113 | 0x141 | 505 (0x1f9) **[V]** (the grid paints compare the code against these) |
| Template rows | 6 distinct (4.1) | 5 distinct, `play` reuses encoder | 2 distinct (0xd5, 0x9e) |
| Value text path | one switch | one switch, 600 B larger | std::function per code |
| Page view sub-object | `view+0x68` read at +0x4f314 (helper `0x4006aa32`); `view+0x6c` calls `0x4005ab0e` | +0x4f358 (helper `0x4006538e`, loose); `view+0x6c` byte at +0x268 | not read |
| UIStates | +0x48 string, +0x4c timeout | +0x45 suppress byte, +0x48, +0x4c | getter `0x4016ea6e` |
| Class sets | sampler classes (SamplerView, SampleListView, SamplePicker, ManualSlice*, AssignPrompt, SampleBrowserPopupMenuView, FreeSpaceMenuView), MachineSelectionView, KitBrowser, KitManager, LedSettingsMenuView, TrigModeMenuView, QuickNoteMenuView, DesignerVerticalMenuView | no sampler; DN2-only: VoiceMenuView, ArpSetupMenuView, ChordMemoryEditorMenuView, NoteEditorMenuView, CenterPositionMenuView, TrigToChordMemoryView, KeyboardSetup; DesignerVerticalMenuView exists (0x4008a100) | TrigModifierPageView (vtable 0x401ca9e0), TrigModListView (0x401cc4f8), SoundMenuView, SoundSetupMenuView, GlobalParamsMenuView, RetrigSeqMenuView, PrePostRoutingMenuView, AudioTestMenuView, AnalogControlView, AnalogCalibration*MenuView, MachineParamPageCopy, DiddySettingsMenu (DT2 DigisharcSettingsMenu), RawControl::* |
| Machine list | `MachineListView` | all loose | different code; via `[ui.machine_list]` |
| FX pages | FX/DEL/REV/CHO | present | `fx_slots = 0` |

Anchors missing on st-1.42 relative to dt2-1.17 [D]: `compact_set_rect`,
`popup_make`, `shared_ptr_as_view` (DT2 `0x401b9170`, 42 B, no hash pair),
`shared_ptr.move` (2 of 4 candidates), the data anchors `view_vptr_lit`,
`confirm_vptr_lit`, `multichoice_vptr_lit`, `progress_vptr_lit`,
`main_screen_vptr_lit`, `sp_view_cb_vptr_lit` (RTTI gives them), and every
FX and source page anchor (`page_desc`, `source_*`, `fx_*`). ST-only:
`descriptor.range`, `value_class_b`, `descriptor.direct.*`, `syn_table.*`.
DN2 missing: the `confirm_vptr_lit` anchor; vptrs of Popup, TimeoutView and
TapTempoView; the page-view control block vptr.

Fonts on ST: main `0x402aa114`, narrow-value `0x402a76a4`, large `0x402a7b80`;
headers and width tables equal DT2 `0x402a9be0` / `0x402a7170` (6 bytes differ,
probably embedded pointers) [O]. Large font data DN2 `0x4029217c`, DT2
`0x402a764c`.

Font and bitmap data differ per device; offsets and constants do not (strict
hash). DT2 unwrapped but reusable views found [O]: TagSelector `0x4021bd84`,
TapTempoView `0x4021bee4`, TimeoutView `0x4010cd5c`, HelpBubbleView
`0x400f6e8e`, TrackSelectionView, QuickMuteMenuView, SongModePopup.

## 7. Corrections to finding 71

| Mark | Old claim (71) | New |
| --- | --- | --- |
| [C] | DN2 pairs for find-by-class, find-by-pointer, render, frame tick, remove view, pop top, sweep, key / encoder / dispatch walks are "none", "size-only" or "not resolved" | All pair `same` by strict hash: DN2 `0x4011d7ba`, `0x4011d878`, `0x4011d60a`, `0x4002e322`, `0x4011db5c`, `0x4011dc88`, `0x4011dce0` (DT2 `0x4011be46`, `0x4011bf04`, `0x4011bc96`, `0x40032992`, `0x4011c1e8`, `0x4011c314`, `0x4011c36c`) |
| [C] | Size-only DN2 menu pairs need a hash check | The check passes for Menu, VerticalMenuView, CompactVerticalMenuView and MenuWithPopoutSideBarsView. Only MachineListView ctor, ModDestListView ctor and the ParameterPageView paint, key and encoder are loose |
| [C] | LargeConfirmWindow ctor A has no DN2 pair | Pairs same: DN2 `0x40111740`, DT2 `0x4010fdcc` |
| [C] | BlockerWindow has no ctor pair | DN2 has the class and vtable `0x402063dc`; no ctor record exists, so still no ctor pair |
| [C] | ProgressWindow is "a make_shared object of 0x88 bytes" (s3, s5) | **[V]** Both: on DT2, DN2 and ST there are raw `_Sp_counted_ptr<T*>` sites (DT2 4, DN2 3, ST 4, e.g. DT2 `0x40028b54`, ST `0x40058af8`) and inplace sites (DT2 8, DN2 6, ST 1). The earlier "DN2 has no inplace type for Progress" is wrong (DN2 inplace vptr `0x401e6910`); DN2 has none for LargeConfirm or Blocker. The ST report's "all make_shared" is wrong for Progress (raw at 4 of 5 sites) |
| [C] | VerticalMenuView on ST pairs like DT2 and DN2 (reports: all menus same) | **[V]** Only Compact and Popout menus pair on ST. ST VerticalMenuView has another ctor (316 B), no `LedHandler` base, 35 slots, and slots 31..35 loose or different |
| [C] | Slot 46 is an empty stub on DN2 and absent on DT2 | **[V]** One real 106-byte function on both (the position-8 cell paint), no cfdb record |
| [C] | Descriptor row 0 at `0x4020f594` (DT2) and `0x401f839c` (DN2) | **[V]** `0x4020f59c` and `0x401f83a4`: the anchors are row 0 |
| [C] | PopupWindow auto-close is [O] (s2 lists View slot 11 only as "per-tick update") | Resolved: slot 11 is the countdown and closer (5) |
| [C] | ProgressWindow update API [O] | Resolved: setter `0x4011962a` (DN2 `0x4011af9e`) writes current and max (5) |
| [C] | s2 says nothing about page grids | The 4 x 2 grid, 7-pitch page dots and the slot 45 / 47 / 49 contract are covered in section 3. Slot map: 45 cell paint, 46 extras hook, 47 code of encoder N (DT2 `0x40069628`, DN2 `0x40063f24`), 49 parameter object for (view, code, track) (DT2 `0x400695fa`, DN2 `0x40063ef6`), 59 enabled-cell test (DT2 `0x40199d12`, DN2 `0x4018a56e`) |
| [C] | s8 VMV paint slot 31 is DT2 `0x4011a234`, DN2 `0x4011bba8` | Confirmed same hash |
| [C] | Syntakt not covered | ST framework, dialogs, menus, toast, scrollbar and primitives pair by strict hash with DT2: 49 of 52 probed functions |

The DT2 report counts a second table clash: `ports/fw/param.toml` line 13 and
`tools/coldfire/paramtable.py` say 60-byte rows without naming the second table.
Two tables exist: rodata descriptor rows (stride 0x3c) and the RAM value-class
rows (stride 0x44 on DT2 and DN2, 0x54 on ST). Treat as a doc gap in
`param.toml` [O].

## 8. Open items [O]

- Which painter and formatter each template code runs on DT2 and DN2 (glyph
  mapping), and the DN2 formatter kinds that add about 600 B. The row data
  (4.1) is verified; the mapping from row to knob glyph is not.
- How TextWindow is pushed (no control-block type on any device); whether the
  DN2 LargeConfirm ctors are dead (no static caller, not a proof); what fills
  the View+0x1c list whose value 7 vetoes close.
- Why `native_page/dots.rs` draws 4x4 + 2x2 XOR dots (section 3 verdict: it
  matches no stock call); which stock row gives the on/off look on ST.
- Syntakt template rows: PAN 0x50, VOL 0x51, LEV 0x0a, on/off and play rows;
  which painters they select.
- Syntakt anchors listed in section 6 (`popup_make`, `compact_set_rect`,
  `shared_ptr_as_view`) and the vptr literal anchors, derivable from RTTI.
- Where the main screen draws the toast (x, y, font); title setter DT2
  `0x40119680`; Message, Large confirm and TextWindow in depth on DT2.
- Reentrancy limits of close and detach callbacks (section 5.2): not tested.
- Per-page title: none on parameter pages; whether the name is shown anywhere.
- DN2 `ParameterPageView` dtor extra member (22 B).
- Font data difference of 6 bytes between ST and DT2.
- Pairing diffs not read: ParameterPageView key and encoder on DN2 (loose),
  DN2 MachineParameterPageView key, MasterPageView and ParametersSeqNoteView.
