# Stock scrolling text: the selected row of the compact menus (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** verified here (a second agent checked it against image bytes), **[D]** read once or measured once, **[O]** open. Read from the decompiled code of DT2 1.17 and measured once on the emulator; DN2 1.12 and ST 1.42 were compared by their code only. Companion of [203](203-stock-ui-geometry.md) section 3 (the compact list) and [207](207-stock-geometry-panels-tags-waveform.md) section 1 (the panels).

Digikit's component is `dk_scroll_text` (`sdk/include/dk/ui/components/scroll_text.h`, metrics `sdk/include/dk/ui/metrics/scroll_text.h`).

## 1. Where the stock scrolls

- **Only the selected row of a CompactVerticalMenuView and its subclasses.** The compact paint `0x40110970` (DN2 `0x401122e4`, ST `0x400f572c`) draws the row whose index equals the cursor row (vtable slot `0x3c`) from the character at the offset `[0x22]` (byte `+0x88` of the Menu sub-object) instead of the first one; every other row starts at the first character. The text is then cut to the room by `0x4011477c(font, room_px, str)`, which returns the count of whole characters that fit. **[D]**
- Subclasses that tick it (slot 38 is the compact tick, `0x40110e98`): MenuWithPopoutSideBarsView (`0x40115f1c`: SoundManager, KitManager, ProjectManager, whose lists carry the names), SampleManager (`0x40024254`) and DesignerVerticalMenuView. **[D]**
- **Every other list cuts, none scrolls.** SampleListView, MachineListView, ModDestListView, SoundSlotListView, KitBrowser, SoundBrowser, the settings lists (VerticalMenuView, max 66 px) and the title bars call `0x4011477c` and draw the first `n` characters. HelpBubbleView cuts its text at 108 px the same way. **[D]** (a search of the 27 callers of the width function `0x4011467a` and the 24 callers of `0x4011477c` found no other offset)
- The text call has no pixel offset: the glyph loop of `0x40113a84` skips a glyph at a negative x but no caller passes one for a scroll. The scroll is by whole characters. **[D]**

## 2. The rule

The tick is `FUN_40110d44` (DN2 `0x401126b8`, ST `0x400f5b00`; the three have the same decompiled body, the same constants and a global divider each: DT2 `0x44d2e5c4`, DN2 `0x44508db0`, ST `0x443db0e8`). **[D]**

- **Time.** The divider counts `vfunc_38` calls and acts on every third (`counter + 1 > 2`, then reset): one scroll step per three menu ticks. **[D]**
  The menu tick period was measured on DT2 with the guest paused and stepped in 0.5 ms of emulated time (132 M instructions a second): the divider's value changed at 5.0, 38.0, 71.5, 105.0, 138.5 and 171.5 ms, a period of 33.3 ms (30 Hz), so **a step is 100 ms** (10 characters a second). **[D]** DN2 and ST were not run; their dividers have the same form.
- **State** (Menu sub-object): `[0x22]` offset in characters, `[0x6c]` direction (0 back or at the start, nonzero forward), `[0x6d]` pause counter (0 while moving). **[D]**
- **A text that fits** (its length `<=` the count of characters that fit its room, counted from the first) resets the offset to 0 and changes nothing else. **[D]**
- **Otherwise one step:** with the pause counter at 0, a backward step lowers the offset by one, or at an offset of 1 or less sets it to 0 and starts the pause (counter 1); a forward step raises it by one and, when `length - offset <= fit`, starts the pause. While the pause counter is above 0 each step raises it, and from 9 it goes back to 0 and the direction flips. The offset is then clamped to `0 .. length - 1`. **[D]**
- **So:** start delay 9 steps (0.9 s: the step that starts the pause and 8 more), then one character a step to the end, a hold of 9 steps (0.9 s) there, then back at one character a step, and a hold of 9 steps at the start. A bounce, not a wrap: no gap and no loop. **[D]**
- **Reset.** The Menu's cursor setter (`0x40114f44`, all three modes) ends with slot 19, `CompactVerticalMenuView::vfunc_19` (`0x40110588`), which sets the offset, the direction and the pause counter to 0: every move of the cursor starts the text again from its start, with the 0.9 s delay. **[D]**
- **Clip box.** The room is slot `0x8c` of the menu (the row's text width, 203 section 3: the list width less the scrollbar and its gap). A check mark or a value drawn by the item's own call is not part of it. **[D]**

## 3. Open

- **[O] Tried 2026-12-17 on DT2, not seen.** The longest name stock allows (16 characters, NameView maxlen 0x10) saved through MANAGE PROJECTS > RENAME: `NEW ` and twelve `$` (widest glyphs, 6 px each). The row room is about 83 px, so the twelfth `$` is cut and the name overflows by one character, yet 5 s of emulated time at 100 ms with the cursor on the row (after a move) showed no change in the frame; the menu divider at `0x44d2e5c4` does count 0, 1, 2. Not explained: the row carries the current-project marker (5 px, not in the fit count?), or the fit count and the cut differ. A longer name (the sample manager) is needed. Names of 16 characters in a normal-width list never overflow, and with the command panel open the list loses the cursor and does not scroll.
- **[O]** The scroll was not seen on a screen. The default emulator card has no kit, project or sample name wider than its room (the project list shows empty slots), the SampleManager panics in the emulator (finding 07), and renaming a kit to a long name was not tried. The rule above is read from the code and the period from the divider; a capture of a row at known emulated times (offset 0, 1, the end, back) is the missing check.
- **[O]** The tick period on DN2 and ST (same code, not run).
- **[O]** Whether the item's own draw call (`0x40115808`, run after the text at the row's origin, 203 section 3) stays still while the text scrolls: the paint order says it does, not seen.
