# The stock knob cell paint and its single knob-drawing call

Marks: **[V]** verified (a second agent checked against image bytes, 2026-12-04 and 2026-12-08, and the applier re-read the cited sites), **[D]** measured or read once, not checked by the verifier, **[O]** open, **[C]** corrects the spike. DT2 1.17, DN2 1.12, ST 1.42, static only, nothing run on the emulator. Extends [finding 188](188-stock-ui-components.md) (knob grid, parameter templates).

## Summary

- One cell paint routine serves the machine, FX, Amp, Filter, LFO and Master parameter pages. It calls `ParameterSet` virtual slot 24 (+0x60) once, and that call draws only the knob graphic. The value text, the text box and the XOR highlight follow it. The stock paint skips it for an empty cell and an off-able cell that is off; the Digitone II's own paint skips it only by one flag argument (see "Call order"). **[C]** **[V]**
- The cell paint does not blit the sprite itself. `vfunc_24` reads the per-code record and tail-jumps (`lea 0x14,rec; jmp (0x20,rec)`) to a per-code painter functor, which picks the sprite frame and calls the common blit `(bitmap, sprite, x, y, 0)`. **[V]**
- One seam per device therefore draws a glyph in place of the knob and leaves everything else stock.

## Per device

| | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| Cell paint (view slot 45) **[V]** | `0x40069b8e` (`ParameterPageView`, inherited by the machine and source page views) | `0x4006448a` (same strict hash as DT2); `MultiSourcePageView::vfunc_45` `0x400169de` is its own paint | `0x4003842c` |
| Slot-24 `jsr` site in the cell paint **[V]** | `0x40069ca4` | `0x400645a0` (stock), `0x40016b9e` (own paint) | `0x400384b2` |
| `vfunc_24` **[V]** | `0x4003a768` | `0x40036560` | `0x40011e74` |
| Painter example **[V]** | `0x400c1902` (tune/pan class) | not read | `0x400701b4` (plain knob) |
| Sprite sheet **[V]** | `0x44f366e0`, built in `FUN_4015c2e8` (ctor `0x40160878`) | not read | `0x444e0618` **[D]** |
| Blit **[V]** | `0x40114168(bitmap, sprite, x, y, 0)` | not read | `0x400f8f70` **[D]** |

The painters `0x400c1902` and `0x400701b4` ignore the `fd` argument. **[V]** The DT2 sheet holds 0x35 (53) frames **[D]**. The common blit has 261 DT2 callers (the cell paint also draws the empty and off bitmaps with it): do not hook it. **[D]**

Slot-24 arguments in stack order: `this, code, v1, fd, v2, bitmap, x, y+7`, on all three devices (ST: `x` is A2, `y` is A3 plus 7). **[V]** The painter after the trampoline takes `(functor*, v1, bitmap, x, y, fd)`. **[D]**

## Call order inside the cell paint

1. Cell skipped as a whole (value text and highlight still follow) when the last stack argument is set, or when argument 8 and the `ParameterSet`'s flag (D6, from the code's type flags) are both set. **[V]**
2. Off-able row (code type flag bit 1, `FUN_4003b548` on the record from `FUN_400c892e`): `FUN_4005ab0e(view+0x6c)` (DT2; DN2 `FUN_40055bba`) is a byte read at `+0x268`. False: the off bitmap is blitted (`0x40069c68`), no knob. True with argument 8 zero: the off box (`0x40069c3e`), no knob. True with argument 8 non-zero: the knob with `fd = 0` (`clr.l`, DT2 `0x40069c3c`, DN2 `0x40064538`), which **branches into the same `jsr` at `0x40069ca4` / `0x400645a0`** (the `move.l A4,-(SP)` at `0x40069c9e` is on the shared tail). **[C]** **[V]** ST has no such path.
3. Any other row: slot 24, the knob graphic, `fd` the byte at `view+0x190`. **[V]**
4. Value text (slot 23), then the text box. **[V]**
5. XOR highlight rectangle (colour -1), only when selected, after the knob and the text (DT2 `0x40069da6` and `0x40069dc4`). So a glyph drawn by the hook is inverted correctly. **[V]**

**[C]** DN2's own paint (`0x400169de`) does not skip the knob for codes `0xc9 0xcb 0xd0 0xd3 0xeb..0xed`: they set `D6 = 1`, which skips the value text and draws a box at `0x40016ba8`. The knob `jsr` (`0x40016b9e`) is guarded only by the byte local tested at `0x40016b7a` (stack argument 10). Codes `0xca 0x111 0x115` write `RATIO` and still draw the knob. **[V]** On ST the "unavailable" bar and the page badge are drawn by the grid and the machine page view, not the cell paint. **[D]**

## All slot-24 callers

Byte scan of the main OS for `jsr (0x60,An)`, filtered to 8-argument `ParameterSet` calls. Addresses are the `jsr` (the spike gave the `movea` 4 bytes earlier). **[C]** corrects the spike's lists, which also held false positives and missed the MIDI page.

| | Cell paint | Other `ParameterSet` callers | Not `ParameterSet` calls (spike false positives) |
| --- | --- | --- | --- |
| DT2 | `0x40069ca4` | master page `0x40075e7c`, `0x40076112`; `MidiParameterPageView::vfunc_4` `0x400680ee` | `ProjectManager` `0x400a156e`, `0x400a1a5e`; `ArrayValueWithMirror` `0x401a25ee` |
| DN2 | `0x400645a0`, own paint `0x40016b9e` | `0x40070590`, `0x40070826`; `MidiParameterPageView::vfunc_4` `0x400629ea` | `ProjectManager` `0x4009b6e4`, `0x4009bbd4`; `ArrayValueWithMirror` `0x40191de6` |
| ST | `0x400384b2` | `0x40043a28`, `0x40043dc4` | `ProjectManager` `0x4005aa3c`; `ArrayValueWithMirror` `0x40172462` |

All rows **[V]**; the ST and DN2 callers were read with `fw.py`. The ST `0x40043a28` and `0x40043dc4` lie in `FUN_4004394c` and `FUN_40043b56`, both called only from `MasterPageView::vfunc_4`. Slot 24 of the DT2 vtables belongs to five `ParameterSet` classes: Fx, Midi, Sound, Trig and base. **[V]** The FX, Amp, Filter, LFO and Master pages inherit the same cell paint through slot 45. **[V]** `callers` on `vfunc_24` shows 0 direct sites: every call is indirect through slot 0x60. **[V]**

**[C]** The painters `0x400c1902` (DT2) and `0x400701b4` (ST) ignore `fd`; the spike's "fd picks lock/trig variants" is not seen. The DT2 sheet constructor call at `0x40160878` passes count 0x35 (53) and element constructor arguments 0x13 and 0x11 **[V]**; the frame size is still **[O]**.

## The second knob call and the other slot-24 callers: no new hook

Static, 2026-12-08 **[V]**. The "second slot-24 call" at DT2 `0x40069c3c` (DN2 `0x40064538`) is a `bra` into the shared `move.l A4,-(SP); movea.l (0x60,A0),A0; jsr (A0)` tail, not a second `jsr`. The hook at `cf.page.site.knob_draw` (displacing the `move.l A4,-(SP)` at `0x40069c9e`) therefore sees that path too, with `fd = 0`; the hook body does not read `fd`. A machine or FX page row reaches it only on an off-able code with the view flag (`+0x268` through `FUN_4005ab0e`) set and argument 8 non-zero, which is the same cell, same arguments, and the glyph is drawn as for any knob. The ST callers `0x40043a28` and `0x40043dc4` belong to `MasterPageView::vfunc_4` (cells of the Master page, codes of the master parameters), so a module parameter (a row 505 or higher on a machine or FX page) cannot reach them. DT2 and DN2 master-page callers (`0x40075e7c`, `0x40076112`, `0x40070590`, `0x40070826`) are the same. **[V]**

## What a hook needs

- Slot 24 does not receive the view. Identify the cell by machine type, page and cell position: page is `view+0x90` (also on ST), cell index from `(x, y)` with base x = `0x18 + 0x1a*col`, row 0 at y `0x22`, row 1 at y 7. **[D]**
- The code is not enough: module parameters copy template codes, and on ST every template but TUNE maps to one row (finding 188). **[D]**
- Reject callers that are not parameter pages (FX, MIDI and the other callers above) by checking the context. **[D]**
- Two ways to get the view: an observer on the cell paint entry that stores `(view, code)` for `vfunc_24` to match and clear, or a call-site hook on the `jsr` if registers are readable there. **[O]**
- DT2 `SourcePageView::vfunc_4` runs its own grid loop for page != 0 (y `0x2d` and 0); geometry differs. **[D]**
- Anchors resolve by hash: the DT2 cell paint hash (`eadeca25...`) resolves on DN2 to `0x4006448a`, and the `vfunc_24` hash (`aabec4ab...`) to `0x40036560`, no ordinal. **[V]** DN2's own paint `0x400169de` needs its own hash. **[O]**

## Syntakt state

**[C]** Corrects the spike's "no machines service, no page hooks".

- Exists: the digikit runtime (`[digikit] id 3` in `devices/syntakt.toml`); `cf.page.hook.source_key` and `source_turn` in `ports/st-1.42.toml` (the machines service lists them for dt2, dn2, st); `cf.machine.hook.dispatch`, `gain_index` and `track_type_store`. **[V]**
- The ST machines service object in `services/machines/dks/module.toml` is `build/machines-peer.dko.json`, a click-only peer variant (feature `peer-audio`), not a main-OS machines object. **[V]**
- Missing: `source_draw`, `source_code`, `list.getter` hooks and any `cf.machine.fn.type_reader` anchor (no type reader). `cf.page.fn.native_track_sound` on ST is mark O. **[V]**

## The Syntakt knob call (ST 1.42) [V]

Static, 2026-12-08, byte-checked by a second agent. Same mechanism as DT2 and DN2, so the Syntakt needs no new draw hook design: **[C]** the "Syntakt state" list above names `source_draw` and `source_code` as missing; they are the native-page hooks, which a glyph does not use.

- The cell paint `0x4003842c` (strict hash `46960419999034acc2020831eea0d6f2`, unique in the image) is vtable slot 45 of `ParameterPageView`, `MachineParameterPageView` (so `SourcePageView`), `MidiParameterPageView`, `ParametersSeqNoteView`, `AmpPageView`, `FilterPageView`, `FxPageView` and `MasterPageView`. **[C]** It is the cell paint of every page that draws knob cells, machine and FX alike (and of the Midi, `ParametersSeqNote`, `Source` and `ParameterPageView` views); slot 24 has other callers (`0x40043a28`, `0x40043dc4`, the Master page's own cells), none on a machine or FX page.
- The call is the same 8 bytes as DT2: `move.l A4,-(SP); movea.l (0x60,A0),A0; jsr (A0)` at `0x400384ac`, offset `0x80` of the paint; `A0` is the vtable loaded at `0x40038494` and `A4` is `this`, the `ParameterSet` that view slot 49 (`+0xc4`, called with the code and track -1) returned. The branch from the off-able path (`0x40038492`, to `0x400384ba`) skips the call and lands outside the site.
- The seven pushed arguments are the DT2 order: `y+7` (A3+7), `x` (A2), `bitmap`, `v2`, `fd` (the byte at `view+0x190`), `v1`, `code`. So the DT2 hook body fits unchanged.
- The code is the parameter's row: the paint reads it (`param_5`) for the value class (`FUN_40012b46`, the `cf.param.fn.value_class` readers that core/rows hooks) and for the getter. A card machine's parameters are rows 505 and up (`first + k` in `apply.rs`, the same as on DT2), so the code is unique per loaded parameter and the table of the machines service keys it. **[O]** Confirmed on the device only after the hook runs.
- The value scale is the knob unit times 256: the stock plain painter `0x400701b4` picks frame `(v * 0x48 + 0x3f80) / 0x7f00 + 0xc` (full scale `0x7f00`, 73 frames from sprite frame 12), as the DT2 painters do. The blit is `0x400f8f70`, anchored as `cf.draw.fn.blit`.
- The machines object of the Syntakt is the peer-audio variant (finding 177). It already runs the `Records` part, whose `apply` enters each parameter's glyph in the table (`glyphs.set(first + k, ...)`), and (before the per-class patch) it exported `dk_machine_glyph_set`. It lacked only the knob hook and its assembler.

## Per-class patch (2026-12-10)

The slot-24 call can be reached without a site in the cell paint: every `ParameterSet` class has its own vtable word for slot 24, and all five (base, Sound, Fx, Trig, Midi; on the Syntakt also TrigMod) hold the same stock function. **[D]** A service gives one class its own method by a four-byte patch of that class's word (`cf_vtable_word` rule, `patch = 4` hook); the method gets `(this, code, v1, fd, v2, bitmap, x, y+7)` and calls the stock function for every code it does not draw, so the Digitone II's multi-source page (its own paint, same slot) is covered with no second site. **[D]**

| Class word (`vtable + 8 + 0x60`) | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| Sound | `0x401f2ec8` | `0x401dbc6c` | `0x401c3dac` |
| Fx | `0x401f2f50` | `0x401dbcf4` | `0x401c3e30` |

Each holds `0x4003a768`, `0x40036560` and `0x40011e74` in the stock image. **[D]** Read from the image bytes (the cfdb `vtables` row address is the offset-to-top word; the slot word is 8 + 4 * 24 bytes past it). Which class a parameter reaches follows the owner type of the code: the machine parameters (templates appended for machine pages) the Sound class, the effect knobs of core/fx (`fx_param_rows`) the Fx class, the FX send knobs (`send_param_rows`) the Sound class with no glyph. **[O]** device-checked by the glyph tests (`glyph`, `glyph-set`, `glyph-peer`). The glyph code (frame choice, geometry, blit) is one crate, `dkrt-svc-bitmap::glyph`; machines and fx each keep a table of their own codes.

## Open items

- **[O]** Sprite frame size (constructor arguments 0x13 and 0x11 are not decoded); the cell geometry is 26x27 px.
- **[O]** The ST sprite sheet and blit were read from the spike only.
- **[O]** Whether a patchkit hook can read the view register at the call site.

## The knob value arguments (DN2 1.12, DT2 1.17) [V]

- `v1` (the argument after `code`) is the parameter's current value, s16 in the knob's raw scale: knob unit times 256 (a plain 0..127 parameter runs 0..0x7f00; the displayed number is `v1 >> 8`, DT2 text painter `0x400c253a`). The cell paint takes it from view slot 21 (DN2 `FUN_4006408a`: the p-lock short at `+0x14+2*index` when the track has one, else `ParameterSet` slot 10, `+0x28`), called with the track `-1`; the same `v1` goes to the value text (slot 23: `this, code, v1, buffer`). When the callback at `0x40063c56` sets the flag byte (`FUN_4006538e`, DN2), `v1` is `-1`. **[D]**
- The tune/pan painter (DT2 `0x400c1902`) picks frame `((v1 - 0x2500) * 0x34 + 0x1a00) / 0x3400`: one frame per 256 (one knob unit), centre at `0x3f00`; it ignores `fd`. **[D]**
- `v2` is read from `FUN_40113626(view+0x94, index)` (DN2, the 0x14-byte record of the encoder) and `vfunc_24` drops it (`vfunc_24` forwards `v1`, `fd` as a byte, bitmap, x, y). `fd` is a flag byte, zero-extended. The cell paint's own entry order is `view, bitmap, x, y, code, v1, v2, f_a, f_b, 0, 0` (DN2 grid loop `0x40065b78..0x40065ba8`). **[D]**

## The repaint on a turn (DN2 1.12) [D]

A PC probe on the cell paint (`0x4006448a`, entered from `MultiSourcePageView::vfunc_45` at `0x40016a9a`), on `ParameterSet::vfunc_24` (`0x40036560`) and on the value getter (`0x4006408a`) shows that a value change needs no extra hook:

- The cell paint repaints every cell of the page on each change of the page (a turn, the title-bar value popup) with the current `v1`: for the fixture's LEVEL (code `0x141`) `0`, `0x500`, `0x600`, `0xa00` as a burst of turns moved it; for the stock PLAIN (`0x142`) `0x4000` to `0x4500`, `0x4a00`. The hook's call site is the only knob draw of the page: `vfunc_24` is entered for the stock cells (codes `0x142` and `0xa`) and never for the glyph's. **[D]**
- `getv` is called with the track `-1` (the `0xffffffff` of the call), so `v1` comes from slot 10 of the page's `ParameterSet`, not the p-lock short, and it follows the turn. **[D]**
- One `input.turn` event of 40 detents moves no value in the firmware (the page repaints, `v1` stays 0); a burst of events of 4 detents 7.5 ms apart (`scheduledTurns.burst`) moves it by about one unit an event. A test that turns one big event sees the stock knob stand still too, so the glyph's frame was not at fault. **[D]**
- While a value is edited the title bar's popup may cover the top rows of a first-row cell; a frame read waits for the glyph to be whole again. **[D]**

## The stock knob's box (DT2 1.17, DN2 1.12, 4x OLED frames) [D] [C]

- Measured on `out/runs/glyph-set/dt2/g0-src.png` (stock LEV knob, cell row 2): the knob lights 17 rows (screen y 40..56, tick marks at 40, 44, 48, 52, 56) and about 15 columns centred on the cell pitch of 26. The row pitch is 27 (label rows 32 and 59). So the first-row knob box is y 13..29, the second row's y 40..56, and a label starts 3 rows under the box (y 32).
- **[C]** The first blit centred the 17x17 glyph in a 27-row cell (`y + 5`), which put the box 5 rows too high (first row y 8..24, under the title bar, whose rows 0..9 are drawn by the firmware; second row y 35..51). The glyph writes every row of its box (`mask`), so the second-row box cleared the bottom of the first-row labels (rows 35..38). The stock knob lights only its own 17 rows and clears nothing of the label. The glyph's box is now the stock box (`KNOB_H` 17, bottom row at the `y` the paint passes), and a glyph shorter than 17 rows is centred in it. The usable glyph height is 17 rows: a taller glyph reaches into the label or the title bar.

## Where the stock picture sits (DT2 1.17, DN2 1.12, Syntakt 1.42, static) [D] [C]

**[C]** The stock knob is not centred on the cell pitch of 26 (section "The stock knob's box"): every painter of a code a module parameter can copy draws a picture centred on
column `x + 9` of the `x` the cell paint passes, so a glyph centred on the pitch (blitted at `x + (26 - w) / 2`, an odd-width glyph's centre on `x + 12`) sat 3 columns right of the stock knob. Read from the images: the painter is the
invoker of the code's `std::function` (record `+0x14`, invoker `+0x20`, which `vfunc_24` tail-jumps to with `(functor, v1, bitmap, x, y + 7, fd)`), and a sprite is a
`Bitmap` built at boot as `ctor(this, width, height, pixels, mask)` (DN2 in `FUN_40151b94`, DT2 in `FUN_4015c2e8`).

| Template (devices/*.toml `[modules.templates]`, fx `[fx]`) | DN2 code, painter | DT2 code, painter | Picture |
| --- | --- | --- | --- |
| machine encoder, fx percent | 0xd5, 0x75: `0x400c0986` | 0xcc, 0x75: `0x400c65d4` | 19-column frame at `x` (plain knob, 96 frames 19 x 17) |
| fader / Level, fx mix | 0xd7, 0x79: `0x400c0a60` | 0xd1, 0x79: `0x400c66ae` | 11 columns at `x + 4` |
| pan | 0x47: `0x400bd248` | 0x47: `0x400c2b7c` | 19-column frame at `x` |
| on/off | 0xdd: `0x400bc578` | 0x32: `0x400c1f48` | 17-column frame at `x + 1` |
| tune | 0xee: `0x400bd46e` | 0xca: `0x400c2eb6` | 21-column sprite at `x - 1` |
| play | (none) | 0xcb: `0x400c2040` | 17-column frame at `x + 1` |
| fx bipolar | 0x73: `0x400bd36a` | 0x73: `0x400c2db2` | 19-column frame at `x`; centre tick at `x + 9`, side marks at `x - 1 .. x + 1` and `x + 17 .. x + 19` |
| send | 0x44: `0x400bc94e` | 0x44: `0x400c22d0` | 19-column frame at `x` |

Most other stock painters follow the same rule (19 at `x`, 17 at `x + 1`, 21 at `x - 1`, centred text at `x + 9`), but not all: about a dozen draw a 17- or 18-column
frame at `x` (centre `x + 8` or `x + 8.5`; for example DN2 `0x400bc5ca`, `0x400bcb6e`, DT2 `0x400c1f9a`, `0x400c24a2`), Rotation Gen 1/2 and Track Rotation (DN2
`0x400c28f8`) draw a scale centred on `x + 8`, and Micro Timing (code 0x17 on both, `0x400bd2ce` / `0x400c2c02`) an 11-column dial at `x`. None of them is a template, so
no module parameter, and therefore no glyph, is drawn in their place.

On the Syntakt 1.42 every template is 0xd5 except tune (0x9e), and the device has no fx slots. `ParameterSet::vfunc_24` (`0x40011e74`) looks the code up in 0x54-byte
records at `0x41ba0a24` (`FUN_4007ba2a`, 0x1f9 codes, filled by `FUN_40188796`) and tail-jumps to the invoker at record `+0x30` with the functor at `+0x24` and the same `x`.
The painters draw:

| Template | Code, painter | Picture |
| --- | --- | --- |
| encoder, fader, pan, on/off, play | 0xd5: `0x400722b0` | a wedge from `x + 2` to `x + 15` and a 3-column handle centred on `x + 2 .. x + 16` by the value: columns `x + 1 .. x + 17` |
| tune | 0x9e: `0x4007b31e` | a 19-column frame of the 96-frame sheet `0x444e0618` (19 x 17) at `x`; centre tick at `x + 9`, side marks at `x - 1 .. x + 1` and `x + 17 .. x + 19` |

Both are centred on `x + 9`.

**On the screen (DN2 1.12) [D] [C].** The painter's `x` is the cell origin `x'` of finding 203 section 7 (`24 + 26c`). The stock plain knob of cell 2 (c = 2, `x'` = 76) lights
columns 77..93, so `x' + 1 .. x' + 17`, centre `x' + 9` = 85: the 19-column frame has a blank first and last column. The stock empty-cell box sits on the same columns
(25..41 in cell 0, 103..119 in cell 3), and the label is centred on `x' + 9` (PLAIN on 75..94). With this fix every glyph of the glyph-set pages is centred on 33, 59, 85 and
111, the stock knob's centres; before it, 3 columns to the right. Finding 203 section 7 gives the knob box as `x' .. x' + 16` with centre `x' + 8`, one column left of
what the screen shows; its label and selection (`x' - 3 .. x' + 21`) are centred on `x' + 9`, like the knob. The SDK's `DK_PARAM_KNOB_X` (3 from the highlight's left
edge `x' - 3`, so `x'`) follows that box. **[C 2026-12-23]** Both are corrected: the stock knob box is `x' + 1 .. x' + 17` (17 columns, centre `x' + 9`), declared once in `[knob_box]` of sdk/decl/ui.toml (`DK_KNOB_BOX_X` 4 from the highlight's left edge, `DK_KNOB_ORIGIN_X` 3); `DK_PARAM_KNOB_X` is gone and `dk_param_cell_draw` and the bitmap service's `glyph_origin` centre in that box. `dk_param_cell_draw` centres the knob in the 25-column cell instead, on `x' + 9`.
