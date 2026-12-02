# Syntakt 1.42: what the SMP click (sample picker) needs

Static reading of `st-1.42` MAIN (`section_3_MAIN_OS.bin`, loaded at 0x40000400 + file offset), the port declarations and the machines service. No emulator run, no edit. Marks: **[D]** read once here, **[O]** open, **[C]** corrects an earlier claim. Section "Verification" below is the second-agent byte check of the addresses (**[V]** only where that check read the bytes: the addresses, the decoder table, the encoder click ids and the hook rules); the rest stays as marked. The st `smp-click` device test now exercises the encoder click ids and the hook rules: a click on encoder B (id 41) opens the picker. Context: [170](170-syntakt-peer-picker.md), [153](153-syntakt-view-keys.md), [177](177-syntakt-machine-registration.md), [142](142-syntakt-sample-storage.md), `docs/design/machine-page-click.md`.

## Result

- **[D]** The picker needs no new screen anchors on st. The click needs three things that are missing: the two page hooks on st, an encoder-click key base per device, and a st list of held mode keys. All three are small.
- **[C]** Finding 170 ("the Syntakt has no module screens, `core/ui` has no screen anchors for st-1.42") is stale. Commit `775402264` (merged, branch `st/ui-screens`) resolved `cf.text.fn.width`, `cf.view.fn.view_ctor`, `cf.window.fn.name_ctor`, `cf.window.site.name_cb_vptr_lit` and `cf.text.data.font_large` on st (marks V in `ports/fw`); `cab2e0454` added the Syntakt half of the `ui-views` device test. What st still lacks is the page canvas (below), which the picker does not use.

## Verification (second-agent byte check, `st-1.42` section_3_MAIN_OS.bin, base 0x40000400)

**[V]** byte and table reads, each against the image:

| anchor | bytes / value | rule patchkit needs (`tools.firmware.catalog emit-rule st-1.42`, resolves back to the address) |
| --- | --- | --- |
| 0x400311d4 `MachineParameterPageView::vfunc_2` | `598f 2f03 2f02` (subq.l #4,SP; move.l D3,-(SP); move.l D2,-(SP)) | `cf_func hash 0e1cff1b3441066f71c660e0e3d1199c offset 0 len 6` |
| 0x4004488e `SourcePageView::vfunc_2` | `4ef9 400311d4` (jmp.l) | `cf_vtable_slot class SourcePageView slot 2 offset 0 len 6` (a function hash is shared by every `jmp.l` thunk) |
| 0x40030070 turn handler (slot 17) | `4fef fff4 48d7 040c 246f 0010` (lea -0xc(SP),SP; movem.l; move.l 0x10(SP),A2) | `cf_func hash 2b04049d44fe6b195c5b281582692817 offset 0 len 8` |
| 0x4001ff74 `view_track` | `2f0a 246f 0008 2052` | already declared: hash cedb2a1ea2dbc72965b79e3f95f41157 ordinal 1 len 4 |
| 0x40102f40 `key_down` | `2f02 202f 0008 41f9 401d7984` (table by id) | already declared: hash 1ffd7e389bfa418309caabcfbe980b9f len 4 |
| 0x40012b6e `set_value` | `4fef ffd4 48d7 0cfc` | already declared: hash 88d9b1f3648a5f06762e48e5f2470ea7 len 4 (mark O on st in param.toml, now body-read, see C) |

- **[V]** SourcePageView vtable symbol 0x401ca374: words offset_to_top 0, typeinfo 0x401ca368 (name `14SourcePageView`), then slot 0 at 0x401ca37c. The ctor (0x40044a92, store at 0x40044b70) writes **0x401ca37c** into the view: `view[0] == 0x401ca37c` is the class test. **[C]** the brief and the earlier text gave 0x401ca374. Slot 2 = 0x4004488e, slot 17 = 0x40030070 (inherited), slot 21 = 0x40037e50, slot 47 = 0x40044c54, slot 49 = 0x40037d70.
- **[V]** the encoder click ids: decoder table 0x401d7a48, channel 5 (words at +0xa0) reads 46,45,44,41,40,43,42,47 for bits 0 to 7; channel 6 bit 0 = 48. Panel code = channel*8 + bit + 1 (`[panel]`), and `[[panel.group]] encoder_push` codes 45,44,47,46,43,42,41,48 (A to H) therefore give ids 40,41,42,43,44,45,46,47 (A to H = 0x28 + e); LEVEL push (panel code 49) = 48. DT2/DN2 use 0x29 + e.

**Unknown A: is a shot track's SRC page a SourcePageView on st?** **[D]** Yes by construction. `MainScreenView`'s page builder (0x400351fa, called from 0x4016f060) makes one `SourcePageView`, one `AmpPageView`, `FilterPageView`, `FxPageView`, `MasterPageView`, `ParameterPageView` and the rest (decompiled list of shared pointers); the SRC page of a machine track is the single `SourcePageView` instance rebound to the selected track (view+0x74 track reference, slot 47 maps encoder to code), as on DT2 where it was **[V]** on a run (finding 50). The only other `MachineParameterPageView` subclasses are `AmpPageView` (AMP) and `MidiParameterPageView`. A shot track's machine type changes the rows, not the page class. The SRC-key to SourcePageView binding itself was not read; step 5's device test observes it (click on B opens the list on the SRC page).

**Unknown B: can patchkit hook a bare 6-byte `jmp.l` thunk?** **[D]** Yes. `cf_site` (`packages/patchkit/src/prim.rs`) needs whole instructions covering the 6-byte jump, so one 6-byte instruction suffices; the written site is `jmp.l to` and `cf_tail` re-emits the displaced instructions by `relocate_insn` (an absolute `jmp.l` has no PC-relative operand, so it is copied) then `jmp.l ret`. A tail hook of the thunk therefore runs the service then jumps where the thunk jumped (to the shared handler). The rule is the `cf_vtable_slot` above. Confirmed when `port_resolve` writes the site facts (step 3).

**Unknown C: `dk_param_set` on st (finding 178 [O]).** **[D]** The call shapes match DT2. `FUN_40037e50` (ParameterPageView slot 21, `(view, code, track)`, reached through `AmpPageView#21` and all page classes) ends in `(*view + 0xc4)(view, code, -1)` and `(*obj + 0x28)(obj)` like the services' `page_value`; `FUN_40037d70` (slot 49) is a 16-byte shim to `FUN_4001c422(view, code, track)` which picks the object by code class. `FUN_40012b6e` (set_value) clamps by the row range, then calls object slots 0x24 (accept), 0x78 (store with track, notify, redraw) and 100 (record), then 0x28: the same seven arguments as the DT2 body (obj, code, raw, track, notify, record, redraw). So the API is not different on st. What this does not show is whether a write lands in the stored block for a run-time machine row (finding 178 [O]; finding 176 shared B/C rows): that needs a run, which is step 5's pick assertion. No `dk:dev` look was run: the session class cannot be read by eye.

## Step 4 design (hook wiring) **[D]**

- Key: hook `cf.page.hook.source_key` at the `SourcePageView` slot 2 thunk (port rule `cf_vtable_slot`, 6 bytes, kind `tail`: `port_resolve` accepted the site). Only the SRC page reaches the thunk, so no class filter is needed for the key; the stock handler runs after the hook through the displaced `jmp.l`.
- Turn: hook `cf.page.hook.source_turn` at the shared handler 0x40030070 (rule `cf_func`, 8 bytes). It sees every `MachineParameterPageView` turn (SRC, AMP, MIDI). The click-only variant only calls `Detector::turn(view)`, which cancels a click only for the view whose press the detector saw (a SourcePageView press), so no class filter is needed; it never consumes (returns 0). The vtable value 0x401ca37c remains the optional hardening check.
- Service: `peer-audio` `service!` block takes `source_key` and `source_turn` (click-only turn); `module.toml` `[[hook]]` entries for st; `mf_key_hook` in `hooks-common.s` is already device-independent.
- Device proof (step 5): `modules/machine/digikit/shot/tests/syntakt/`: press and release of encoder B on SHOT's SRC page opens the pool list; NO closes it; press, turn, release shows no list; a stock machine's SRC page is unchanged; the pick sets SMP (finding 178 [O]).

## 1. Page key and turn handlers [D]

| role | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| key handler (vfunc_2) | 0x400181fe `SourcePageView` | 0x40016480 `MultiSourcePageView` | 0x400311d4 `MachineParameterPageView::vfunc_2`; `SourcePageView::vfunc_2` 0x4004488e is a 6-byte `jmp.l` thunk to it |
| turn handler (vfunc_17) | 0x400184ea | 0x4001704e | 0x40030070 (`MachineParameterPageView`, inherited unchanged by `SourcePageView` and `MidiParameterPageView`) |
| entry bytes | `link.w; movem.l` (8) | `lea; movem.l` (8) | key: `subq.l #4,SP; move.l D3,-(SP); move.l D2,-(SP)` (6 bytes, three 2-byte instructions); turn: `lea -0xc(SP),SP; movem.l {D2 D3 A2},(SP)` (8) |
| arguments | 4(sp) = view, 8(sp) = event | same | same |
| event fields | code +0xc, flags +0x10 | same | same: `FUN_400f978c` reads +0xc, the flag accessors read +0x10; bits press 0, repeat 3, release 4 per `devices/syntakt.toml [input.key_flags]` **[O]** (release bit 4 read from other handlers, not this one) |
| encoder in turn event | `event[3]-1` | same | `event[3]` is 1 to 8 for A to H and 9 for LEVEL (`FUN_400f67be` tests 9) |
| track getter | 0x4004abb8 | 0x40046bfe | 0x4001ff74 (same body; already resolved on st by the generic rule) |
| encoder to parameter code | vtable slot 47 | slot 47 | slot 47 = `SourcePageView::vfunc_47` 0x40044c54, same shape (reads track reference at view+0x74, row at view+0x78) |

Differences that matter:

- **Rules in the same form: yes.** `cf.page.fn.source_key` and `source_turn` take `rule.st = { kind = "cf_func", hash = ..., offset = 0x0, len = 6 }` (key) and `len = 8` (turn); the hooks lose `devices = ["dt2","dn2"]`. The key hook needs a hash for 0x400311d4 (`0e1cff1b3441...` prefix from the dossier; the full hash comes from `emit-rule`).
- **Sharing.** On st the two handlers are base-class code, not SourcePageView's own. The key handler is also `AmpPageView#2`; the turn handler is also the Midi page's. A hook there sees other pages' events. Two ways: hook the thunk 0x4004488e for the key (only SourcePageView reaches it; the displaced instruction is one absolute `jmp.l`, relocatable) and compare `view[0]` with the SourcePageView vtable pointer value 0x401ca37c (the vtable symbol 0x401ca374 plus offset_to_top and typeinfo words; **[C]**: not 0x401ca374) in the turn hook (a new data anchor), or compare the vtable in both. Whether patchkit accepts a bare `jmp.l` thunk site: yes, see Verification (B).
- **Contract.** The key hook never consumes: the stock handler runs after it. The stock st handler acts on key id 0x14 only; encoder clicks fall to `ParameterPageView::vfunc_2` as on DT2. The turn hook of the services returns nonzero to consume for native pages; st has no native pages, so the click-only variant returns 0 (the st turn handler returns D0b, nonzero = consumed, the same meaning).
- **Click key ids differ.** The decoder table at 0x401d7a48, channel 5 (panel codes 41 to 48), reads 46,45,44,41,40,43,42,47 for bits 0 to 7. Encoder push A to H (panel codes 45,44,47,46,43,42,41,48) are firmware ids **40 to 47** (0x28 + e). DT2/DN2 use 0x29 + e (`services/machines/src/slots/detector.rs` `FIRST_CODE = 0x29`). SMP on st sits on `param_slots[0] = 1`, encoder B = id 41. The base must come from device data (`[input.keys]` ENC1..8, now absent), not a literal.
- **Held mode keys.** `MODE_KEYS = [0x10, 0x11, 0x16]` (`runtime/core/abi/src/fw.rs`) are DT2 ids and gate `dk_param_set` (`E_HELD`). `cf.input.fn.key_down` exists on st (0x40102f40, indexes table 0x401d7984 by firmware id). The st list is FUNC 2, TRK 1 and the 16 trigs 24 to 39 (devices/syntakt.toml), to be chosen with Em.

## 2. Screen drawing [D]

- The picker is a `dk_chooser` over `dk_ui` lists (`sdk/src/sample/picker.c`), i.e. `core/ui` menus: `MenuWithPopoutSideBarsView` and text pages built through the settings/menu anchors. st resolves all anchors core/ui's module screens need: `draw.fill_rect` 0x400f7fb6, `draw.invert_rect` 0x400f80c8, `text.draw` 0x400f8b68, `text.width` 0x400f9482 (V), `text.font_large` 0x402a7b80 (V), `view.view_ctor` 0x400ffd6a (V), `view.invalidate` 0x400ffe22 (V), `window.name_ctor` 0x400fc8b6 (V), brain instance 0x4016e044, view manager 0x40008392, push 0x40100d86, settings list rebuild/vtable/dtor (D). The same function bodies as DT2 (same hashes for width and the name callback literal) and the same Bitmap layout read (+4 width, +8 height) point to the same display and renderer; no resolution variant is needed to draw lists **[O]**: a run on the st screen is the check (`ui-views` device test on st exists and is the proof to read first).
- **Missing on st, not needed for the click:** `cf.page.fn.source_draw` and `source_code` (page canvas overlay: SHOT's controls and WAVE pages, `dk_page_canvas`). No st rule, no hook; that is a separate item.

## 3. The pool on st [D]

- The picker needs `dk_sample_pool_status/info/path/set/clear` (16 entries), `dk_files` rooted at `DK_FILES_SAMPLES`, `dk_settings` (pool list kept as `pool.N`) and `dk_ui`. SHOT on st already opens all of them in `init`; the samples service peer publication (`services/samples/src/peer/publication.rs`) serves the pool. `sample_pool = "none"` only means there is no `core/sample-pool` adapter (ports dt2, dn2); the peer path replaces it. The 64 stock slots are not listed (handover 2026-11-26: deprioritised).
- Listing: 16 rows "NN NAME S 1.2s", `-` for UNUSED. Empty pool: 16 `-` rows, the picker still opens. YES on a row opens the file browser at `samples/` of the digikit store; with no files it shows `NO SAMPLES HERE`; with no store the list shows `NO STORE` (tested in `runtime/platform/ui/host/tests`). NO returns to the page. So "even with an empty pool" works by design.
- **[O]** The pick calls `dk_param_set(track, SMP, index << 8)` through `cf.param.fn.set_value` (st 0x40012b6e) and the page's vtable slots 21 and 49 (`VT_PAGE_VALUE` 0x54, `VT_PAGE_OBJECT` 0xc4). Finding 178 says the stock setter's write to the stored block is open **[O]** on st, and run-time parameter rows on st share B and C keys (finding 176). Riskiest part.

## 4. Anchor and hook resolution [D]

`ports/fw/*.toml` rules resolve by hash per device; `tools/patchkit/port_resolve.py` writes `ports/st-1.42.toml`, `ports/bindings/reference.json` is generated (`mise run fw:reference`). Adding the two hooks: `emit-rule`/`declare` for the key and turn functions (and the SourcePageView vtable word if the filter is by class), edit `ports/fw/page.toml` (`rule.st`, drop `devices`), regenerate ports and bindings, then in the machines service: `services/machines/dks/module.toml` `[[hook]]` entries for st, and the `peer-audio` `service!` block in `services/machines/dks/src/lib.rs` (`hooks = []` today; `hooks.rs` is `cfg(not(peer-audio))`) gets `source_key` and a click-only `source_turn`; `hooks-common.s` already has `mf_key_hook`. `dkrt_page_key`, the `Slots` detector and the ACTION records are device-independent code in `Machines` and compile with `peer-audio`. `FIRST_CODE` and `MODE_KEYS` become device data (`[input.keys]`, generated include).

## 5. Who owns it [D]

No open PR touches Syntakt screens or click hooks (`gh pr list`: only #689, DT2/DN2 resonator filters, is Syntakt-adjacent by search; the rest are dependency bumps, Windows fixes, test splits). Branches `origin/st/project-panel*`, `st/shortcuts-ui`, `st/sdhc-large*`, `syntakt/followups`, `st/usb-bulk-audio` have no commits ahead of main. `st/ui-screens` is merged. The newest Syntakt handover (2026-11-30 machine rows) lists no click or screen item; its open items are the IPL 5 panel interrupt, ProjectPanel, block rate, flash fit.

## Work plan

1. Read-only check (scout, 0.5 d): the full hash of 0x400311d4 / 0x40030070, and a byte check that the key-id table and slots 21, 47, 49 are as above. A second agent for [V].
2. Device data (coder, 0.5 d): `[input.keys]` ENC1..8 = 40..47 and a mode-key list in `devices/syntakt.toml`; generated include for the detector base and `MODE_KEYS`; host tests in `services/machines/src/slots/tests.rs`.
3. Ports (coder, 0.5 d): `rule.st` for the two functions in `ports/fw/page.toml`; regenerate ports and reference.
4. Service wiring (lane-worker, 1 to 1.5 d): peer-audio hooks, class filter, click-only turn variant, `module.toml` hooks for st.
5. Emulator proof (1 to 2 d): one device test in `modules/machine/digikit/shot/tests/syntakt/`: press and release encoder B on SHOT's page opens the pool list (empty pool), NO closes; press-turn-release gives no list; stock SRC page of a stock machine unchanged; the pick sets SMP.

Confidence: steps 1 to 3 high; step 4 medium (thunk hook, shared handler); step 5 low to medium.

## Riskiest unknown

That `dk_param_set` and the `get`/`set` vtable calls work on a run-time machine row on st (finding 178 open item), and the second whether SourcePageView is the page a SHOT track shows on the Syntakt SRC key. Retire first with a static read of `ParameterPageView::vfunc_17` (slots 21 and 49) and a 20 minute `dk:dev` look at the page class of a SHOT track; the click itself can ship without the pick (`dk_sample_picker_open_pool` with no `smp_pick` writes) if the setter proves wrong.

## Device proof (step 5)

`modules/machine/digikit/shot/tests/syntakt/smp-click.device.test.ts` (st 1.42 emulator, empty pool, one file in the store). The view stack comes from the view observer (VIEW_CHANGED), SMP from the sound object's stored word. Run once: pass, 68 s of run time after the build.

- **[D]** A click (press, release, no turn) on encoder B of the SYN page of a SHOT track opens a view above the main screen (the pool list), with an empty pool; NO closes it and SMP is unchanged.
- **[D]** Press, turn, release opens no list (the turn hook ends the click).
- **[D]** The same click on a stock machine's SYN page opens nothing.
- **[D]** A pick (list, slot 1, the file browser of the store, the file) closes the picker and sets SMP to 1 in the stored block: `dk_param_set` lands on st for a run-time machine row. This closes the open item of finding 178 for SHOT's SMP on st **[O]** until a second agent repeats it.
- The mode keys (TRK, FUNC, PAGE) are not driven on the device: holding one changes the view by itself, so the view stack cannot show the click's cancel. The detector's unit tests own them (`services/machines/src/slots/tests.rs`).
- **[C]** Two faults the first runs found, not visible to the static reading: the peer-audio file was packed without a `tick` (the click was detected and queued, never run), and its object had no `[object.externs]` for `mf_ret_turn` (the file was refused `E_IMPORT` at the boot). Both are in `services/machines/dks`.
- The pool list has 16 rows (`-` when unused) by the picker's host tests (`runtime/platform/ui/host/tests`); the device test does not read the screen text.
