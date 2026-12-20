# Stock interaction conventions: key events, lists, dialogs, text entry, page keys (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read once, **[O]** open, **[C]** corrects an earlier claim. A study read the images; a second agent then re-read the same bytes (MAIN_OS sections, `fw.py` decompile, raw hex) and the DT2 manual. Where the two differ, this file takes the verified value. Addresses are DT2 unless a device is named. Companion to [201](201-stock-encoder-filter.md) (encoder filter) and [188](188-stock-ui-components.md) (components).

## 1. Key event model

**Flags word** of a KeyEvent (+0x10), identical on all three devices (`[input.key_flags]`). **[V]**

| bit | meaning |
| --- | --- |
| 0 | down (1) or up (0) |
| 1 | FUNC held: from the FUNC state at the press; at the release from per-channel memory of the press |
| 2 | double: same key as the previous press and less than 32 ticks after it |
| 3 | repeat |
| 4 | tap: the release of the LAST PRESSED key, whatever the hold time (an encoder click also needs turn counter <= 9) |
| 5 | hold6: set on the 6th repeat record |
| 6 | long hold: set on the 22nd repeat record; replaces bit 5, never both; its getter has no caller |

Repeat records carry the press flags (FUNC, double) with bit 3; a held key's release still carries tap. Decoder `0x4011e318` (DN2 same hash, ST differs only in ids). **[V]**

**Key tick.** PIT2 (base `0xfc088000`): PMR 17187, PCSR 0x0636 (prescaler 2^6), bus 132 MHz (literal `0x07de2900`, also the UART baud base). Period 17188 x 64 / 132e6 = **8.3336 ms** (120 Hz), all three devices. Setup bytes DT2/DN2 `0x40002c5e..0x40002c68`, ST `0x40002fac`; vector 207 handler `0x40002a18` posts a counting semaphore, so no tick is lost; the callback list runs every tick for mask 1. **[V]**

Tick function DT2 `0x4011df48`, DN2 `0x4011f8bc`, ST `0x40102d38` (same hash). Constants DT2 `0x402b4590..9c`, DN2 `0x4029f0c0..cc`, ST `0x402d5308..14`. **[V]**

| event | ticks | time |
| --- | --- | --- |
| first repeat | 24 | 200 ms |
| repeat interval | 8 | 66.7 ms |
| hold6 (6th repeat) | 64 | 533 ms |
| long hold (22nd repeat) | 192 | 1600 ms |
| double window | 32 | 267 ms |
| encoder flush (+-30 clamp) | 4 | 33.3 ms |

Only the last pressed key repeats. **[V]**

**View tick** (slot 11, Brain ctor `0x400312a0`): one message unit of DTIM3, DTRR 275000, DTMR 0x1d: 275001 x 16 / 132e6 = **33.334 ms** (30 Hz), the same unit as 201's 100 ms refill (three units). **[V]** That the manager is the same object as 201's was not re-proven: **[D]**.

**ST key ids.** TRK 1, FUNC 2, YES 12, NO 13, UP 14, DOWN 15, LEFT 16, RIGHT 17, level push 48, page keys 0x13..0x17, encoder clicks 0x28..0x2f. DT2 and DN2: YES 10, UP 11, NO 12, LEFT 13, DOWN 14, RIGHT 15, FUNC 17, level push 49, page keys 1..6, encoder clicks 0x29..0x30. **[V]** (`devices/*.toml` and the ST handler.)

## 2. Lists and menus

Key handler DT2 `0x4011a660` (DN2 `0x4011bfd4` same hash; ST `0x400ff360`, same logic, ids differ). Encoder handler `0x4011a990` (DN2 `0x4011c304`; ST `0x400ff696`). **[V]**

- **Clamp at both ends.** `Menu::move` (`0x40114aac`, DN2 `0x40116420`, ST `0x400f98b4`) moves only while `sel > 0` or `sel < count - 1`. **[C]** [71](71-ui-components-1-17.md) says "move(delta), wraps": wrong, it clamps. **[V]**
- UP/DOWN on any down (repeats too) move by 1; FUNC + UP/DOWN pages by `visible` rows (vtable +0x40). **[V]**
- LEFT/RIGHT adjust the item by -1/+1; FUNC gives -(sens/2)/+(sens/2), i.e. +-8 with sens 16. **[V]**
- YES and level push on a tap with rows present run the item; NO on a tap closes (slot 0x80) when the edit flag is clear, otherwise clears the flag. **[V]** Who sets the edit flag (+0x50) is **[O]**.
- **[C]** against the study: only encoder-click codes 0x29..0x30 (ST 0x28..0x2f) are consumed. TRIG keys 0x19..0x28 and every other code go on to `View::vfunc_2`. **[V]**
- Page keys (DT2/DN2 1..6, ST 0x13..0x17) close the list on the first press and pass on, so the page changes. **[V]**
- Level encoder (id 9), not in edit mode: `move(count x (pushed ? 8 : 1))` through the filter with config `0x44d2e600` (ST `0x443db124`), the third object at stride 0x1c from `0x44d2e5c8`, which is class E in 201's order: 6 counts per row ([201](201-stock-encoder-filter.md)). In edit mode it adjusts the value unfiltered by `count x (pushed ? sens : 1)`. **[V]** The class by order, not by re-reading 201's table: **[D]**.
- Encoders 1..8 adjust the selected row through the filter with `count x (pushed ? sens : 1)`, no edit mode. **[V]**
- Scroll is cursor-edge, step 1; selection on re-entry is whatever the opener selects: **[O]**.

## 3. Dialogs

Stock windows are modal and return 1 for nearly every key.

| window | behaviour |
| --- | --- |
| Confirm `0x401114f0` | YES tap: close, then `cb(true)`. NO tap: close, then `cb(false)`. TRIG keys pass only when the ctor flag is set; all else swallowed. **[V]** |
| Choice `0x40116e44` | first press only, clamped, no wrap; flag at +0xac nonzero = UP/DOWN, zero = LEFT/RIGHT. YES or level push tap: `cb(index)` THEN close (order opposite to Confirm). NO tap closes silently. FUNC goes to the View default. **[V]** |
| Message `0x4011631e` | YES or NO tap with FUNC clear closes; always returns 1. Auto-close after 60 view ticks (+0x68 = helper 0x78 / 2) = **2.0 s**. **[V]** |
| Popup `0x40119434` | NO tap (FUNC clear) closes; other keys to `View::vfunc_2`; countdown in the view tick, +0x60 = helper / 2 per caller. **[V]** |
| Progress `0x40119498` | `return 1`: every key swallowed, not cancellable. **[V]** |

## 4. Text entry

NameView (`0x40118260`). **[V]** unless marked.

- UP +1 and DOWN -1 on the character table, on any down, wrapping at both ends. LEFT/RIGHT move the cursor, clamped to [0, min(len, maxlen-1)].
- YES tap: trim trailing blanks, call `done(text)` only if non-empty or the allow-empty byte (+0x94) is set, then close. FUNC + YES tap inserts a blank. NO tap: close, no callback. FUNC + NO on any down (repeats too) deletes.
- FUNC down opens a character-picker popup (RTTI name `HighScoreView`, 0x160 bytes); any other key down while FUNC is held closes it (manual 6.5.1: hold FUNC, arrows pick, release inserts).
- **[C]** SETTINGS tap (FUNC clear) calls `0x401179d8`, which builds a RANDOM name (`FUN_4011885c`, a switch on a random value & 7 over word strings), not blanks. Manual 6.5 agrees ("press SETTINGS to create a random name").
- Character set A (A-Z, then Latin-1 C5 C4 D6 DC DF C6 D8 C7 D1, `0-9`, `~!@#$%^&()_+-=`, space) at `0x44d2e714`, initialised at static init (DT2 `0x401d1d66`, `FUN_4015323c(1)`); literals DT2 `0x4025dea9`, DN2 `0x40236ec3`, ST `0x40270bfb`. Set B (`0x4025dee6`, `0x40236f00`, `0x40270c38`) is not used by NameView.
- The data knob also picks characters (manual); not traced: **[O]**.

## 5. Page keys

`ParameterPageView::vfunc_2` `0x4006cf20`, codes 1..6. **[V]** in outline; the group test `0x4006a834` was not traced: **[O]**.

- **Tap cycles.** The armed flag `DAT_4099d0fd` is set by a first press of this page's own key. On a release with tap, own key, no repeat and peek clear, the page index goes +1 (wrapping to 0 when unchanged).
- **Hold peeks.** The peek flag (+0x190) is set on any down with the repeat bit, so on the FIRST auto-repeat (200 ms), not at hold6 (533 ms).
- The next up with the peek flag set clears it and is swallowed: no page change.

## 6. What digikit sees today

**[C]** Now `dk_input_event.flags` carries these bits (`DK_INPUT_FLAG_*`, design-system section 15 "The event"); the paragraph below describes the state before it.

Through #1189 a view's `input` gets `dk_input_event` with `pressed` only (`ui_view_call_key`, `runtime/platform/ui/src/view_pool.c` on milestone A). Repeats arrive as further presses; FUNC, tap, hold and double are not exposed. **[D]**, from our code; not re-read by the second agent (those files are not in the main tree). The firmware side supports it: the repeat bit is in the raw flags. Consequence: `dk_input_event` needs a `flags` word mirroring the firmware bits above, from `[input.key_flags]`, so no module reads the raw device word. A release without tap (another key went down, or the encoder was turned) must not act.

## 7. Consequences for the design system's interaction layer

Six pure behaviours, each `(state, event) -> action`, with the verified corrections:

| behaviour | rules |
| --- | --- |
| list | clamp, FUNC pages by `visible`, LEFT/RIGHT +-1 / +-8; pass TRIG keys and unlisted keys on (consume only encoder clicks); page keys close and pass on |
| dialog result | YES/NO on tap; Confirm closes then calls back; Choice calls back then closes, NO silent; message and popup close on a key or after 2.0 s (60 view ticks of 33.33 ms); progress never cancels |
| value | the 201 filter, saturating clamp |
| encoder move | 201's filter, class E, 6 counts per row |
| text | wrap on UP/DOWN, cursor clamp, SETTINGS = random name, FUNC-hold picker optional, set A on all three devices |
| page peek | tap cycles when armed by the page's own key press; the first repeat (200 ms) peeks; the release after a peek is swallowed |

Stays the firmware's: the stock windows themselves (`dk_ui_confirm`, `dk_ui_choice(_at)`, `dk_ui_message`, `dk_ui_toast`, `dk_ui_text_input`), repeat, hold, double and tap stamping, chord memory, encoder batching. The pure behaviours serve module-drawn views that need the same feel.

**Plug-in seam.** The encoder feel lives in the crate `packages/dkcontrols` (`KnobMotion::turn` / `settle`, with the class parts `TurnStep` and the count factors `TurnCurve`), wired into the machines service by #1213.

## 8. Manual cross-check

DT2 manual: 6.1 (navigation, YES select, NO back), 6.3 (FUNC + UP/DOWN moves a menu page), 6.5 and 6.5.1 (naming, FUNC + NO erase, FUNC + YES space, FUNC hold popup, SETTINGS random name), 6.2.3 (FUNC combos are hold FUNC + short press), 6.2 and the parameter section (press repeatedly cycles pages, press and hold shows all values): all agree. The manual gives no end-of-list behaviour; the bytes say clamp. Message and popup times and Confirm are not in the manual. DN2 and ST manuals not checked **[O]**.

## 9. Open items

- **[O]** The list edit flag setter (+0x50) and selection on re-entry.
- **[O]** The page-group conditions of `0x4006a834` and the exact peek display.
- **[O]** The bit that sets chord memory `0x44dc8614` (no static reference); "tap" is verified as the last pressed key only.
- **[O]** FUNC + encoder on parameter pages and FUNC jumping parameter values (manual 6.2.1).
- **[O]** The data knob picking characters in text entry.
- **[O]** DN2 and ST manuals; the DN2/ST variants of the picker and message timing were read by shape.
- **[O]** What digikit's views receive: the second agent could not read `view_pool.c`.

- **[D]** ST 1.42: under a held step key (TRIG n), the stock sound-parameter setter `SoundParameterSet::vfunc_30` (`0x40013304`, store at `0x40013378`) writes the live sound word `sound + 0x14 + 2 * index` and, through `FUN_40019150` (UIStates, SequencerStates, `FUN_40029faa`), records the p-lock; with no sequencer running nothing restores the word, so the word does not stay at the base value. Recipe: `DIGI_WRITE_WATCH=<word>+4 DIGI_WRITE_WATCH_AFTER=cacr DIGI_WRITE_WATCH_OUT=<file>` on the SMP word; 14 stores from that one PC for 16 events of 4 counts (the first four swallowed by the filter, finding 201), none on release. Our code does not write it.
