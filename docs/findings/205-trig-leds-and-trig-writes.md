# The trig-key LEDs of the pattern grid, and how the firmware writes and undoes trigs (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[D]** read once here from disassembly, **[O]** open. Nothing here is **[V]** yet: a second agent has to read the same bytes, and the hook needs one emulator run. Date 2026-12-16.
Addresses are DT2 1.17 unless named.
Why it matters: mantra wants the trig keys to show the pattern a track will play ([sequencer-change](../plans/sequencer-change.md) 12.5), and a bake that writes that pattern into the track (12.10).

## Result

- **There is one shared LED write for the step keys on every device [D]**, 6 bytes with no PC-relative operand, so it can be a hook site. A hook there changes a step key's colour only.
- **The playhead is safe from that hook [D], [O] until an emulator check.** The firmware writes it earlier in the same frame, and the setter keeps the first write to an LED.
- **The grid still refreshes under a module page [D] (DT2).** The LED walk visits every view and does not test opacity.
- **Trig edits have no undo buffer [D].** UNDO CLEAR and UNDO PASTE use a one-slot clipboard of the whole track.
- **What marks the project as changed is not found [O].** A bake needs it.

## 1. The step keys' LED write

`PatternGridView::vfunc_18` is the view's slot 2 as a `LedHandler`. It loops over the 16 step keys.

| Item | DT2 1.17 | DN2 1.12 | ST 1.42 | Mark |
| --- | --- | --- | --- | --- |
| `PatternGridView::vfunc_18` | 0x4006fc6e (thunk 0x40070444) | 0x4006a614 | 0x4003ecec | **[D]** |
| Shared LED write (candidate hook site) | 0x40070384 | 0x4006ad2a | 0x4003f154 | **[D]** |
| Bytes | `2f00 2f02 4e96` | `2f00 2f02 4e96` | `2f00 2f02 4e95` | **[D]** |
| Resumes at | 0x4007038a | 0x4006ad30 | 0x4003f15a | **[D]** |
| Setter `(LedManager, led, layer, value)` | `FUN_400308e0` | `FUN_4002c318` | `FUN_40008220` | **[D]** |
| Key to LED | `FUN_400309f6` | `FUN_4002c42e` | `FUN_40008336` | **[D]** |

On DT2 the loop is 0x400702aa to 0x40070396: D3 = track, D5 = absolute step, D6 = key, A4 = the track. At the shared write, 0(SP) is the layer and 4(SP) the value. Whether D3 holds the track on DN2 and ST was not checked **[O]**.

The layer says why a key is lit, so a hook must test it:

| Layer (DT2) | Meaning | Mark |
| --- | --- | --- |
| 2, 3 | a step with a trig or a lock | **[D]** |
| 1 | a step past the track length (0x400702bc) | **[D]** |
| 4 | an empty step that is selected, value 0x1a (0x40070420) | **[D]** |

A step with no trig and no lock makes no setter call, so its key stays off. ST uses other values (3, 9, 0xb, 0x17).

**The playhead** is written at 0x40070292 through `FUN_4003094a`, value 0x71, before the loop. The setter ignores a write to an LED whose layer is already set (finding 19), so the loop cannot overwrite it.

## 2. A module page on top (DT2)

`FUN_4003117c` (through `FUN_400311c4`) runs for each LED frame: `FUN_4003098e` clears the layers, `FUN_4011bd1e` asks the views, `FUN_400309b6` turns unclaimed LEDs off, then a flush. `FUN_4011bd1e` walks every view, topmost first, and calls slot 2 of each one that casts to `LedHandler`, with no opacity test **[D]**. So a module page stops the grid's LEDs only if it claims those keys first or takes the grid off the stack.

Open **[O]**: what sets the manager byte +0x21 that gates the frame, and whether the DN2 and ST walkers do the same.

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

- **12.5:** hook the shared write on each device and change the value only for layers 2 and 3, on the steps the mask rests. The hook has to know which track is shown, which is checked on DT2 only.
- **12.10:** call the firmware's own setters (section 3), which keep the note records right, rather than writing the arrays. To be undoable, a bake must fill the clipboard as `FUN_40057ff0` does without calling it, because that call clears the track. Find what marks the project as changed first.
