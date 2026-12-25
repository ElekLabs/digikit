# Euclid FREEZE TRACK, the trig setters, and what marks a project as changed (DT2 1.17, DN2 1.12, ST 1.42)

Marks: **[V]** seen run on the emulator here (2026-12-18) or read twice independently, **[D]** read once from disassembly or decompilation, **[O]** open. Addresses are DT2 1.17 unless a device is named. Why it matters: plan 12.10 (a "bake" of mantra's mask into ordinary trigs) and any later module that sets or clears trigs of a track (random fill, recorder, copy); it settles [finding 205](205-trig-leds-and-trig-writes.md) section 3 and 4's open points.

## Result

- **Em's lead is right, with one correction [V on DT2, DN2 and ST].** The stock Euclid page has an EUC on/off knob (the fourth encoder, D). Turning it down with FUNC **not** held only clears the mode byte of the track: nothing else changes and the hand-placed trigs come back. Turning it down with **FUNC held** (mode on) runs a different path: the toast `FREEZE TRACK`, and the generated pattern is written into the track as ordinary trigs. The gesture is FUNC held + ENC D counter-clockwise on the Euclidean page, with EUC on.
- **It cannot bake our mask [D].** The freeze takes the track's Euclid map, not a list of steps. What it writes is "generated trig number i takes the data of step i", and it clears every other step. It is a whole-track operation with no argument but the track. The part we want is underneath it: the per-step setters (section 3), which take any `Track` object, a step and a flag, and need no view.
- **What marks the project as changed [V on DT2 and DN2].** Saving does not depend on any mark: `SAVE PROJECT` writes the live pattern data, and a trig made by a raw write of the flag word was saved and loaded back (section 5). The only reader of the "changed" byte is the `ANY CHANGES WILL BE LOST` prompt of LOAD PROJECT. That byte (a project-record field: DT2 `0x4099d5c6`, DN2 `0x405ce89a`, ST `0x40653442`) is set by `Project::setUnsaved(true)` from a listener of the value-change notice, so it is set by the firmware's setters and by nothing else; a raw write leaves it 0.
- **No undo [D].** The freeze does not touch the clipboard that UNDO CLEAR reads, and the setters have no undo.
- **Safe while playing, with a caveat [V, D].** It ran on DT2, DN2 and ST while the transport played with no fault. The setters take no lock and no interrupt mask, and the tick interrupt reads the same arrays; a torn step is possible and not measured [O].
- **Recommendation for a service:** call the firmware's per-step setters from the UI task, one step at a time, not write the flags (section 6).

## 1. The gesture and where it is handled

| | DT2 1.17 | DN2 1.12 | ST 1.42 | Mark |
| --- | --- | --- | --- | --- |
| Open the Euclid page | FUNC+AMP | FUNC+AMP | TRIG pressed twice (page "Euclidean (2/2)") | **[V]** |
| Handler (`ParametersSeqNoteView::vfunc_17`) | `0x4007375a` | `0x4006de78` | `0x400415d0` | **[V]** probe hit |
| Mode getter (`track data + n`, byte) | `FUN_40055154`, +0x498 | `FUN_4005005e`, +0x498 | `FUN_40028d22`, +0x3d1 | **[D]** |
| Mode setter (a notice, `TrackSettingsChangedInfo`) | `0x40055184` | `0x4005008e` | `0x40028d52` | **[D]** |
| Freeze | `FUN_4005a470` | `FUN_40054ed8` | `FUN_4002b2f2` | **[V]** probe hit |
| Key-down test of FUNC | `FUN_4011e150(0x11)` | `FUN_4011fac4(0x11)` | `FUN_40102f40(1)` | **[D]** logical key ids; wire codes FUNC 17, 17, 18 |

The handler runs when the view's page slot (+0x88) answers 3. The conditions, in order **[D]**: the encoder accelerator returns a non-zero delta (`FUN_40111cda`, DN2 `FUN_4011364e`, ST `FUN_400f6a96`); the event's field +0xc is 4, which is encoder D (a turn of encoder A on the same page did not freeze **[V]**, DT2 and ST); the mode byte is greater than 0; the delta is negative; FUNC is down. Then: the toast `FREEZE TRACK` (string `0x4023e39a`), the freeze, the mode set to 0, an invalidate of the view, return 1. Any other case falls to the stock page handler (`FUN_4006cb14`), which turns EUC off without the freeze.

The track it works on is the selected track of the sequencer's current pattern: `FUN_40042920(project)` (DN2 `FUN_4003efde`, ST `FUN_40019036`). That is a `Track` value object, not a view.

**Emulator inputs (not a firmware fact):** the encoder accelerator's first event returns 0 (a throttle counter), so one panel turn of 30 detents is swallowed and a second one acts. The tests send the turn twice with FUNC held. Without FUNC the same two turns cleared only the mode byte: 1 byte changed in the 0x30000 bytes of the pattern block, DT2 and DN2 **[V]**.

## 2. What the freeze writes

The Euclid fields of a track record (DT2 and DN2): mode +0x498 (u8), pulses +0x499 (u16), rotations +0x49d.., the map +0x4a4 (128 x s16, low byte at +0x4a5 + 2*step, 0xff = no trig). `FUN_400576b8` fills the map: the i-th generated trig gets the running index i **[D]**. On ST the map is a byte array at +0x3d8 (64 steps) **[D]**.

`FUN_4005a470` loops the **whole track length** (`FUN_40054a6c`: the s16 at +0x48c, up to 128; ST +0x3c9, 64), from the last step down to step 0, one step at a time, with `d` the step and `s = map[d]`. Sources have `s <= d`, so going down never overwrites a source before it is read **[D]**.

- `s < 0` (no generated trig): trig bit off (`FUN_40059988(t, d, 0)`), the step's note list freed (`FUN_40054cac`), flag bits reset (`FUN_4005937c`), **all locks of the step cleared** (`FUN_40054b5c`), a change notice. A hand-placed trig, its note record and its locks are gone **[D]**; the trig bit and the locks seen gone on DT2 and DN2 **[V]**.
- `s >= 0`: the freeze reads step `s`: its note list, the flag bits 0x80/0x100/0x200/0x400 with their override bits 0x800/0x1000/0x2000/0x4000, the bits 4, 8 and 0x20, two per-step byte arrays (+0x280 and, only in a mode the code names with `FUN_40042772(...) == 1`, +0x400), and the 0x47 lock values (`FUN_40053c4e` and `FUN_40053c7a` per parameter). It clears step `d` as above, sets the trig (`FUN_40059988(t, d, 1)`), writes the copied flags, the lock values (`FUN_40054ad4`) and the note list (a lone default record `ff ff ff 00` when the source had none), and notifies **[D]**.
- A final track notice (slot +0x10 with 0 = the whole track), then the mode byte to 0 **[D]**.

Seen (DT2 and DN2 with the same flags; ST in the next lines): hand trigs on steps 0, 1, 4, 8 (flag words 0x381, 0x391, 0x381, 0x381); the Euclid case set up with three guest writes (mode 1, pulses 4, the map for 4 pulses over 16 steps: 0, 4, 8, 12 take the sources 0 to 3; **the only guest writes of the case**, because the panel's encoder edits of the Euclid page did not reach the pattern data in this emulator state, see section 7). After the gesture: steps 0, 4, 8 and 12 hold 0x781 (trig, the 0x80, 0x100 and 0x200 bits, **and 0x400, which a hand-placed trig does not carry** [O: meaning]), step 1 went 0x391 -> 0x390 (trig off), mode 1 -> 0 **[V]**. On ST (track 12, which started with trigs on steps 2, 6, 10, ...): steps 0, 4, 8, 12 became 0x781, step 1 0x391 -> 0x390 and the default pattern's other trigs went (0x281 -> 0x280); the map poke was a byte array (0, 1, 2, 3 at steps 0, 4, 8, 12) **[V]**; a mute-setter probe hit 4 times, once per generated step with the flag 0, so it did nothing (`FUN_40059a00(t, s, 0)` is a no-op) **[V]**. The track record changed in 6 byte ranges, the note and lock areas in about 60 more (DT2: ranges at pattern +0x6a9f and up, +0x12a54, +0x13a68, +0x17a50; DN2 ranges at +0x6a56, +0x12a52, +0x17a53) **[V]**. Every writer PC was in the firmware's setters and the note-pool and lock functions (`0x400598f4`, `0x400593b2..0x4005940c`, `0x40039248..0x40039418`) **[V]**.

Hand-placed trigs that the Euclid pattern does not include are **removed, with their notes and locks**; the Euclid pattern covers the whole track length, not one page **[D, V on the flags]**.

## 3. The per-step setters

All take a `Track` value object (not a view) and a step. A step at or past the track length is ignored; a track whose data pointer is null is ignored; the step is clamped to 0..127 **[D]**. All return void.

| Operation | DT2 | DN2 | ST | Mark |
| --- | --- | --- | --- | --- |
| **Set or clear the trig bit** `(Track*, step, on)`, then the four override bits cleared | `FUN_40059988` | `FUN_40054850` | `FUN_40029f32` | **[V]** probe: 16 hits for 16 steps in the freeze (DT2, DN2) |
| **Flag word write** `(Track*, step, mask, value)`, all side effects | `FUN_400597c8` | `FUN_40054690` | `FUN_40029db4` | **[D]** |
| **Mute a trig** `(Track*, step, 1)`: trig bit on, 0x80/0x100/0x200/0x400 off, the four override bits on | `FUN_40059a00` | `FUN_400548c8` | `FUN_40029faa` | **[D]** |
| Clear `(Track*, step, keepLocksFlag)` (flag 0: `FUN_40059988(.., 0)`; the grid calls it with 0 after clearing the locks) | `FUN_40059ac0` | `FUN_4005583a` | `FUN_4002a06a` | **[D]** |
| Clear the locks of a step | `FUN_40054b5c` | `FUN_4004f986` | not paired | **[D]** |
| Free the note list of a step | `FUN_40054cac` | `FUN_4004fad6` | not paired | **[D]** |

Two operations are separate, as the plan needs:

- **Set on an empty step.** `FUN_400597c8(t, s, 1, 1)` sets bit 0 of the u16 at `2 * s`; if the old bit 0 was 0 it then runs the new-step initialiser (`FUN_40059610(t, s, 0)`): one empty note record (`ff ff ff 00`) goes into the pool through `NotePoolStepChangedInfo`, the flag bits 0x80/0x100/0x200/0x400 and bit 2 are copied from the track's defaults (`FUN_40054294` and its neighbours at +0x482), arrays at +0x280..+0x400 reset to 0xff, and bit 1 and bits 10 to 14 cleared. A trig placed on the panel read 0x381 on DT2 and DN2 **[V]**. No note, velocity, length or condition is written: the trig takes the track's defaults (the note at +0x485 of the record, the port value `cf.sequencer.value.track_note_offset`) **[D]**.
- **Clear.** When the bit goes 1 -> 0, `FUN_400597c8` frees the note list (the pool is shared: 6-byte cells, a free bitmap, list heads at `(0x6000 + track*0x80 + step)` s16, links at `0x6800 + cell` s16, `FUN_400391a4`), resets the flag bits (`FUN_4005937c`) and clears every lock of the step (`FUN_40040962`: a lock row is freed when all its steps are empty; 80 rows of 0x102 bytes, byte 0 the parameter or 0xff, byte 1 the track, then 0x81 s16 values) **[D]**. A cleared step keeps nothing.

**Which pattern and track.** The setters work on any `Track` object. The Track objects live in the project: pattern `n` at `Project + 0x43d0 + n * 0x954`, track `t` at `+ 0x70 + t * 0x84` (`FUN_4003f304(pattern, t)`; the project pointer is the singleton at `0x44f370a0` DT2, `0x446488d0` DN2, `0x444e23f4` ST) **[V on DT2, pattern 0; the DN2 and ST layouts are in section 10]**. On DT2 pattern 0's track `t` has its data pointer (+0x10) at the live pattern block `0x41776cb8 + t * 0x6a5`, the same memory the tick reads (`cf.sequencer.value.pattern_ptr`), so the setters write the playing data **[V]**. The Track object also holds the note-pool object (+0x30), the lock object (+0x2c) and its own index (+0x3c) **[V]**. Every one of the 128 patterns has its own data block in the project (DT2: pattern `n` at `0x41776cb8 + n * 0x1db8c`, each Track object's data pointer into it, read for `n` = 0, 1, 2, 5, 127) **[V on DT2]**, so the setters can address a pattern that is not playing; the data pointer against the tick's record after boot, after a pattern change and around a queued switch is section 10 **[C]**.

**Failure.** None is reported. Step out of range, a null data pointer and a pool that cannot grow all end in a silent return or an unchecked allocation **[D]**; a service must check length and the pointer itself (the length is the s16 at +0x48c, ST +0x3c9, of the track record).

**Many steps as one edit: no.** Each call brackets its own change (the track and note-pool objects get "suppress notices" 1,1 then 0,0 around it, `vfunc +0x3c`), then notifies the note pool and the track (with the step) **[D]**. There is no way to suspend the notices for a batch: each call resets them. The freeze itself makes 16 calls for 16 steps **[V]** and one final whole-track notice. A track of 128 steps costs 128 calls; the freeze wrote about 25,000 bytes (DT2, DN2 about 1,000 in the pattern block) for 16 steps.

**What needs a view and what does not.** None of the setters or the freeze needs a view; the handler `vfunc_17` does (it only decides). The panel's own trig toggle (`PatternGridView::vfunc_2`, `0x40071676`) calls `FUN_40059988(Track, step, 1)` and then updates the view, so the view part is only the redraw (`FUN_4011b15e`) and the "edited step" state (`FUN_4005abc0`) **[D]**.

## 4. Undo

None **[D]**. `FUN_4005a470` calls no clipboard function; `FUN_40057ff0` (the clear-track path that fills the one-slot clipboard of finding 205 section 4) is not in its callees. A freeze, a setter or a bake is not undoable by the panel; UNDO CLEAR still holds an earlier clear.

## 5. What marks a change, and the save **[V on DT2 and DN2]**

Run on both (stock firmware, one project, saved with `FUNC+SETTINGS` and loaded with LOAD PROJECT):

| Step | Flag words of the 16 steps (track 1) | Changed byte |
| --- | --- | --- |
| boot | none | 0 |
| hand trigs by the panel (RECORD + TRIG keys) | 0x381 on steps 0, 4, 8; 0x391 on 1 | 1 |
| freeze | 0x781 on 0, 4, 8, 12; step 1 0x390 | 1 |
| a panel trig on step 2 (setter) | 0x381 | 1 |
| a **raw** write of the flag word of step 3 (guest write, no setter) | 0x381 | unchanged |
| SAVE (slot list, name, YES) | the same | 0 |
| guest writes that wreck the data (step 0 off, step 5 on) | | 0 |
| LOAD PROJECT | **the saved state: 0x781 on 0, 4, 8, 12; step 2 0x381; step 3 0x381; the wreck gone** | 0 |
| a panel trig on step 6, project clean | 0x381 | **0 -> 1** |
| SAVE | | 0 |
| a second freeze (FUNC, ENC D) | trigs as above | **0 -> 1** |

On Syntakt (track 12 selected, the same steps and keys, `FUNC+SETTINGS` and LOAD PROJECT) the rows came out the same: freeze 0x781 on 0, 4, 8, 12 and step 1 trig off, the generated steps replacing the default pattern's trigs (0x281 -> 0x280), the raw trig and the panel trig saved and loaded back, the wreck gone, the byte 0 -> 1 at the panel trig and the second freeze, 1 -> 0 at the save **[V]**. The Syntakt's byte stood at 1 from the start (the DT2 and DN2 byte stood at 0 until the first trig).

- **The save reads the live data [V].** The raw trig of step 3 came back after the load, so a write that bypassed every setter is saved. (Whether a reader of the mirror objects runs first is not known [O]; the result is the same.)
- **The changed byte is only a prompt guard [D, V].** Its readers: `FUN_400424fc`, used by the load confirmation (`ANY CHANGES WILL BE LOST. PROCEED WITH LOADING?`, window built at `0x400a3f7c`) and the save prompt for the active project. Its writers: `FUN_400c11fc`, called from `Project::setUnsaved` (`FUN_40042522`; DN2 `0x4003ebe2`, ST `0x40018c84`), which the load and save paths call with 0 and the value-change listener `0x40063d8c` (DN2 `0x4005e0fe`, ST `0x4003302a`) calls with 1. A write watch on the byte saw one write by `FUN_400c102c` for a panel trig; a probe on `FUN_40042522` saw 11 calls with 1 from the listener in a short session **[V]**.
- **What drives the listener.** The setter ends with a notice to the note pool and to the track (`Value::notify`, `AbstractValue::vfunc_4`): it runs the signal in the UI task at once, and queues it to the UI task from any other task (it compares the current task with the UI task `0x40966ee8`); the track's `ValueWithMirror` also queues `Track::updateMirror` to the BgWorker, which converts the step (or the whole track, for the final notice) for the saved form **[D]**. A raw write does neither.
- So a bake that bypasses the setters is saved, but the project is not flagged, a later LOAD PROJECT would drop it without the prompt, and nothing reconciles the note pool and the locks of the steps it touched.

## 6. Which task, which locks, and calling it from a service

- **Task [V, D].** The handler is a view handler: the UI task (TCB DT2 `0x40966ee8`, DN2 `0x4059e1c0`, ST `0x405d4a28`, IPL 0; finding 205 section 5c). The setters take no mutex and no interrupt mask (no write of SR in `FUN_400597c8`, `FUN_40059988`, `FUN_40059610`, `FUN_40059ac0`, `FUN_40054cac`, `FUN_4005937c`, `FUN_40054b5c`, `FUN_400391a4`, `FUN_40040962`, `FUN_4005a470`; the callees below them were not all read) **[D]**. The note pool grows through a `std::vector` and the notices use the heap and the BgWorker queue: call them from the UI task, never from the tick interrupt.
- **While playing [V, D].** The freeze ran on DT2, DN2 and ST with the transport playing (16 setter calls, trigs changed under the playhead). The tick interrupt reads the flag word, the note list and the lock count of a step without a lock; a step in the middle of a change can be read half done. No fault, no torn step seen; not measured [O]. A bake should wait for a point where the tick does not read that step (the bar line or a stopped transport, as plan 12.10 says).
- **What a service calls.** The per-step setters of section 3 through anchors resolved by hash (DT2 and DN2 strict hashes are equal for `FUN_40059988` / `FUN_40054850`, `FUN_400597c8` / `FUN_40054690`, `FUN_40059a00` / `FUN_400548c8`, `FUN_40059ac0` / `FUN_4005583a`, `FUN_40054b5c` / `FUN_4004f986`, `FUN_40054cac` / `FUN_4004fad6`; ST names in section 3 are from the freeze's callees and are not paired by hash [O]). The calling convention is the firmware's C ABI (arguments on the stack, `Track*` first). The `Track*` is `FUN_4003f304(pattern, t)` or `pattern + 0x70 + t * 0x84` from the project singleton; `FUN_40042920(project)` gives the selected one.
- **Compared with writing the flags ourselves.** A raw write saves (section 5) but leaves the note pool, the locks and the override bits of the step as they were, sets no changed byte, queues no mirror update and gives the UI no notice. The setters do all of it and cost one call (with two notices) per step. **Recommendation: the setters.** For a 'set' use `FUN_40059988(t, s, 1)`; for a 'clear' `FUN_40059988(t, s, 0)` (it frees the note list, resets the flags and clears the locks through `FUN_400597c8`).
- **The freeze (`FUN_4005a470`) is not reusable** for our own mask: its only input is the Euclid map of the selected track.

## 7. What to do with the rested steps (facts, Em decides)

The firmware has two states, both set by the setters above:

1. **Cleared** (trig bit off): the step has no note record, no override bits and no locks (the freeze, the panel's trig toggle and `FUN_40059988(.., 0)` all do this).
2. **Muted** (`FUN_40059a00(t, s, 1)`, ST `FUN_40029faa`): the trig bit stays on, the step's own trig-on bit 0x80 and its three siblings are 0 with the override bits 0x800/0x1000/0x2000/0x4000 set. The step does not sound, the grid shows it as a muted trig (LED value 0x41, DT2 and DN2; finding 205 section 1), and the note, locks and conditions stay. Stock uses this for a "mute" of a trig; a later set of the trig bit (`FUN_40059988(.., 1)`) clears the override bits again.

The stock freeze clears the steps that are not generated, locks included.

## 8. Open

- **[O]** The panel's own encoder edits of the Euclid page (PL1, EUC by turning, rotations) did not change the pattern block in this emulator state, even after the first-event throttle; the case was set up with three guest writes (section 2). Whether that is the throttle's second event, a state of the emulated panel, or something the page needs is not found. The FUNC gesture itself ran through the firmware's handler (probes on the handler, the freeze and the setters) and is the stock path.
- **[C]** The Track object layouts of DN2 and ST, the data pointer against the tick's record after boot, after a pattern change and around a queued switch are no longer open: read and run in section 10. **[O]** remains only: a refusal met on the device (no run hit the `E_BUSY` guard).
- **[O]** What a trig with no note record (a raw flag write) plays; what the pool does when it is full; the meaning of the 0x400 bit that frozen trigs carry; whether a tick can read a step half changed.
- **[O]** Syntakt 1.42, emulator, 2026-12-20 (mantra's Freeze device test): the first press of the panel's TRIG 12 after boot places no trig in grid recording; every later press of it does (it toggles), and the first presses of TRIG 1 to 11, 13 and 16 place at once. Seen in four runs by reading the pattern's flag words of all 12 tracks after each tap: TRIG 12 pressed first (with RECORD on, or with it off and then on) left every word unchanged for 3 s; the same key pressed again placed (`t11 s11: 0x10 -> 0x391`) and then toggled. The key map is right (`TRIG12 = 35`, wire code 12, `devices/syntakt.toml`), the pattern is 16 steps and the step lies on the first page. **Cause found [D], 2026-12-22 (read in the code, not re-run on a device):** the engine's auto-NO (`auto_no`, which a card load asks for by default) pressed panel code 12 at ready and held it for 2,000,000 instructions. Code 12 is NO on DT2 and DN2 and TRIG 12 on the Syntakt (NO is code 28, `devices/syntakt-leds.toml`). So every Syntakt session with auto-NO selected track 12 (which is why the Syntakt started on TRK 12 in the emulator, here and in the track-12 runs above and in finding 212) and held TRIG 12 for that window; a test press of TRIG 12 in it changed no bit (`Runtime::button` returns early when the key mask does not change), so the first press was lost. **Fix:** the engine takes NO's code from the device's key table (`PanelProfile::no_button`, the `NO` row of `devices/<stem>-leds.toml`; a device without one fails when auto-NO is asked for). After it a Syntakt session with auto-NO starts on the track the firmware starts on, with NO pressed, and the workaround for the first TRIG 12 press is no longer needed; the DT2 and DN2 first presses of TRIG 12 were not probed (their code 12 is NO and stays). The test places TRIG 1 to 11 on every device (steps 9 and 10 are past 8, so the mask rule is checked there), and not TRIG 12.
- **[O]** Syntakt: the setters' hash pairs with DT2 are not stated (the ST names in section 3 come from the freeze's callees; only `FUN_4002a06a` pairs by hash).

## 9. What one setter call costs in the UI task (DT2 1.17 and DN2 1.12, emulator, 2026-12-18) **[V]**

Method: a throwaway stub in free RAM, entered once from the entry of `PatternGridView::vfunc_18` (UI task) on a flag, called the setter in a loop on track 0 of pattern 0 with the track length set to 128, interrupts masked (so the tick does not add), and read the guest instruction count between two probes. 132 M instructions per emulated second (docs/CONTROL.md), so 132,000 per emulated ms; a UI pass is about 33 ms. The notices run inside the call, so they are in the count; the BgWorker work is not (it runs in the other task) and is counted separately.

| Call (per step, steps with a trig where one is cleared or muted) | DT2 instructions | DT2 emulated ms | DN2 instructions | DN2 emulated ms |
| --- | --- | --- | --- | --- |
| set (`(t, s, 1)`, empty step) | 142,000 | 1.07 | 120,000 | 0.91 |
| clear (`(t, s, 0)`) | 246,000 at 1 step, 392,000 over 128 | 1.9 to 3.0 | 128,000 | 0.97 |
| mute (`FUN_40059a00(t, s, 1)`) | 208,000 | 1.57 | 208,000 | 1.57 |
| clear of an empty step | 392,000 over 128 | 3.0 | 127,000 | 0.96 |
| 16 steps in one go: set / clear / mute | 2.33 M / 4.21 M / 3.33 M | 17.6 / 31.9 / 25.2 | 1.92 M / 2.04 M / 3.33 M | 14.5 / 15.4 / 25.2 |
| 128 steps in one go: set / clear / mute | 21.9 M / 50.2 M / 26.6 M | 166 / 380 / 201 | 15.4 M / 16.3 M / 26.5 M | 117 / 123 / 201 |

- A call costs about 1 to 3 emulated ms (0.5 to 2 ms on the chip at 1 to 1.5 cycles per instruction at 264 MHz, an estimate), most of it in the notices' listeners. **128 steps hold the UI task for 5 to 12 passes; 16 steps for about one pass.** A clear of a step that has no trig costs as much as a clear of one that has (the setter does not test first); the DT2 clear grows with the number of steps in the call (locks and note pool scans).
- BgWorker: each setter call queues 5 `Track::updateMirror` jobs (DT2 `0x40056572`), a mute call 9; 128 sets queued 640 and ran them within 1.5 emulated seconds, no loss seen.
- The locks were not in these runs (a step with locks costs more in the clear: section 3).

## 10. The service call, the Track object and what the tick can see half done (2026-12-18)

The sequencer service calls the setters (`dk_sequencer_edit_trigs`, plan 12.10; `ports/fw/pattern.toml`, `services/sequencer/dks/src/firmware/pattern/trigs.rs`).

**The Track object [V on DT2 and DN2, D on ST].** The call gets it from the project singleton (`cf.project.fn.singleton`), the selected pattern (`cf.pattern.fn.current_pattern`: the project plus the selected index clamped to 0..127 times the pattern stride, plus the offset of the first) and the track of that (`cf.pattern.fn.pattern_track`): DT2 pattern `+0x43d0 + n * 0x954`, track `+0x70 + t * 0x84`; DN2 `+0x4414 + n * 0x954`, same track rule; ST `+0x3394 + n * 0x680`, track `(t + 1) * 0x70`. All three accessors resolve by hash on DT2 1.17, DN2 1.12 and 1.11, and ST 1.42 (`patchkit port verify`: 0 differ). The ST setters were read from the bytes: `FUN_40029f32` (trig bit), `FUN_40029faa` (mute), `FUN_4002a06a` (clear) have the same bodies as the DT2 ones with the track-length function at `FUN_40027f3a` (+0x3c9); their hashes differ from the DT2 ones only through that call's address, so each has its own rule. The Track's data pointer is the word at +0x10 (`Value<track_t>::vfunc_10`, `move.l (0x10,A0),D0`, the same on DT2, DN2 and ST).
**The data pointer against the record the tick reads [V on DT2 and DN2].** An edit resolves the Track object once, compares its data pointer with the record the tick reads for the track (`pattern_in_use`: the previous pattern while the track's flag byte is positive, else the live one) before its first setter call, and passes that same object to every call. It refuses with `E_BUSY` and nothing changed when they differ, and an edit that begins in one pattern ends there, whatever the user selects during the 0.4 to 0.8 s it can take (host test over a fake whose selected pattern changes mid-edit). Device test `sequencer-trig-edit.device.test.ts`, third case: after boot an edit lands in the record the tick reads and in no other, and after a pattern change on the panel (PTN, a trig key, while playing) it lands in the new block with the old one unchanged (DT2). **The refusal itself was not driven on the emulator**: the fixture serves a request only while the transport plays, the tick rewrites the previous pointer and the track's flag byte at every step (a forged previous pointer and flag were gone before the edit ran), and after a switch the selected pattern and the live record agree. The comparison is a function with a unit test (`pattern_trigs::same_record`) and the verb's refusal over a fake is another (`not_writable`) **[O: the refusal has not been seen on the firmware]**.

**Two lengths, and a set on a muted trig [D, from the setter bytes on DT2 1.17, DN2 1.12 and ST 1.42].** The setters (`0x400597c8`, `0x40054690`, `0x40029db4`) clamp the step to 0..127 (ST 0..63) and return when the step is not below their length function (`FUN_40054a6c`, DN2 `FUN_4004f896`, ST `FUN_40027f3a`; a signed compare). That function is the wrap rule without the step list: 16 when the track has no data; else, when the pattern object's mode byte (+0x19) is 0, the pattern's length (s16 at +0x14 of its data), else the track record's own length word (+0x48c, ST +0x3c9) **[D, read on all three; the same shape]**. The service's length is the wrap rule with the step list first, so a step list longer than the setters' length would put steps in the pass that the setters skip with a result of 0. The edit refuses (`E_RANGE`, nothing changed) a step at or past the smaller of the two. **[C]** a first reading took the record's +0x48c as the setters' length in every mode; in mode 0 it is the pattern's, and a device run (DT2, 128 steps with the pattern length raised to 128) showed it. A set on a trig whose bit 0 is on already (a muted trig is one) runs none of the clear path (the note list, the flag bits and the locks are freed only when bit 0 ends 0) and not the new-step initialiser (it runs only when bit 0 was 0), then `FUN_40059988` clears the four override bits: the set unmutes and keeps the note record and the locks, the same bodies on all three devices. The own bit 0x80 stays off and 0x100 and 0x200 go on (the setter turns them on when 0x80 is off), so the flag word of an unmuted trig is 0x301 where a panel trig reads 0x381 **[O: whether that sounds as before the mute was not heard]**.
**What a 128-bit integer does here [V].** A first version kept the sets as `u128`; on the ColdFire build a call that moved one returned to a wild address (`UnsupportedGuestPc(0x2f2f0008)`), also in a read-only call. The sets are 16 bytes (`StepSet`).
**A call from `dk_ui_tick` is not the module's [V].** The runtime runs a UI timer's function with no source: the sequencer refuses `dk_sequencer_edit_trigs` from it with `E_CONTEXT` (the rule of every call that names a handle). A pass callback and a key action run as the module.

**What the tick can see half done [D, from the DT2 decompiled setters and builder; not measured].** The tick (vector 121, `0x400d6982`) reads a step's flag word once at the top and tests bit 0; with no trig it returns. It only reads the pattern. The UI task is interrupted between instructions; a flag-word write is one instruction, so the tick sees the state after some prefix of the setter's writes (ColdFire interrupts are precise; a word at an odd address, as the odd record sizes give, is one instruction too).
- **Clear** (`0x400597c8` with bit 0 going to 0): the trig bit goes first. After that the tick returns at the first test; the note list, the flag bits, the locks are freed later and are never read. Nothing is half done.
- **Set**: the trig bit and a bit of the 0x80/0x100/0x200 group go on first; the note list is made and the per-step values (`+0x100`, `+0x180`, `+0x200`, `+0x280..+0x400`) are reset after. The step before the call holds the values a clear or a fresh pattern leaves (defaults 0x0e, 0x0c, 0x40, 0xff, no note list). A tick in between plays the trig with the track's defaults and no note record (the builder takes the note from the track record when the list head is negative), which is what the finished trig plays. At worst one tick plays the new trig with the flag bits of the defaults one bit group early.
- **Mute** (`0x40059a00`): trig on, then 0x80 off, 0x800 on, 0x100 off, 0x1000 on, and so on. While an override bit is off the builder takes the bit from the track's default (`record +0x482`), so every state between plays as the unmuted trig did, or as the muted one; the audible change is at most one tick late. The step a mask rests never reaches the builder.
- **Rule chosen:** none that holds interrupts off. The order of the firmware's own writes is already safe for the tick; the service only edits through the setters, from the UI task, one step at a time. **What remains [O]:** (1) a trig of the edited step in the tick that falls in the call may sound as before or after the edit, once; (2) the setters notify through the BgWorker, which writes the saved form later, so a project saved within a fraction of a second after a big edit holds the steps converted so far (the queue ran within 1.5 emulated s for 128 steps, section 9); (3) the builder's note-pool walk for a step with a list was not read against the free of a list on a step whose bit is being cleared: it returns before the walk, but the order of the bit and the free in `0x400597c8` is only read once; (4) not heard on hardware.

## 11. Cost by step count through the service, with the transport playing (emulator, 2026-12-18) [V]

A guest counter around the call (`dk_debug_span_clock`, 132 MHz), in the pass callback of the fixture `test/sequencer-trig-edit`, so the tick interrupt and the other tasks are in the time: set / mute / clear, ms. Steps that carry no lock.

| Steps | DT2 1.17 | DN2 1.12 | ST 1.42 |
| --- | --- | --- | --- |
| 1 | 2.3 / 3.4 / 4.1 | 2.6 / 4.0 / 2.7 | 0.64 / 0.71 / 0.72 |
| 16 | 36 / 51 / 66 | 34 / 58 / 37 | 4.5 / 7.3 / 7.9 |
| 128 (ST: 64) | 336 / 406 / 779 | 269 / 463 / 289 | 17 / 29 / 33 |

- With the transport playing a step costs more than the figures of section 9 (the interrupt and the sequencer's other tasks share the time); the ST is about ten times cheaper. **The numbers to quote:** with the transport playing, 128 steps hold the UI task for about 0.3 s (sets), 0.45 s (mutes) and up to 0.8 s (128 clears on DT2; DN2 0.29 s); the section 9 figures are for a stopped transport.
- 128 mutes: every flag word of the 128 steps read back as muted and the service's read agreed (DT2, DN2; ST 64 steps), no fault. The saved form (the BgWorker's mirror update, about nine jobs a mute) was not compared after the big edit **[O]**; section 5's save and load was proven for a three-step edit.
- A mute and a clear on steps that carry locks, and the lock cost, were **not measured** here: the locks of a step need a panel hold and turn that the test does not drive **[O]**.
