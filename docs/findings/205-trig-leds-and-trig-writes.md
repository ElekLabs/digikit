# The trig-key LEDs of the pattern grid, and how the firmware writes and undoes trigs (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** read from the bytes and seen on the emulator here (2026-12-17, second pass), **[D]** read once from disassembly, **[O]** open, **[C]** corrects the first version of this finding (2026-12-16). Addresses are DT2 1.17 unless named.
Why it matters: mantra wants the trig keys to show the pattern a track will play ([sequencer-change](../plans/sequencer-change.md) 12.5), and a bake that writes that pattern into the track (12.10).

## Result

- **Recolouring one step key works on all three devices [V].** A 58-byte trampoline reached by a `jmp` over the 6-byte shared write (section 1) changed the LED of one chosen step of one track, left the other 15 keys alone, let the playhead pass over it, and the LED went back when the 6 original bytes were written back. DT2, DN2 and ST each ran it in guest memory only (`mem.cf.write`), and no firmware byte was kept.
- **The register with the track is the track on all three [V]** (D3). A hook set for track 1 did not change the grid of track 0.
- **The step loop runs only in GRID RECORDING [V] [C].** With RECORD off, in live recording, and under KEYBOARD, PTN and TRK, the shared write ran 0 times a second. So 12.5 shows rested steps in grid recording only, unless the grid LEDs are drawn by another route.
- **The LED frame runs at 30 Hz, always [V] [C].** A change of the hook's value shows within one frame (34 ms) while stopped and while playing; nothing has to be marked dirty.
- **The playhead is safe [V].** It is written earlier in the frame; the setter keeps the first write to an LED.
- **Trig edits have no undo buffer [D].** UNDO CLEAR and UNDO PASTE use a one-slot clipboard of the whole track.
- **What marks the project as changed is not found [O].** A bake needs it.

## 1. The step keys' LED write

`PatternGridView::vfunc_18` is the view's slot 18, reached through slot 2 (`LedHandler`, thunk 0x40070444, `this` minus 0x68). It draws the 16 step keys in grid recording.

| Item | DT2 1.17 | DN2 1.12 | ST 1.42 | Mark |
| --- | --- | --- | --- | --- |
| `PatternGridView::vfunc_18` | 0x4006fc6e | 0x4006a614 | 0x4003ecec | **[V]** |
| Shared LED write (hook site) | 0x40070384 | 0x4006ad2a | 0x4003f154 | **[V]** |
| Bytes | `2f00 2f02 4e96` | `2f00 2f02 4e96` | `2f00 2f02 4e95` | **[V]** |
| Resumes at | 0x4007038a | 0x4006ad30 | 0x4003f15a | **[V]** |
| Setter `(LedManager, led, layer, value)` | `FUN_400308e0` | `FUN_4002c318` | `FUN_40008220` | **[V]** |
| Key to LED | `FUN_400309f6` | `FUN_4002c42e` | `FUN_40008336` | **[V]** |
| Setter register in the loop | A6 | A6 | A5 | **[V]** |
| LED id of trig key k in `leds.get` | 25 + k | 25 + k | k | **[V]** |

The write is `push D0` (the LED id), `push D2` (the LedManager), `jsr (setter)`: no PC-relative operand, so a `jmp abs.l` (6 bytes) replaces it and the trampoline ends with the same two pushes, `pea resume` and `jmp (setter)` (the same stack as the `jsr`). D1 is free there.

Registers and stack at the write **[V]** (DT2 and DN2 by reading the loop and by the effect of the hook; ST by logging D3, D5 and D6 to memory and by the effect):

| Where | Holds |
| --- | --- |
| D3 | the track index (`FUN_4004abb8` of the view's +0x80; ST `FUN_4001ff74`); it is not touched in the loop. On the ST ready state the selected track was 11 |
| D5 | the absolute step (page * 16 + key) |
| D6 | the key 0..15 |
| D0, D2 | the LED id, the LedManager |
| A4 | the track record (`FUN_4003f304(pattern, track)`, 0x84 bytes per track from +0x70) |
| 0(SP), 4(SP) | the layer, the value |

The loop is reached only in grid recording. `FUN_4005ac1e` (the view's +0x270 when +0x269 is set) is that flag; when it is set and the byte at +0x44 is set, the view draws the page row on the keys and skips the loop. `FUN_4005ad8c` (+0x272) and `FUN_4005ad40` (live recording, +0x271) select the RECORD LED's layer; with `FUN_4005ac1e` false the loop runs only if `FUN_4005ad8c` is true and key 0x11 is not down.

**What branches to the write.** In the three loops, the write has these entries and no others: the fall-through of the common path, the out-of-length path (`bra.w` at 0x400702bc) and the empty-selected path (`bra.w` at 0x40070420); ST has the same paths (0x4003f5ec, 0x4003f602). The disassembly shows no jump from outside the function **[D]**; other callers of the setter draw other keys and views, and do not reach this site: the write ran 0 times a second under KEYBOARD, PTN and TRK **[V]** (DT2 and DN2).

### The setter and the layer **[V]** [C]

The first version took the layer for the reason a key is lit. It is a claim:

- `FUN_400308e0` ignores a write to an LED whose layer is already non-zero. `FUN_4003098e` sets all layers and values to 0 at the start of each LED frame, so the first write with a non-zero layer wins in that frame.
- **Layer 1 sends the value 1 (off), whatever value is passed** (the setter's `moveq 1` branch). Any other layer sends the value as it is. The value reaches the panel only if it differs from the last one sent (`FUN_40134040`), so a steady LED costs no serial bytes.
- At the end of the frame `FUN_400309b6` writes layer 1, value 1 to every LED nobody claimed.

So a hook that wants a colour must leave the layer at 2, 3 or 4, and must not use layer 1.

### What the layer and value mean (DT2 and DN2 have the same constants)

Per step in grid recording, with T = the step has a trig that plays (`FUN_400542ca`), K = the step has a trig that is muted (`FUN_40054326`: the trig bit is set but the track's trig-on bit, or the step's own bit 0x80 when its 0x800 flag is set, is clear), E = the track is in the stock Euclid mode (`FUN_40055154`), S = `FUN_40053c26` for the step (a per-step state of the track record at +0x2c, not named **[O]**), P = the step is the one `FUN_4005b38e` names (the step being edited **[O]**, only when E is false and `FUN_4005ad8c` is true).

| Case | Layer | DT2/DN2 value | ST value | Seen |
| --- | --- | --- | --- | --- |
| step at or past the track length | 1 | (off) | (off) | not driven here |
| T, not S | 2 | 0x11 | 3 | **[V]** (lit trig) |
| K (muted trig), not P, not S | 2 | 0x41 | 0x17 | **[D]** |
| T or K, and P | 2 | 0x21 | 9 | **[D]** |
| any of the above, with S | 3 | same values | same | **[D]** |
| no trig, S | 3 | 0x11 (0x21 with P) | 3 (9 with P) | **[D]** |
| no trig, no S, P | 4 | 0x1a | 0xb | **[D]** |
| Euclid track (E), generated step | 2 or 3 | 0x41 or 0x85 | 0x17 or 0x28 | **[D]** |
| no trig, no S, not P | no call | the key goes off at the frame end | | **[V]** |
| playhead (`FUN_4003094a`, before the loop) | 1 | 0x71 | 0x14 | **[V]** |

The old table put 0x41 on "a lock without a trig"; the code says it is a muted trig, and no lock test is in the loop **[C]**. What S is stays **[O]**; a hook that tests layers 2 and 3 treats it like the trig case.

## 2. Does the grid redraw, and when **[V]** [C]

`FUN_4003117c` is the LED frame (registered as `FUN_400311c4` in `Brain`). Probed on DT2: 60 frames in 2000 ms emulated, with the grid view's draw called 60 times in the same time, stopped and playing, in every mode tried. The gate at the manager byte +0x21 (set by `FUN_4011bc80` through `FUN_4011b15e`) was passed on each of the 60: the byte is never cleared in the code read, so nothing is gated in practice. Each frame: `FUN_4003098e` clears the layers, `FUN_4011bd1e` asks the views from the top (`LedHandler` slot 2, no opacity test **[D]**), `FUN_400309b6` turns unclaimed LEDs off.

- A change of what the hook returns shows within one frame. Stopped, a new value was in the LED list 34 ms after the write (DT2 and DN2). While playing it showed within the next 40 ms sample.
- Under the stock SETTINGS and FUNC views the hooked step stayed recoloured (DT2 and DN2) **[V]**. A module page of ours was not tried **[O]**: it would hide the grid LEDs only if it claims the keys first.
- Only grid recording runs the step loop (see the Result).

## 2a. Values and cost **[V]**

The emulator's `leds.get` gives the byte as the guest sent it on DT2 and DN2 (all 33 values written were read back unchanged), so it shows the value, not the colour. The colours are the inference of finding 19: bits 4 to 6 a colour mask (0x10 red, 0x20 green, 0x40 blue), the low nibble 1 bright and 0xa dim; no hardware check **[O]**. ST sends packed states through a palette, so `leds.get` gives a decoded faceplate value, and the value passed to the setter is an index of the palette: values 0..0x30 on the selected key of the ST read 4,5 to 0x1a (dim red), 3,7,8 to 0x11 (red), 9,a to 0x21 (green), 0x17 to 0x31, 0xe to 0x41 (blue), 0x14 to 0x71 (white), 0x1a to 0x51; 0, 1, 2, 6, 0xc, 0xd, 0x11, 0x1e, 0x22, 0x29 and up gave 0x01 (off).

Candidates for "programmed, resting now":

| Device | First | Second | Reason |
| --- | --- | --- | --- |
| DT2, DN2 | 0x1a | 0x41 | 0x1a is the stock dim red the grid already uses (empty selected step); 0x41 is the stock colour of a muted trig, which means nearly the same, so it may be read as a mute |
| ST | 4 | 0x17 | 4 reads as the dim red 0x1a; 0x17 is the stock muted-trig value and read as 0x31 |

Cost: the write ran 244 times in 2 s with 4 trigs (120 a second, 4 steps times 30 frames; DT2 and DN2), and 210 a second on the ST (7 lit steps on its default pattern). A key with no trig makes no call, so at most 16 keys give 480 a second. The trampoline is about 15 instructions on the path with no match, so at most about 7,000 instructions a second.

## 3. Setting and clearing a trig (DT2)

| Item | Address | Mark |
| --- | --- | --- |
| Set a trig `(track, step, 1)` | `FUN_40059988`, called by `PatternGridView::vfunc_2` at 0x40071676 and 0x4007187a | **[D]** |
| Flag write it wraps `(track, step, mask, value)` | `FUN_400597c8`: the u16 at flags + 2 * step, sets bit 0, clears 0x800, 0x1000, 0x2000 and 0x4000 | **[D]** |
| Note record of a new trig | `FUN_40059610(track, step, 0)`, through `NotePoolStepChangedInfo` at 0x400392be | **[D]** |
| Clear a trig `(track, step, flag)` | `FUN_40059ac0`, called at 0x40071428; releases the note record through `FUN_40054cac`, then `FUN_400391a4` | **[D]** |
| Changed notice | 0x40059960 to 0x4005997c: slot +0x10 with `TrackStepChangedInfo` (typeinfo 0x401f5f0c) and the step | **[D]** |
| The view's redraw byte (+0x15), not a save flag | `FUN_4011b15e` | **[D]** |
| The observer that marks the project as changed | not found | **[O]** |

The writes run in the UI task. `FUN_400597c8` and `FUN_40059988` raise no interrupt mask and take no mutex, and the tick ISR reads the same arrays. No "pattern busy" guard was found **[O]**.

## 4. Undo (DT2)

Trig edits are not undoable on the device. `PatternGridView::vfunc_13` (0x4006fb8a) shows UNDO CLEAR and `vfunc_14` shows UNDO PASTE, both from a one-slot clipboard **[D]**. `FUN_40057ff0` (clear track) fills it and then clears the track; `FUN_400573a0` restores it.

| Clipboard offset | Size | Contents |
| --- | --- | --- |
| +4 | 0x6a5 | track record |
| +0x6a9 | 0x5d10 | note pool |
| +0x63b9 | 0x11400 | lock object |
| +0x177bc | a word | track index |

## 5. What this means for mantra

- **12.5 works as a hook at the shared write [V].** The trampoline reads D3 (track), D5 (absolute step) and 0(SP) (layer), and for layer 2 or 3 and a rested step replaces 4(SP) with the resting value. It needs the mask of the track for this pass (a service call or a table the hook reads) and returns at once for other tracks. Undoing the hook restores the 6 bytes.
- **Scope:** it recolours only in GRID RECORDING. The plan's picture ("the trig keys show what the track will play") then holds in that mode only; in other modes the keys are not drawn from the programmed trigs at all on DT2 and DN2. Em should know before 12.5 is built.
- **Better place?** Not found. (a) A module view as `LedHandler` (the walker takes any view of the stack that casts to it, topmost first, and the setter keeps the first claim) could draw all 16 keys itself, but then it re-implements the grid's loop (length, selection, muted trigs, Euclid, playhead) and exists only while the view is open. (b) There is no function that computes the value: the choice is inline in `vfunc_18`, so the write is the narrowest site; hooking the setter instead would run for all 49 LEDs and must tell the grid's calls apart. Recommendation: the hook at the shared write, on each device, with the layer test (2 or 3) and one resting value per device (DT2 and DN2 0x1a, ST 4, to be confirmed on hardware).
- **12.10:** call the firmware's own setters (section 3), which keep the note records right, rather than writing the arrays. To be undoable, a bake must fill the clipboard as `FUN_40057ff0` does without calling it, because that call clears the track. Find what marks the project as changed first.

## 5a. As built (2026-12-17) **[V]**

The hook is `cf.sequencer.hook.grid_trig_led` of the sequencer service: a relay site (`context = "ui"`, policy `single`, the tail `copy 0 6` that the port resolver derived: the three displaced instructions have no PC operand), entry `grid_trig_led` in `services/sequencer/dks/src/hooks.rs`. No other service or patch claims the site (the anchors resolve by function hash and offset; no other declaration names that function). The relay hands the registers (D3 track, D5 step) and the stack (layer, value); the hook writes word 1 of the stack and answers `Continue`. Rule of recolouring: layer 2 and the device's plain value (`TrigLook::plain`: 0x11, ST 3) and `StepMasks::rests(track, step, counter pass)`. Layer 3 is recoloured too, when the step's trig bit is set (section 5d): a trig with state S and a lock without a trig both write layer 3 with the same value, the trig bit tells them apart (section 5b says what S is). The hook runs in the UI task at interrupt level 0 on all three devices (section 5c) **[V]**.

## 5b. What layer 3 is, and the first pass (2026-12-17)

**S is a lock of any parameter on the step [C, V].** The first version of this section read `FUN_40053c26(record, step)` as "a lock on the track's selected parameter". The word at record +0x3c is the **track index**, not a parameter: read on DT2 for the records of tracks 1, 2, 3 and 9 it was 0, 1, 2 and 8 (all four records share one lock object, record +0x2c) **[V]**. `FUN_4004052a` and `FUN_400404c4` then read one byte at `*(lockObject + 0x10) + 0x5510 + track * 0x80 + step`, the count that `FUN_40040650` keeps of the locked parameters of that track at that step (it counts the 80 lock rows of 0x102 bytes whose track byte matches and whose value for the step is not negative) **[D]**. So layer 3 appears for a step with a lock of **any** parameter, and there is no selected parameter in the test. On DT2 with a trig on key 5 of track 1 (grid recording, the lock hook replaced by a probe that wrote 0x1a for a plain trig of that step), poking the count byte of (track 1, step 5) to 1 turned the write from layer 2 value 0x11 into layer 3 value 0x11 and the key read 0x11 (not recoloured); back to 0 it was layer 2 again and the key read 0x1a; the byte of another track did nothing **[V]**. A rested trig with a lock of any parameter writes layer 3 (recoloured since section 5d).
**A real lock was not made on the emulator [O].** On DT2 a trig key held (the panel input the chord of TRK uses) while ENC A to ENC D, and E, were turned, on the TRIG, SRC, FLTR and AMP pages, with RECORD on and off, held 0.3 to 1.2 s, wrote nothing to the lock rows, the count table, the track records or the pattern (a write guard over the pattern, its lock object and the kit saw 0 writes, while the control, a trig key press, gave 359 hits), and the key's LED did not change while held. The encoders did change the page (the frame hash) on some pages. So the count byte above was poked, not made by a lock; how a user's hold and turn reaches `FUN_40040650` is not found.
**What the write says [D].** Layer 3 with the plain value is a trig with a lock, or a lock without a trig (value 0x11 both); the muted forms are 0x41 in layer 2 or 3 and the edited ones 0x21, never recoloured. The write alone cannot tell the two plain cases apart. The step's trig bit (section 3, bit 0 of the u16 at `2 * step` of the flags the record's slot 0x28 gives; the record is a `TrigParameterSet`-like view object at pattern + 0x70 + track * 0x84, not the engine record `pattern_in_use` chooses) would. Section 5d reads it: built.
**The first pass.** Pass 0 is the first pass of every start (finding 196 section 16). The keys use the mask published for pass 0 (`StepMasks` `first`) whenever the transport is stopped and the track has one, since the next PLAY plays it; paused or playing they use the counter's pass. The transport is read with the firmware's own predicate (`cf.project.fn.transport_state`, 0 stopped, 1 playing, 2 paused). Seen on the emulator (DT2, DN2 and Syntakt, `sequencer-leds.device.test.ts`): see the test's record.

## 5c. Which task runs the hook (2026-12-17) **[V]**

PC probe (`pc.probe.set` with `task_ptr` = `cf.rtos.value.current_tcb`, no hook installed) on the LED write site and on the key walker (`cf.input.site.key_event_walk`, which runs in the UI task), grid recording with two trigs, stopped for 1 s and then playing for 2 s, no DSP:

| Device | Task at the LED write | Task at the key walker | IPL, SR at the write | LED write hits (stopped 1 s, playing 2 s) |
| --- | --- | --- | --- | --- |
| DT2 1.17 | 0x40966ee8 | 0x40966ee8 | 0, 0x2004 | 62, 122 |
| DN2 1.12 | 0x4059e1c0 | 0x4059e1c0 | 0, 0x2004 | 60, 124 |
| Syntakt 1.42 | 0x405d4a28 | 0x405d4a28 | 0, 0x2004 | 168, 344 |

Every hit of each probe is in one task at IPL 0, the one that runs the key walker, so the hook is a UI task hook and never an interrupt. (The Syntakt probe was armed once the main UI was reached.)

## 5d. The trig bit, and recolouring layer 3 (2026-12-17)

**Where the trig bit is [D, read on the three images].** The per-tick trig builder (DT2 1.17 FUN_400d6982, called at 0x400d8200 from FUN_400d7b92; DN2 1.12 FUN_400d87b8, called at 0x400da098 from FUN_400d99de; ST 1.42 FUN_4008b8fa, called at 0x4008cf86 from FUN_4008c99c) loads the step's flag word with `move.w (0,A1,A2),D5w`, where A2 is the pattern, `A1 = track * record + 2 * step` (record 0x6a5, ST 0x499; `lea (0x0,A5,D3*0x2),A1`) and the displacement is 0: **the flag words are the first 128 words of the track's record**. It tests bit 0 (`moveq 1; and.l D5,D1`; bit 2 is the mute-like one) before it goes on to build the trig. The panel's setter `FUN_400597c8` (section 3) writes the same word. On DT2 and DN2 the step it reads is `list[step % count]` when the track's step list count (record +0x5a4) is not 0 (the ST list holds bytes from +0x459); the grid's own test T (`FUN_400542ca` through `FUN_40053b30`, slot 0x28 of the view's object for the flag array, step clamped to 0..127) reads the flag word of the step it draws directly, as the service does.

**Port value.** None: the offset is 0, and an extern at 0 reads as absent in a service file (`number()` of `dks/src/firmware/pattern.rs`), so the offset is the constant `TRIG_FLAGS_AT` of `Layout` (`services/sequencer/src/pattern/record.rs`) with the bit `TRIG_BIT`, the same on the three devices. The record size is the existing port value `cf.sequencer.value.track_record_size`. The device test reads the flag word of every track from the pattern pointer and finds the one track with the two trigs just placed, on each device, so the constant is checked against the image's memory.

**Which record.** `FirmwarePattern::has_trig` takes the record of `pattern_in_use` (the live pattern, or the previous one while the track's flag byte counts steps of a queued switch), as the pass length does. The grid draws the live pattern. They differ during a queued switch, for the steps the flag counts: a key then takes its colour from the trig bit of the pattern that is playing (a lock without a trig in the live pattern can show as a trig if the previous pattern had a trig there, and the reverse); it settles when the switch is done. An unreadable pattern (null pointer, a port without the values) claims nothing: the write stays stock.

**Seen on the emulator [V] (`sequencer-leds.device.test.ts`, stopped transport, first mask resting steps 4, 8 and 12; trigs on keys 1 and 5, a lock on step 4 and on step 12 of the selected track).** DT2 and DN2: key 5 (rested trig with a lock) 0x1a, key 13 (lone lock, rested step) 0x11, key 1 (trig that plays) 0x11. The lock is the count byte of (track, step) at pattern + 0x1d360 (DT2) and pattern + 0x1d540 (DN2) + track * 0x80 + step, written with `mem.cf.write` (the lock data base 0x17e50 plus 0x5510, DN2 0x56f0, from the readers `FUN_400404c4` and `FUN_4003ccb0`); the user's hold and turn was not tried again. Syntakt: the trig bit is checked (the one track whose flag word changed at both steps), the lock is **not driven** [O]: its lock storage differs (a per-pattern block, `FUN_4001729e` counts into words at +0x8e; the count the grid's layer 3 test reads was not found), so layer 3 on the Syntakt has host tests only.

**Cost.** The trig bit is read only for a layer 3 write whose step the mask rests: two byte reads inside the existing UI-task hook.

## 6. Still open **[O]**

- Colours are inferred from finding 19; no hardware check of 0x1a, 0x41, or ST 4.
- A digikit module page over the grid was not run (only stock SETTINGS and FUNC views).
- What P means; a layer 3 write from a lock made by the panel (only the count byte was poked, section 5b); how the step tests in the Euclid branch map to the user's view.
- The project-changed flag for 12.10.
- Syntakt: the hook was proven on its ready state with track 11 selected; other tracks and FX track (track 12 has an extra LED write at the end of the function) were not run.
