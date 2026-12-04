# The stock knob cell paint and its single knob-drawing call

Marks: **[V]** verified (a second agent checked against image bytes, 2026-12-04), **[D]** read once, not checked by the verifier, **[O]** open, **[C]** corrects the spike. DT2 1.17, DN2 1.12, ST 1.42, static only, nothing run on the emulator. Extends [finding 188](188-stock-ui-components.md) (knob grid, parameter templates).

## Summary

- One cell paint routine serves the machine, FX, Amp, Filter, LFO and Master parameter pages. It calls `ParameterSet` virtual slot 24 (+0x60) once, and that call draws only the knob graphic. The value text, the text box and the XOR highlight follow it; the off and empty paths skip it. **[V]**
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

1. Off-able rows: blit of the off bitmap or the off box, then skip the knob. **[D]**
2. Slot 24, the knob graphic, only when the `fc` flag is zero and step 1 did not skip it. **[V]**
3. Value text (slot 23), then the text box. **[V]**
4. XOR highlight rectangle (colour -1), only when selected, after the knob and the text (DT2 `0x40069da6` and `0x40069dc4`). So a glyph drawn by the hook is inverted correctly. **[V]**

DN2's own paint skips the knob for codes `0xc9 0xca 0xcb 0xd0 0xd3 0xeb..0xed` and shows `RATIO` text for `0x111` and `0x115`. **[D]** On ST the "unavailable" bar and the page badge are drawn by the grid and the machine page view, not the cell paint. **[D]**

## All slot-24 callers

Byte scan of the main OS for `jsr (0x60,An)`, filtered to 8-argument `ParameterSet` calls. Addresses are the `jsr` (the spike gave the `movea` 4 bytes earlier). **[C]** corrects the spike's lists, which also held false positives and missed the MIDI page.

| | Cell paint | Other `ParameterSet` callers | Not `ParameterSet` calls (spike false positives) |
| --- | --- | --- | --- |
| DT2 | `0x40069ca4` | master page `0x40075e7c`, `0x40076112`; `MidiParameterPageView::vfunc_4` `0x400680ee` | `ProjectManager` `0x400a156e`, `0x400a1a5e`; `ArrayValueWithMirror` `0x401a25ee` |
| DN2 | `0x400645a0`, own paint `0x40016b9e` | `0x40070590`, `0x40070826`; `MidiParameterPageView::vfunc_4` `0x400629ea` | `ProjectManager` `0x4009b6e4`, `0x4009bbd4`; `ArrayValueWithMirror` `0x40191de6` |
| ST | `0x400384b2` | `0x40043a28`, `0x40043dc4` | `ProjectManager` `0x4005aa3c`; `ArrayValueWithMirror` `0x40172462` |

All rows **[V]** except the ST and DN2 class names, which follow the DT2 scan. Slot 24 of the DT2 vtables belongs to five `ParameterSet` classes: Fx, Midi, Sound, Trig and base. **[V]** The FX, Amp, Filter, LFO and Master pages inherit the same cell paint through slot 45. **[V]** `callers` on `vfunc_24` shows 0 direct sites: every call is indirect through slot 0x60. **[V]**

**[C]** The painters `0x400c1902` (DT2) and `0x400701b4` (ST) ignore `fd`; the spike's "fd picks lock/trig variants" is not seen. The DT2 sheet constructor call at `0x40160878` passes count 0x35 (53) and element constructor arguments 0x13 and 0x11 **[V]**; the frame size is still **[O]**.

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

## Open items

- **[O]** Sprite frame size (constructor arguments 0x13 and 0x11 are not decoded); the cell geometry is 26x27 px.
- **[O]** The ST sprite sheet and blit were read from the spike only.
- **[O]** Whether a patchkit hook can read the view register at the call site.
