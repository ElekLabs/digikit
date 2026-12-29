# A module view claims the NO LED through the firmware's LED walker (DT2 1.17, DN2 1.12, Syntakt 1.42)

Marks: **[V]** run on the emulator here (2026-12-29), **[D]** read once from the images, **[O]** open. Probe for [view commands](../design/view-commands.md) (rule 4); the prototype is on branch `lane/led-probe` only and is not product code. No hardware.

## Result

- **GO with the claim on DT2 and DN2 [V].** An `LedHandler` part and type information of our own on the module view light NO (setter id 14, `leds.get` index 13, value 0x71) while the view is on top. No other LED differs.
- **One rule is needed that the design does not state: claim only while the view is the top of the firmware's view stack [V].** The first run had no such rule: under the stock SETTINGS menu over our overlay NO stayed lit, though NO then closes the menu (the menu claims no NO LED, so "first claim wins" does not put ours out). With the rule, the LEDs under the menu are exactly stock's. The rule also puts the light out under any other view above ours, another module's overlay or a toast included **[O]** (not run).
- **Syntakt: the mechanism works [V], the NO LED is not proven [O].** See "Syntakt".
- The `led_pulse` fallback was not needed and not tried.

## The casts **[D]**

`__dynamic_cast` is at 0x401e317c (DT2), 0x401c9dba (DN2), 0x401ba614 (Syntakt). Every call site of each image was read (DT2 141, DN2 119, Syntakt 118 references). With `View` as the source type the targets are: `LedHandler` (the LED walker only, hint -2: DT2 0x4011bd1e, DN2 0x4011d692, Syntakt 0x40100a1a) and concrete `View` subclasses (menus, keyboard, sample, popup and confirm windows). No call casts from `KeyHandler`, `EncoderHandler`, `MidiHandler`, `AnalogHandler` or `NoteHandler`. So a type `{View at 0, LedHandler at 0x50}` changes only the walker's answer; every other cast on our view fails as it does for a plain `View`. A Syntakt reference at 0x400467e6 is not a cast (one argument, a stale register). A search for reads of `typeid` of a view found none **[O]** (heuristic).

The type is a `__vmi_class_type_info` (the vptr taken from `View`'s own typeinfo), with bases `View` (offset 0, public) and `LedHandler` (offset 0x50, public). It is written into the typeinfo word of the two copied vtables. The LedHandler vtable is `{-0x50, typeinfo, dtor, dtor, method}`.

## The walker's method **[D]**

Slot 2 of `LedHandler` is `(this, const bitset *free, bitset *claimed)`: `std::bitset` of the LED ids, word 0 the ids 0 to 31. The walker then writes the claimed set **into the handler, at this+4 and this+8**, so the part is 12 bytes, not 4. Stock `AssignPrompt` (DT2 0x40019330) calls `setter(manager, 14, 2, 0x71)` for NO.

| | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| setter `(manager, id, layer, value)` | 0x400308e0 | 0x4002c318 | 0x40008220 |
| manager getter | 0x40199c02 | 0x4018ad9c | 0x4016efa4 |
| typeinfo `View` / `LedHandler` | 0x4021df98 / 0x401ed8f0 | 0x40207964 / 0x401d5010 | 0x40241ebc / 0x401c73a4 |

LED ids: the firmware's LED-name table of DT2 1.17 and DN2 1.12 has 13 YES and 14 NO, so `devices/*-leds.toml` (index = id - 1: YES 12, NO 13) holds on today's versions **[D]**; NO confirmed by `leds.get` **[V]**. The files' headers still say OS 1.16 and 1.11.

## Measurements **[V]**

Test: `runtime/platform/ui/tests/ui-views/view-led.device.test.ts` with probe entries in the `test/ui-views` fixture (DSP `zero`).

| Case (DT2 and DN2) | LEDs against the screen without our view |
| --- | --- |
| overlay on the main screen | NO only, 0x71 |
| stock SETTINGS above the overlay | none (stock's own keys as stock) |
| menu closed again | NO lit again |
| full-screen view over SETTINGS | NO only |
| `can` answers 0 / 1 | off / lit |
| view without the entry | none |
| negative control: id 13 | index 12 (YES) lights, NO does not; the NO assertion sees it |
| close (NO key or module) | off 5.7 ms emulated after the `VIEW_CLOSED` event (about 110 ms after the host's close request) |
| unload while lit | off, no fault |
| fault in `can` while lit | `exception vector 39`, the guest stops with NO still lit |

**A fault is not contained.** `can` runs as its module (`dkrt_owner_enter`, as `draw` does), which names the culprit but does not catch: the device stops, as it does for a fault in `draw`, and the LED keeps its last value until the reboot. Design rule 4's "a fault while lit leaves nothing behind" holds only in that sense.

Instructions of one LED walk (entry to `rts`, emulator, the committed code). The walk's absolute length changes with the screen and between runs (DN2 gave 16,500 and 66,000 for the same state in two runs), so only differences within a run count:

| State | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| overlay claims | 17,020 | 66,573 | 19,562 |
| overlay, `can` = 0 | 16,568 | 66,121 | 19,187 |
| overlay without the entry | 16,449 | 66,066 | 19,068 |

A claim with a `can` costs 500 to 570 instructions a frame over a view with no entry, about 17,000 a second at 30 Hz. The cost of the part on a view with no entry against today's plain `View` was not measured **[O]**.

The existing `ui-views.device.test.ts` passes unchanged on DT2 and DN2 with the probe's type information on every module view (same screens, keys, unload) **[V]**.

Bytes against `origin/main` objects (`core/ui`): `ui.dko` text +520, rodata +68, bss +56; `views.dko` text +316. About 900 bytes flashed, against 300 to 450 estimated; the probe carries a device table (48 bytes) and no command record. Heap: 12 bytes a view.

## Syntakt **[V]** / **[O]**

The claim lights and releases an LED there as on the others: id 14 changed `leds.get` index 13 (that is TRIG 14's LED), only while on top, off under SETTINGS, after close and unload. A setter id is the panel LED index + 1 (sweep of ids 1 to 44: ids 1 to 16 are the trigs, 41 to 44 the page LEDs). The value is a palette index there: white is 0x14; 0x71 reads as off, so the sweep above showed only LEDs that were lit before.

Which panel LED is NO's is **[O]**. The table at 0x401d7984 (indexed by a key-LED number in DT2's order) gives RECORD 36 and PLAY 37, as observed, then YES 27 and NO 39, so NO would be setter id 40. Its page-key entries do not all match the sweep of [finding 70](70-syntakt-1-42.md), and no stock view was seen lighting NO. Needs one check on the hardware: claim id 40, value 0x14.

## Not proven **[O]**

Hardware (colour, and the Syntakt NO LED); two module views with claims at once; a popup or toast above the view; the cost of the type on views that claim nothing against stock; a release build of the product code (the addresses come from a table in the probe, not from port anchors).
