# Key releases the firmware drops: the swallow map of the button decoder (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified against image bytes by a second agent (2026-12-21), **[D]** read once or measured once here, **[O]** open, **[C]** corrects an earlier claim. The run-time measurements stay [D]. Addresses are per device; the code is the same on all three (same hash on DT2 and DN2, same shape on ST). Earlier notes: [finding 155](155-key-event-path-module-views-and-naming-screen.md) (key path), [shortcuts plan](../plans/shortcuts.md) 8.5 and 8.5a. Probe: a scratch Vitest over a stock session (`dsp: 'zero'`), `pc.probe` counts at the walker and the decoder, guest reads of the swallow map; nothing committed.

## Result

- **The stock firmware drops the release of a key that a view swallowed [D].** The button decoder queues no record for such a release, so the walker never runs for it: no view, no release callback, no hook on the walker (our `core/input`) and no listener of the runner sees it. **[C]** finding 155 section 1 says "every key event of the panel passes this function once"; that holds for presses and for releases the firmware did not swallow, not for a swallowed release.
- **Measured on DT2, DN2 and ST [D].** The swallow bit was set by the press, cleared by the release, and the walker was entered for the press and not for the release. The control keys (no swallow) entered the walker for both.
- **The decoder runs in interrupt context [D]**, at IPL 3 inside the panel UART receive interrupt, not in the UI task. Any hook at the swallow branch runs there.

## 1. The decoder and its swallow branch [V]

`cf.input.fn.key_decoder` (`void f(u32 channel, u32 new_mask)`, ports/fw/input.toml) compares the new mask of a channel (8 keys) with the previous one (`prev_mask` byte per channel) and walks the 8 bits. For each changed bit it builds a flags word and queues a 16-byte type-0 record (code at +4, flags at +8, time at +0xc) with the queue post function (`jsr (A4)`).

Release branch (bit now clear), end of the per-bit work, DN2:

```text
4011fecc  move.b (0,A3,D2),D1b      ; swallow map byte of the channel (A3 = 0x445a2e10)
4011fed0  move.l D3,D7 ; and.l D1,D7 ; tst.b D7b
4011fed6  beq.w queue_record        ; not swallowed: post the record (0x4011fdda)
4011feda  move.l D3,D0 ; not.l D0 ; and.l D1,D0
4011fee0  move.b D0b,(0,A3,D2)      ; clear the bit
4011fee4  bra.w next_bit            ; skip the post (0x4011fe22)
```

**[C]** The flags word (tap bit 0x10, FUNC bit 0x2) is in D0 only at +0x24e (4011feda on DN2), before the site's own `move.l D3,D0; not.l D0; and.l D1,D0`, which overwrite D0 with the new map byte. It is not in D0 at the `bra.w`. A hook must save D0 first or replace those three instructions. **[V]** The mask byte (`key_down` may read it, **[D]**) is updated at the end of the function either way, so `key_down(k)` is right while the event is missing.

| | DT2 1.17 | DN2 1.12 | ST 1.42 | Mark |
| --- | --- | --- | --- | --- |
| Decoder (hash 157be8bc... DT2 and DN2, 63fa77e1... ST, one function each) | 0x4011e318 | 0x4011fc8c | 0x40103094 | **[V]** (640 bytes each; hash unique per image) |
| Hook site +0x24e, bytes `2003 4680 c081`, reached only by fall-through from the `beq.w` at +0x24a (a swallowed release) | 0x4011e566 | 0x4011feda | 0x401032e2 | **[V]** |
| Skip site: `bra.w` at decoder +0x258, bytes `6000 ff3c`, preceded by the clear at +0x24e to +0x254 | 0x4011e570 | 0x4011fee4 | 0x401032ec | **[V]** (DN2 0x4011fee4 named; the bytes on each image) |
| Skip target (next bit) | 0x4011e4ae | 0x4011fe22 | 0x4010322a | **[D]** |
| Swallow map (one byte per channel, one bit per key) | 0x44dc8624 | 0x445a2e10 | 0x44464fd4 | **[V]** |
| Mask byte (tested by the setter; whether `key_down` reads it is **[D]**) | 0x44dc8644 | 0x445a2e30 | 0x44464ff4 | **[V]** address as tested by the setter |
| Setter, sets the map bit if the key is down (`void f(u32 key)`, key to bit through a table; `btst` on the mask byte before the OR into the map) | 0x4011e264 | 0x4011fbd8 | 0x40102fe0 | **[V]** |
| Wrapper, key from the event (callers) | 0x40114934 (35 sites) | 0x401162a8 (28 sites) | 0x400f973c (24 sites) | **[V]** counts |
| Wrapper, key by code (callers) | 0x40114958 (15 sites) | 0x401162cc (14 sites) | 0x400f9760 (17 sites) | **[V]** counts |

The setter's DN2 callers are MainScreenView::vfunc_2 and the two wrappers. Stock views call a wrapper when they consume a press: MainScreenView, ParameterPageView, PatternGridView, SongEditView, SongModePopup, PatternSelectView, TimeoutView, ModSetupView and the menus, among the 28 and 14 sites. So the set of swallowed keys depends on which view is on top and the key, not on a table; the measurement below found the ones that are reachable from the main screen.

## 2. Context

**[V]** on DN2: one caller of the decoder, the UART byte handler 0x4011ffbc (call at 0x40120064); `vector_154_handler` 0x40001f1a drains a 0x3ff-masked receive ring and does `jsr (A0)` per byte at SR 0x2300 (IPL 3, interrupt context). **[V]** ST: ModSetupView::vfunc_2 0x400e0e30 calls the wrapper 0x400f973c at 0x400e11f8. **[D]** DT2 and ST handlers (0x4011e648, 0x401033c4) were confirmed only as 264-byte functions, not as callers of the decoder. The rest of this section is **[D]**.

The decoder has no direct caller. Its one reference is a function pointer given to the UART setup (`FUN_4000243e(0x2625a, handler)` in the init function, DN2 0x400cedfc; DT2 0x400cc9c8 passes 0x4011e648; ST 0x40082578 passes 0x401033c4 to the same kind of setup). The handler (DN2 0x4011ffbc, DT2 0x4011e648, ST 0x401033c4) is a byte-wise state machine on the panel serial stream: the first byte of a frame selects the type (high nibble 2 is "button mask", 3 "encoder", 7 other), then it calls the decoder with the channel and the mask byte. It is called from the receive interrupt (`vector_154_handler`, DN2 0x40001f1a, which drains the receive ring and calls the stored function pointer per byte). So the decoder runs in the interrupt, and the `pc.probe` hits are all at IPL 3 (last column below). The record goes to the UI queue; the UI task pops it later and builds the `KeyEvent` for the runner and the walker (finding 155).

## 3. Measurement [D]

Setup: stock image, `dsp: 'zero'`, daemon of the lane, paused session stepped in emulated time. Probes: `pc.probe` at the walker entry and the decoder entry. Per key: hold FUNC (second pass), press the key, wait 400 ms, read the map; release, wait 400 ms, read the map and the probe counts. Release deltas are the clean figure (the press delta carries lagging earlier events). Keys tried per device: YES, NO, PLAY, DOWN, FLTR, SRC, with and without FUNC; a first scan with 80 ms waits covered 17 keys on each device and found the same keys and no others.

| Device | Key | Map byte after press | after release | Walker hits at the release | Decoder hits at the release | Decoder IPL |
| --- | --- | --- | --- | --- | --- | --- |
| DT2 | FUNC + FLTR | 0x04 at byte 0 (set) | 0 (clear) | **0** | 1 | 3 |
| DT2 | FUNC + SRC | 0x02 at byte 0 (set) | 0 (clear) | **0** | 1 | 3 |
| DT2 | YES, NO, PLAY, DOWN (control, with and without FUNC); FLTR and SRC without FUNC | 0 | 0 | 1 | 1 | 3 |
| DN2 | FUNC + FLTR | 0x04 at byte 0 (set) | 0 (clear) | **0** | 1 | 3 |
| DN2 | FUNC + SRC | 0x02 at byte 0 (set) | 0 (clear) | **0** | 1 | 3 |
| DN2 | the same controls | 0 | 0 | 1 | 1 | 3 |
| ST | FUNC + DOWN | 0x20 at byte 3 (set) | 0 (clear) | **0** | 1 | 3 |
| ST | YES, NO, PLAY, DOWN, FLTR, SRC (control, FUNC or not), and FUNC + the others | 0 | 0 | 1 | 1 | 3 |

On the press of each swallowing chord the walker was entered once (the press reaches the stock walker, which is how the view calls the setter). The mask bit of the swallowed key was set after the press and clear after the release, so `key_down` stays correct.

Why these keys: on DT2 and DN2 FUNC + a page key (here FLTR and SRC) is consumed by the stock page view; on ST FUNC + DOWN is consumed by ModSetupView (0x400e0e30, call at 0x400e11f8). The scan did not try every view; other views swallow other keys (section 1).

## 4. What it means for us [D]

- The walker hook never sees the release of a swallowed key, on any device. Plan 8.5a assumed it does (rule 7: "an up whose entry is 0 goes to the stock walker"; and the stale-entry rule said only a masked interrupt could lose an up). **[C]** the assumption that every up reaches the walker is wrong for the keys above.
- `core/input`'s capture entry of such a key stays `FIRMWARE` after the release until the next new down (counted `KC_STALE`); a subscriber's `held` state stays set (a chord whose hold key or trigger is that key never gets its `off`).
- Nothing in the walker's path can recover it; the only place with the release is the decoder, in the interrupt.

## The UI event queue and its dispatch

Verified against the image bytes by a second agent on 2026-12-21 **[V]** unless marked.

- **Push.** DT2/DN2 0x40001896, ST 0x40001c0e, `f(Queue*, u32 item)`; the item is a pointer to a record. It raises SR to 0x2700, stores the item at buf (+0x14)[wr], sets wr = (wr+1) & mask (mask at +0x10, wr at +0x18), increments count (+4), posts the waiter through &q+8 and restores SR. There is no full check. The queue holds 0x400 items (init `pea 0x400` at DT2 0x4003324e, DN2 0x4002e8d0, ST 0x4000a658).
- **Queue objects:** DT2 0x40966f3c, DN2 0x4059e214, ST 0x405d4a7c. The decoder's RAM pointer to the queue (DT2 0x402b45a0, DN2 0x4029f0d0, ST 0x402d5318) is set by DT2 0x4011e108 (called from the main task at 0x40033996), DN2 0x4011fa7c (0x4002ee9c), ST 0x40102ef8 (0x4000ad36), with the same queue the loop pops. Every reader of that pointer pushes through it (DT2 0x4011df48, 0x4011e318; DN2 0x4011f8bc, 0x4011fc8c; ST 0x40102d38, 0x40103094).
- **Type-0 key record, 16 bytes:** +0 type, cleared to 0; +4 key code (translated: the tables DT2 0x4020b150 and DN2 0x401f3dec give scan index + 1, ST 0x401d7a48 is a real permutation); +8 flags (8 or the modifier word, plus 0x40/0x20 on the first/second hold); +0xc timer from 0xfc07000c.
- **Record storage.** Key records come from a static ring of 128 slots: DT2 index 0x44dc760c, slots 0x44dc7610 (the index advances by 0x10 and resets past 0x7f0); DN2 index 0x445a1df8, slots 0x445a1dfc; ST index 0x44463fbc, slots 0x44463fc0. A second ring of 64 slots holds type-1 encoder records (DT2 index 0x44dc759c, base 0x44dc719c, cap 0x3f0). More than 128 unpopped key records would overwrite slots that are still queued.
- **Pop and dispatch.** Only the main OS task pops this queue: loop head and pop at DT2 0x40033d00/0x40033d06, DN2 0x4002f178/0x4002f17e, ST 0x4000b2d2/0x4000b2d8; the pop blocks while count is 0. Dispatch is a jump table on the byte at record+0, bounded by `moveq #0x29` (ST `#0x24`) and `cmp.l D0,D1; bcs` to the loop head: types above the bound are skipped with no assert and no log. Type 0x80 is skipped on all three devices. What each table entry does was not decoded **[O]**; the first agent's list of handled types is **[D]**.
- **Other pops.** The other uses of the pop routine take other queues (DT2 9 sites, DN2 10, ST by literal references); register-held pops (for example DT2 0x4011f08e on 0x44e15c14) use other static queues.
- **Anchors.** `cf.view.site.ui_loop` and `cf.view.hook.ui_loop` cover the pop `jsr`: the cf_words pattern `4eb9 40001928 588f 7229 2440 7192 b280 65e8` matches once on DT2 (0x40033d06) and DN2 (0x4002f17e); ST resolves by the cf_func hash 79e8b624e678 (one function, 0x4000abd6) at +0x702 = 0x4000b2d8, with the queue literal at +0x6fe.
- **No code in the repo peeks queue records.** `safe_key` uses `key_down` (the bitmap) and `queue_room` (runtime/platform/input/src/cf/input.c) reads only count and mask.

## core/input lives for the whole run [D]

The store `key_dropped` of core/input is read by the interrupt stub through a raw pointer in the UI queue, so core/input must never go away while a record is queued. It does not: core/input is a framework module that `patchkit` links into the image (`devices/*.toml` `[patch_sets]` list `core/input`; docs/MODULES.md: "Core modules ... are patched into the image"), and the registry row `ui_record_consumers` is filled at that link, not at run time. The run-time load, unload and reload of `runtime/core/src/rs/src/package/reload/` act on store modules and services (`.dkm`, `.dks`), never on an image module. So the hook, the store and the consumer row have one lifetime, the run's, and no unload path needs to clear them.

## 5. Open

- **[O]** The runner's listeners at Brain+0x94 are not known (finding 155), so whether any of them also depends on the missing release is open.
- **[O]** The full list of swallowing views and keys on each device: the 28 and 14 wrapper sites were counted, not classified.
- **[O]** Whether any firmware code reads the map bit between the press and the release (only the decoder was found).
- **[O]** What each entry of the main task's dispatch table does (section "The UI event queue and its dispatch"); only that types above the bound and type 0x80 are skipped is [V].
