# DT2 sequencer step path: builders, step indirection, p-locks and reset points (DT2 1.17)

Marks: **[V]** verified against image bytes by a second agent on that device, **[D]** read once, **[O]** open or not
checked, **[C]** corrects an earlier claim. The items marked **[V]** were checked against the DT2 1.17 image bytes by a second agent; the rest is **[D]** or **[O]**. Method: static reading with the firmware-query tools,
then emulator checks on DT2 1.17 with the control daemon (memory read/write and code patches at function entries used as
stand-in hooks), zero-DSP mode, so nothing was heard; "emitted" means seen in the event queue. Purpose: groundwork for a
card-loaded sequencer service (OP-XY-style step components as its first use). Earlier notes: [finding 19](19-sequencer-and-leds.md)
(DT2 1.16 addresses), finding 147 (transport state), [finding 155](155-key-event-path-module-views-and-naming-screen.md) (key path).
DN2 and Syntakt are covered in sections 9 and 13.

## 1. Tick and handler

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Vector 121 ISR (per-tick sequencer work, INTC level 2) | 0x400d7b92 (installer FUN_400d77ce writes 0x400d7b92 at slot 0x400001e4, ICR 2) | **[V]** |
| Vector 108 handler (level 5), forces the vector 121 ISR | 0x400d5bb4 (installed by FUN_400d77ce at slot 0x400001b0, ICR 5) | **[V]** |
| Direct callers of the ISR | none (interrupt entry) | **[D]** |
| One tick | 900000 event-time units | **[D]** |
| Exact PPQN | not derived | **[O]** |

## 2. Pattern and track records

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Live pattern pointer | 0x4316501c | **[D]** |
| Kit pointer | 0x43165028 | **[D]** |
| Track records | 16, 0x6a5 bytes each, from pattern+0, 128 steps | **[D]** |
| Per-step flag word | u16 at +2s: bit 0 trig, bit 2 mute-like, bit 4 swing/nudge, bits 7-14 lock overrides | **[D]** |
| Flag bits 3, 5, 6, 15 | not seen | **[O]** |
| Per-step bytes | +0x100+s, +0x180+s, +0x200+s | **[D]** |
| Condition evaluator arguments | +0x280+s, +0x300+s, +0x380+s (+0x380 also probability, -1 none) | **[D]** |
| Sound-lock index | +0x400+s (-1 none) | **[D]** |
| Track header defaults | +0x480..+0x498: velocity +0x480, length +0x481, note +0x485 | **[D]** |
| Track length, scale, probability default | +0x48c (u16), +0x48f, +0x490 | **[D]** |
| Pattern header | +0x1db70..+0x1db88: length +0x1db74, swing +0x1db78, mode +0x1db79, scale +0x1db7a | **[D]** |
| Per-step note records | 6 bytes each at pattern+0x6a50+6*idx | **[D]** |

## 3. Trig builders

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Audio-track builder (event type 1) | FUN_400d6982 | **[D]** |
| MIDI-track builder (event type 3; note data in a sub-object from pools 0x44e3666c / 0x44e34e68) | FUN_400d6e88 | **[D]** |
| Choice point in the ISR | near 0x400d81f0, by bit (1<<track) of the u16 at kit+0x552e | **[D]** |
| Writer of that bit | FUN_400368b0(kit, slot, track, kind); kind 5 sets it | **[D]** |
| Mirror to DSP shared memory 0x800047c0 | FUN_4002da56 | **[D]** |
| UI text "NO FILTERS ON MIDI TRACKS" | FUN_40060d2c (getter FUN_4003618c) | **[D]** |
| Task-context caller of the builders | FUN_400d7244 | **[D]** |
| Condition evaluator | FUN_401385e4(track, step, cond, cond2, prob, flag) | **[D]** |
| Per-track pass counter | 0x44e6669c | **[D]** |
| Probability test / PRNG state | FUN_4013859c / 0x402b67cc | **[D]** |
| Event alloc (does not mask IPL) | FUN_4013a806 | **[D]** |
| Schedule (event, absolute time; masks IPL 7 around list work) | FUN_4013a98c | **[D]** |
| Alternate schedule | FUN_4013a8d2 | **[D]** |
| Return address of the sequencer's post-builder schedule call | 0x400d82fe | **[D]** |
| Queue drain | vector_191_handler and FUN_40139b54 | **[D]** |

### Task-context callers of the builder (execution contexts)

FUN_400d7244 (callers: 11 sites in 8 functions) calls FUN_400d6982 at 0x400d73b4 and FUN_400d6e88 at 0x400d73fc **[V]**. It changes no SR **[V]**, and neither does FUN_400d756e, its caller **[D]**. The ISR calls the same builders at 0x400d8200 (FUN_400d6982) and 0x400d821a (FUN_400d6e88) **[V]**. Callers by task:

| Caller chain | Task (priority) | Mark |
| --- | --- | --- |
| Views (MainScreenView::vfunc_2 0x400649c4, PatternGridView::vfunc_2 0x40070c00, TransportView::vfunc_2 via FUN_400d7466) | UI task (6) | **[D]** |
| MIDI realtime switch (switchD_4011ece4 case 0xc) to FUN_400d7466 to 0x400d7564 | MIDI input task (7) | **[D]** |
| `console_task_entry` FUN_400caff0 to FUN_400d7712 (0x400d7796) to FUN_400d756e (0x400d75c0) to FUN_400d7244 | console task (2) | **[D]** static edges; the command that takes this path (pattern play, `#PLAY_PATTERN`) is **[O]** |
| FUN_400d7712 also from Brain::ctor_dtor 0x400312a0, FUN_400471ac, FUN_400f782e and others | task not traced | **[O]** |

The reload and unload job runs from the UI task's passes (`reload::poll`, task 6). A p2 console task preempted inside the builder (and so inside a relay callback) by the UI task is not parked, and the relay's `entered[]` is not counted, so a reload could free the image under it. The p7 MIDI task cannot be preempted by the UI task, so it finishes a callback before a reload runs. **[D]** by the priority rule (finding 184 §1). The builder is therefore not reached from the interrupt alone: an `interrupt` relay at the builder's entry would be incomplete **[C]**. Resolved by relaying the ISR's call of the builder instead of its entry (next subsection; site-relay plan §3.7).

### The ISR call site (relay site, G2)

The vector 121 ISR (0x400d7b92) calls the audio builder once per audio track in its 16-track loop (0x400d8148 to 0x400d8330), and no other path reaches that call, so a relay at the call sees only interrupt callers.

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| The call (`cf.sequencer.site.isr_build_trig_call`, 6 bytes displaced) | 0x400d8200 `jsr (d16,pc)` FUN_400d6982, then 0x400d8204 `bra.b` 0x400d821e | **[V]** |
| MIDI tracks take the other call | 0x400d821a `jsr` FUN_400d6e88, not relayed | **[V]** |
| Pushes before the call, last first: track (the loop counter, d7), pattern (d0), kit (a1), step byte (d1), 0, d6, `pea (0x64,sp)` | words 0 to 6 at the site's sp, no return address on the stack (7 pushes) | **[V]** |
| After the call | 0x400d821e `lea (0x1c,sp),sp` drops the seven arguments, 0x400d8222 `tst.l d0; beq 0x400d8246`, 0x400d8296 `tst.l d0; beq 0x400d8300` skip the velocity scaling and the schedule for d0 = 0 | **[D]** |
| Tail recipe | `jsr 0x400d6982`, `jmp 0x400d821e`, resume 6 (builds `4EB9 400D6982 4EF9 400D821E`, 12 bytes; the `jmp` is the relocated `bra`) | **[D]** from the `patchkit` output on the image |

Does d0 = 0 (a `Consumed(NO_EVENT)`) drop the trig cleanly on the branch the ISR takes when the pattern pointers differ and (A3) is 0 (0x400d8252 to 0x400d8294)? **[D]**, read statically: yes.

- 0x400d8246 loads the live pattern pointer (0x43165024) and compares it with the other (0x4316501c). Equal pointers or (A3) nonzero go to 0x400d8296, which tests d0 and branches to 0x400d8300 for 0. Different pointers and (A3) == 0 fall through to 0x400d8258.
- That branch pushes the track (d7), a PC-relative callback pointer (0x400d59c4) and a time computed from the per-track step table and the 0xdbba0-byte step stride, stores d0 in the stack slot at `local_54` and calls FUN_4013a92c. The function masks IPL 7, walks the scheduled-event list past the entries not later than the time, and calls the callback with (event, track) for each event after it. It reads neither the slot nor d0 and has three arguments, so the slot is out of its frame.
- After the call d0 is reloaded from the slot. `bne 0x400d82d2` leads to the code that dereferences d0 (the store at `(8,d0)` at 0x400d82ec) and calls the schedule FUN_4013a98c; for d0 = 0 the branch is not taken and `bra.b 0x400d8300` skips both. Nothing is allocated, scheduled or dereferenced from d0.
- The call of FUN_4013a92c (the walk of the events scheduled after that time, with the callback at 0x400d59c4) still happens, as it does when the stock builder itself returns 0 for a mute, a condition or a probability test. d0 = 0 is therefore a state the stock code produces and handles. The callback itself was not read **[O]**.
- The emulator proof of the trig drop is the device tests of the sequencer service (the PCM level of a muted track), not this reading.

Calling convention: cdecl, arguments on the stack at 4(SP)..28(SP): track, pattern, ctx, step, event_or_0, *out_time,
*out_swing. The builder returns the event in D0, or 0 when the trig is suppressed (mute, condition, probability). D0, D1, A0
and A1 are scratch. The prologue is `lea -0x34,SP; movem.l`, so an 8-byte entry patch is clean (same at 0x400d6e88 and
0x4013a98c) **[D]**.

Event fields: word 0 is the type. Note, velocity and length are bytes at event+0x26, +0x27, +0x28 (defaults 0x3c, 0x64,
0x0e). Words 0x11..0x13 (event+0x44, +0x48, +0x4c) default to 12, 14, 0 and may be retrig rate, length and bipolar offset **[O]**.

Emulator results on DT2 1.17:

| Check | Result | Mark |
| --- | --- | --- |
| Return 0 at builder entry | the track's events were suppressed, no fault | **[D]** |
| Edit the event at builder exit | the scheduled event changed (note +5, velocity 0x63) | **[D]** |
| Clone the event in a FUN_4013a98c hook (only for return address 0x400d82fe), schedule +2,700,000 units (half a step) | queued and drained for 1.2 s, no fault | **[D]** |
| Same hook without the return-address restriction | re-fed recycled pool events with stale words | **[D]** |
| A clone produces a second note-on at the DSP | needs a SHARC-core run | **[O]** |

## 4. Euclidean mode

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Mode | track +0x498 (u8) | **[D]** |
| Pulses, generators 1 and 2 | +0x499 (u16), +0x49b | **[D]** |
| Rotations 1 and 2, track rotation | +0x49d, +0x49f, +0x4a1 (stored biased by 0x7f, default 0x7f; reset in 0x400e5af8) | **[D]** |
| Boolean operator | +0x4a3 (u8, 0..3) | **[D]** |
| Generated map | +0x4a4..+0x5a3, 128 x s16 (step -> source step, -1 no trig) | **[D]** |
| Map rebuild | FUN_400576b8 (Track::recalculateEuclidean): `(pulses*rot + k*pulses) % len < pulses`; bool-op lambda table 0x4099cdf8 | **[D]** |
| Use in builders | when mode == 1 both read the map, replace the step index for every field, force the trig bit, keep only flag bits 0x10 and 4 | **[D]** |
| UI descriptor table | 0x402133a4, stride 0x3c, page "Euclidean": PL1 0x188, PL2 0x189, OP 0x18a, RO1 0x18b, RO2 0x18c, TRO 0x18d, EUC 0x18e | **[D]** |
| Field-to-abbreviation pairing per generator | not checked | **[O]** |
| Save/load converters | FUN_400dc322, FUN_400ddef0: five u16 and (OP&3)\|(mode<<7); map and play-order list not saved (derived) | **[D]** |
| Bake ("FREEZE TRACK", 0x4023e39a) | ParametersSeqNoteView::vfunc_17 0x4007375a, on the Euclidean page, mode on, negative turn, FUN_4011e150(0x11) true | **[D]** |
| FUNC held for the bake | assumed | **[O]** |
| Bake work | FUN_4005a470 copies source steps through setters FUN_40059988 (trig), FUN_40059a00, FUN_40059c90, FUN_40059ce2, FUN_40059d34, FUN_40054ad4, notifies TrackStepChangedInfo, then clears mode via 0x40055184 | **[D]** |

## 5. Play-order list

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Layout | track +0x5a4 u8 count, then up to 128 s16 step indices at +0x5a5 | **[D]** |
| Use | builders read list[pos % count]; the ISR wraps per-track counter 0x43165144[t] at count | **[D]** |
| Only writer | FUN_4005628e, via FUN_4003f5ca(16-step page mask), from Pattern::vfunc_4, TrackSettingsChangedInfo and PatternGridView::vfunc_2 (keys 0x21..0x28 with PAGE held) | **[D]** |
| Meaning | probably "play selected pages" | **[O]** |
| A list written from task context is followed (reversed, [2,2,2,9], [0,1,8,9,2,3]) | emulator | **[D]** |
| The list restarts at the track wrap | emulator | **[D]** |
| Playhead LED follows the linear position, not the played step | emulator | **[D]** |
| Pattern-end timing | unchanged | **[D]** |
| Count wrap calls FUN_40138888, so the pass counter advances every `count` steps | emulator | **[D]** |
| Stop, play and step toggle leave the list | emulator | **[D]** |
| Pattern activation (immediate or queued) zeroes the count byte | emulator | **[D]** |
| Page select and length change paths | not triggered by UI | **[O]** |
| First builder call after PLAY had step 1 | not explained | **[O]** |

### Which counter the builder receives, and the list (all devices)

The ISR keeps two counters per track. The **step counter** wraps at the track or pattern length and does not consult the list; it is the `step` argument of the trig builder. The **pass counter** wraps at the list count when that is non-zero, else at the length, and its wrap calls the pass function.

| Item | DT2 1.17 | DN2 1.12 | Syntakt 1.42 | Mark |
| --- | --- | --- | --- | --- |
| Step counter `u8[16]`, the builder's `step` | 0x43164fe0 (call 0x400d8200) | 0x42c5b964 (call 0x400da098) | 0x43bd83fc (push at 0x4008cf7c) | **[D]** |
| Pass counter `u8[16]` | 0x43165144 | 0x42c5bac8 | 0x43bd853c | **[D]** |
| Builder reduces the step: position = step % count, then list[position] | 0x400d69dc..0x400d69f4 | `FUN_400d87b8`: `param_4 % count`, list read at +1+(position+0x2d2)*2 of the track | `FUN_4008b8fa`: `param_4 % count` (count at track +0x458, list from +0x459) | DT2 **[D]**, DN2 **[D]** (decompile read once), Syntakt **[D]** (section 15) |

With count 32 and length 64 the builder is called with steps 0 to 63 and plays list[step % 32]. A consumer that indexes by the builder's step must reduce it the same way: the sequencer service keeps the list count with each published step mask and indexes `step % count` (`StepMasks`). The mask, the pass length (`TrackLength`) and the pass clock count positions in the pass; only the builder's `step` runs to the length. **[C]** an earlier comment in the service said the step a builder call names is the position in the pass; it is not.

**Syntakt 1.42 fields** (two agents read them independently from the image bytes) **[D]**: the pattern base is [0x43bd8430] (live) or [0x43bd8438] (previous), by the track's flag byte at 0x43bd84ae+t (the rule is in section 15); pattern length s16 at +0x21374; mode byte at +0x21379; track record size 0x499; per-track length s16 at track +0x3c9; list count u8 at track +0x458. The port declares them since the change of section 15, so `dk_sequencer_track_length` and the list count are answered on Syntakt too, and the masks are indexed `step % count` there as on the other devices.

**Device check (DT2 1.17, emulator) [D].** Track 1 with 12 trigs, length 12, list count 6 written from task context (identity list), gravity at density 1 (mask of a pass of 6 is step 0 only): before the fix steps 6 to 11 played (the module's bits past its length are set) and the capture showed 7 sounding windows in each 12 (`#######.....`, 27 of 47 windows); after it, one hit in each 6 steps (8 sounding windows of 47, period 6).

## 6. P-locks

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Lock object | pattern+0x17e50: 80 lanes of 0x102 bytes (byte 0 param index, 0xff free; byte 1 track; s16 values at +2+2*step, -1 none) | **[D]** |
| Lane map | +0x50a0 (track*0x47+param) | **[D]** |
| Per-step lock count | +0x5510 (= pattern+0x1d360) | **[D]** |
| Param index | clamped to 0..0x46; "Lock mem full" when lanes run out | **[D]** |
| Crafted lane on index 69 | carried into the event aux list without fault | **[D]** |
| Pattern copy/paste (FUNC+RECORD, FUNC+STOP) | kept it | **[D]** |
| FUNC+PLAY clear | freed lanes | **[D]** |
| Project save and reload | indices 5..68 intact; 69 and 70 came back with values but their header wrapped to param 0 and 1 (matches the sound saver's 69-entry table) | **[D]** |
| A negative value (-5) after reload | did not survive | **[O]** |
| Step copy/paste, track copy, display, any unused index below 69 | not checked | **[O]** |

## 7. Transport and reset points

Found with pc.probe.

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Start and continue (panel, console task, MIDI start and continue; calls FUN_401388b6(1)) | FUN_400d624a | **[D]** |
| Stop | FUN_400d7988 | **[D]** |
| Pause to state 2 | FUN_400d7466 (not reached from panel) | **[O]** |
| User pattern activation | FUN_400d756e(pattern, kit, ...) | **[D]** |
| Queued or chained pattern change | inside the vector 121 ISR: calls FUN_401388b6(0) from return 0x400d8970, then swaps pointers; FUN_400d756e not called | **[D]** |
| Track pass wrap | FUN_40138888(track) bumps 0x44e6669c | **[D]** |
| Condition counter reset | FUN_401388b6 clears state at 0x44e66679 and 0x44e66689 | **[D]** |
| Song position word | FUN_40138f16(n) sets 0x44e666f4 | **[D]** |
| ports/fw anchor | only transport state (FUN_400d688a, cf.project.fn.transport_state) | **[D]** |

## 8. RAM per track

| Item | DT2 1.17 | Mark |
| --- | --- | --- |
| Current step [16] | 0x43164fe0 | **[D]** |
| Sub-counter [16] | 0x43164ff0 | **[D]** |
| Play-order step counter [16] | 0x43165000 | **[D]** |
| List counter [16] | 0x43165144 | **[D]** |
| Flags [16] | 0x431650a8 | **[D]** |
| Play state | 0x43164f94 | **[D]** |
| Pattern step counter | 0x43164f98 | **[D]** |
| Per-track scale / scale table | 0x43165055 / 0x4020e28c | **[D]** |

## 9. Other devices

Code shape only, no hash match (cfmatch not run). All **[D]** at best.

| Item | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- |
| Layout | same layout and offsets | differs: track stride 0x499, probably 64 steps **[O]**, one condition byte at +0x200 |
| Vector 108 handler | 0x400d79c8 | 0x4008b17e |
| Vector 121 ISR | 0x400d99de | 0x4008c99c |
| Builders | 0x400d87b8, 0x400d8cbe | 0x4008b8fa, 0x4008bd64 |
| Condition evaluator | 0x401369cc | 0x40118398 |
| Probability test | 0x40136984 | 0x40118350 |
| Event alloc | 0x40138cb6 | 0x4011a686 |

## 10. Implications for a sequencer service

- A hook at the ISR's builder call can read the step and track from the pushed arguments and suppress the trig (`Consumed(0)`); a hook at the builder entry (task callers too) cannot be a relay site. Choosing the step needs the argument words written, which the callback cannot do yet.
- A builder exit hook can change note, velocity and length at event+0x26..+0x28.
- A schedule hook restricted to return 0x400d82fe can add sub-step events (ratchets).
- The play-order list works from task context, but it changes the pass cadence, misleads the playhead LED and is cleared by
  pattern activation. It is the stock selected-pages feature, so it is not the recommended path.
- P-lock storage would need an unused index below 69.
- MIDI tracks need the second builder.
- Builder, schedule and pass-wrap sites run in interrupt context.

## 11. Relay test sites (DT2 1.17)

The full-surface relay (docs/plans/site-relay.md 3.12) is proved on the device at sites that no shipped module hooks.

**UI-task chain site, `cf.menu.site.panel_show.entry` [D].** The entry of `panel_show` (`FUN_40110760`, anchor `cf.menu.fn.panel_show`, 0x40110760): `7201 202f 0004` (`moveq #1,d1; move.l 4(sp),d0`, 6 bytes, no PC dependence, so the tail is `copy 0 6`) **[V]**. `fw.py callers` lists two call sites, `popout_set_active` (`FUN_40115f30`, at 0x40115f5c) and `MenuWithPopoutSideBarsView::vfunc_32` (the key handler, at 0x401161d4) **[V]**. A scan of the image for the function's address as a 32-bit word finds only the two `jsr` operands (0x40115f5e, 0x401161d6): no vtable or table holds it. `popout_set_active` has 11 call sites, all in view code (the popout list views and the constructor), so the site runs in the UI task [D, from the view stack; finding 71 section 8]. The trigger is focus moving between the list and its command panel (MANAGE PROJECTS: RIGHT and LEFT). No shipped module hooks the site: the two fixture services `test/relay-chain-first` and `test/relay-chain-second` do, as a `chain` site in `ports/fw/menu.toml` (`cf.menu.hook.panel_show.relay`).

**The MIDI input task's control-change handler is not a task-context site [C].** `FUN_4011f5c4` (finding 184) has no caller; its only reference is entry 11 (status nibble 0xB) of the table at 0x4021e67c, and the table is read only in the MIDI task `FUN_4011f08e` (`lea` at 0x4011f0f4, uses at 0x4011f178 and 0x4011f1e2). A scan of the image for the handler address as a word finds one hit, the table entry at 0x4021e6a8 (the runner-up `FUN_4011ecd0` is entry 15, 0x4021e6b8), so the MIDI task is the only caller. But the task has priority 7, above the UI task (6), and the installer's park gate (`loader/park.rs`, `TASKS`) lists the BgWorker and the console task only: a `task` site is written while those two wait. The handler reaches `mutex_lock` (`fw.py path`: seven hops through `FUN_40121964`), so it can block inside a call while the UI task, which writes, runs. The MIDI handler is therefore neither covered by the park gate nor a pure `above_ui` site, and a test site in the `task` context needs a BgWorker or console site instead [O].

**BgWorker task site, `cf.project.site.update_mirror.entry` [D]; the body 0x40041b1c, its only reference (the immediate at 0x40043638) and vtable slot 17 (0x401f4934, table at 0x401f48f0) are [V].** `FUN_40041b1c` (84 bytes, 0x40041b1c, anchor rule hash `d14c0273...`, unique): the body of the job that `Project::updateMirror` (vtable `Project` slot 17, `FUN_400435a0`, 0x401f4934) enqueues. Entry `4fef ffe4 48d7 040c` (`lea (-0x1c,SP),SP; movem.l {D2 D3 A2},(SP)`, 8 bytes, a function entry, no PC dependence, so the Relocator's `Copy` covers it and `patchkit gen` accepts it). Evidence: `fw.py xref` and `refscan.py` (96.81% byte coverage) find one reference to the body, the `move.l #0x40041b1c,D0` at 0x40043638 in `FUN_400435a0`, and a scan of the image for the 4-byte value finds only that immediate; the body has no caller and no table holds it. `FUN_400435a0` is reached only through slot 17 (the one data word, 0x401f4934, no direct call), and it enqueues the body through the same getter and queue as the save job, `ctor_dtor` 0x40198cf2 (singleton cell `cf.rtos.value.bgworker.cell`, the cell the park gate reads) and `FUN_400f0c1c` (`bgworker_queue`), so the job runs in the ordinary BgWorker, no other task calls the body, and the park gate covers its reader. Trigger: a panel project save (probes: 1 run after a save, 3 after a load, 0 after a TRIG tap), which the device test drives.

**Why the save-job site was dropped [C].** The earlier test site, `cf.project.site.save_job.entry` (0x40043b3c, the `saveProjectToMmc(tempProject)` body), has no deterministic trigger: its enqueuer `FUN_4004368e` has two callers **[C]**, not one: `FUN_40043f74` and `Brain::ctor_dtor` 0x400312a0 (call at 0x4003166e, reached from `main_os_task` via 0x40198c24) **[V]**. The attribution of `FUN_40043f74` to the console command PLAY_PATTERN and the SysEx full-project receive is unverified **[O]**: its callers are 0x400ce2ae (`console_task_entry`) and 0x400d45c4 (callers 0x400336f4, 0x40033734). That no panel action triggers the job rests on the emulator probes, not on the caller structure: panel save and panel load never reach it (probes: 0 hits), so the earlier claim that LOAD PROJECT through SETTINGS reaches it is wrong. The anchor and its hook are removed from `ports/fw/project.toml`.

## 12. Level-7 handlers (DT2 1.17, DN2 1.12, Syntakt)

Level 7 cannot be masked, so a runtime patch of a site that a level-7 handler can run is refused (docs/plans/site-relay.md 3.12 "Level 7"; `cf.rtos.level7.*` in `ports/fw/rtos.toml`, checked by patchkit's `check_level7`).

- **EPF2, vector 0x108, DT2 `FUN_40001a10` [V].** The handler is a leaf with no callees, so it reaches no function but its own code. Closed.
- **EDMA_INTR, slot 0x2a0, DT2 [V].** The slot keeps the default exception handler 0x40001252. Two functions touch it **[C]**: `FUN_400d34a2` (DN2 `FUN_400d597a`) has no callers and either writes the slot at 0x400d34be or parks a handler at RAM 0x43153a2c, and `vector_170_handler` 0x400d30fc copies RAM 0x43153a2c into 0x400002a0 (at 0x400d31ee). `vector_170_handler` is the only other writer of 0x43153a2c (it clears it). So nothing writes a handler into the slot. Nothing runs at level 7 from it. The conclusion is unchanged. [O]: the emulator read of the slot after boot (the static reading is that it stays default).
- **Syntakt [V for the leaf, D for the rest].** The EPF2 handler `FUN_40001d88` is a leaf **[V]**. ICR44 is set to 7 (slot 0x2b0), and that slot also keeps the default handler: its installer at 0x40001124 is unreferenced.
- **DN2 1.12 [C]**: the slot 0x2a0 has the same two writers as DT2 and the same shape (a second agent confirmed both: `vector_170_handler` writes the slot at 0x400d56c6, and `FUN_400d597a` writes it at 0x400d5996 and has 0 callers; an earlier note counted one writer). `vector_170_handler` 0x400d55d4 (no callers) copies RAM 0x42c4caf8 into 0x400002a0 at 0x400d56c6 and clears the word; `FUN_400d597a` (no callers) is the only other writer of 0x42c4caf8 (0x400d59a4) and the only other writer of the slot (0x400d5996). Nothing writes a handler into the slot, so it keeps the default handler.
- **Level of the vector 121 ISR, all three devices [V].** The installer writes ICR byte 0x79 (INTC0 source 57) = 2 on DT2 (0x400d78ec), DN2 (0x400d972e) and Syntakt (0x4008c6f6), and the vector 108 handler's ICR 0x6c = 5 (DT2 0x400d78de, DN2 0x400d9720, Syntakt 0x4008c6e8). Each address has one writer (`fw.py xref 0xfc048079`: the installer only), so the level is 2 on every device. What can run above it: levels 3 to 7, among them vector 108 (5, a leaf that forces the vector 121 interrupt) and the level-7 sources above (EPF2 leaf; EDMA slot 0x2a0 and Syntakt slot 0x2b0 default handlers). A level-3 to level-6 handler can interrupt the ISR mid-call but is not the site's context; none of them calls the builder (finding 194 section 3, the ISR is its only interrupt caller).
- **Our writers' mask level [D].** `Shared::with` calls `CoreApi::irq_mask`, which is `dkrt_irq_mask` (`runtime/core/src/cf/tramp.s`): `move.w #0x2700,%sr`, so every level 1 to 6 is masked and only level 7 runs. That covers the vector 121 ISR (level 2) on every device with no per-device value: `Silence::publish`, `Silence::admits` and the relay's masked sections all go through it, and the level 7 handlers do not reach the site or the silence word. The ISR reads the one 16-bit word in one `admits` section, so it never sees a half-written mask. No port value or capability is needed. **[C]** The word was the static `DKRT_SEQ_SILENCE`; since plan step 3h it is the `Silence` table of the service's `TrigState` and has no symbol of its own.
- **[O]** The emulator read of the three slots (DT2 0x2a0 was done only statically; DN2 0x2a0 and Syntakt 0x2b0 are the new ones); the source of Syntakt's ICR44; the Syntakt peer CPU is not examined.

## 13. DN2 1.12 and Syntakt 1.42 sites

All **[D]**, read once; the analysis addresses are on DN2 1.12 and Syntakt 1.42.

**DN2 1.12.**

- The vector 121 handler is `FUN_400d99de`; its installer `0x400d9610` writes slot 0x400001e4 at 0x400d9728.
- The audio builder `FUN_400d87b8` is called from the ISR at 0x400da098 (`jsr (d16,pc)`, then `bra.b` to 0x400da0b8; recipe `jsr 0x400d87b8`, `jmp 0x400da0b8`, resume 6) and from the task function 0x400d907a.
- Argument words 0 to 4 are as on DT2 (track, pattern, kit, step byte, 0); words 5 and 6 are stack locals.
- The MIDI builder `FUN_400d8cbe` is called at 0x400da0b4.
- Difference: when the kit bit is clear, the DN2 ISR allocates and schedules a type-9 event (0x400da048 to 0x400da080, through `FUN_40138e3c`) before the builder call. A `Consumed` still lets that event out. **What it is [V]** (second agent, image bytes; caveat: the allocation is skipped when the word 0x42c4f908 or the register (A4) is nonzero, and when the alloc fails, so "for every audio track whose kit bit is clear on every step" holds only when neither applies; the case at 0x4002685c being type 1 stays [O]): `FUN_40138cb6` allocs, then word 0 = 9, +0x14 = 1, +0x10 = track, time = tick base + (step time index - 1) * 0xdbba0 (the step's own time, the value the builder's event also gets). DT2's ISR has no such call (its event allocs in the ISR are 0x400d7bde, 0x400d7ed4, 0x400d89d2, 0x400d8c78, none before the audio builder). It is scheduled for every audio track whose kit bit is clear on every step, whether or not the step has a trig (the builder returns 0 for an empty step and the event goes out anyway), so a `Consumed` leaves exactly what an empty step leaves. The consumer is `vector_191_handler` 0x40025e36 (the only reader of the queue head, `FUN_40138b80` at 0x40026110; type switch, case 9 in the same function). With +0x14 = 1 it acts only if the per-track mailbox word 0x4664c1bc + 4*track is nonzero (`FUN_4002a3bc` reads and clears it); the only setter is `FUN_4002a3d4` (0x4002a3d4, called from the handler's case for the type-1 event (decompiled, address not noted), when the voice start is deferred: `FUN_4002a3f2() != 0` and the event's +0x14 >= 2). A skipped trig makes no type-1 event, so no mailbox is set by it. With the mailbox clear the type-9 event does nothing: it queues no modulation, starts no voice, makes no sound. With the mailbox set (by an earlier, not skipped trig's deferred start) it finishes that trig's start: it allocates a follow-up type-9 event (+0x14 = 0, +90000 ticks), resets the per-track counter 0x4058f918 + 4*track to 0xb40 and links an event into the track's list at 0x4058f958 + 0x6c*track (`FUN_40138d20`). The type-1 case allocates the same kind of type-9 follow-up (+0x14 = 0, +90000 ticks), so type 9 is the voice-length companion of a started note (voice allocation `FUN_4002a0bc`, per-track voice table 0x4059d868, counter table 0x401d5fe4). Confidence: the consumer branch and the mailbox writer and reader are read once [D]; that the follow-up chain is only the voice-release timer is inferred from names of the touched tables, not shown [O]. **Step B**: no code change and no second site; a skipped trig leaves the stock empty-step behaviour. A hook that must also cancel a deferred start would need `FUN_4002a3d4`'s mailbox cleared for the track from the same hook (word 0x4664c1bc + 4*track), not an earlier relay site: a relay at 0x400da048 would need its own recipe and resume (the loop state is in registers there) and gains nothing for a plain skip [O, not designed].

**Syntakt 1.42.**

- The handler is `FUN_4008c99c`; its installer `FUN_4008c5d8` writes the slot at 0x4008c6f0.
- The builder `FUN_4008b8fa` is called from the ISR at 0x4008cf86 (`jsr`, then `bra.b` to 0x4008cf9e; recipe `jsr 0x4008b8fa`, `jmp 0x4008cf9e`, resume 6) and from `FUN_4008c128`.
- Six argument words: track, pattern, kit, step byte, 0, and a pointer to a stack local. There is no swing argument.
- The MIDI builder `FUN_4008bd64` is called at 0x4008cf9a.
- Track 12 takes the audio call even with the kit bit set (0x4008cf72 to 0x4008cf78): `moveq #0xc,D1; cmp.l D6,D1; bne` after the `btst` of the kit's mask word (+0x1550) on the track in D6. **Why [V]** (second agent, image bytes): the loop runs D6 = 0 to 12 (13 passes, `cmp 0xd` at 0x4008d070), so track 12 is the thirteenth entry, which is the FX track (finding 143: "Track 12 (the FX track, Analog FX block and sends)"; finding 175: 12 sound tracks, `track_type` answers -1 for track 12; `cf.project.fn.track_type` returns 0x23 for a track whose bit is set in the +0x1550 mask, MIDI, and the FX track has no such choice). The ISR therefore never gives track 12 the MIDI builder; the FX track steps through the audio builder (its trigless lock events for the Analog FX block and sends). **Effect of Consumed [D]**: stock Syntakt mute covers the FX track (a 13-bit mask; key 7 toggles index 12; it acts downstream, at the voice and DSP flags), so the FX track is a muteable track on the device; our skip stays on the voice tracks only, as Em decided. Skipping track 12 would drop the FX track's step events (its parameter locks and trigs), not a voice. Our code does not exclude it: `Silence::admits` takes any track below 16 and `SkipClaims::set` accepts any 16-bit mask, so a claim with bit 12 on Syntakt would silence the FX track. That is a claim-content question for the module, but a module cannot know it from a device name: the audio-track mask would have to come from the port (a value next to the builder site) or a capability; the skip mask the interrupt reads can be ANDed with it where it is published. **Step B**: decide whether to AND the published mask with an `audio_track_mask` port value (Syntakt 0x0fff; DT2 and DN2 0xffff) or leave it to the module; no change is needed if modules claim only tracks 0..11 on Syntakt [O: Em's choice].
- **The sixth word [V]**: a pointer (D5 = SP + 0x5c, a stack local of the ISR) that the builder writes through. `FUN_4008b8fa` stores `iVar7 * 0x5dc` there when it is non-null (the step's time offset in ticks, the `out_time` of DT2's builder; DT2's seventh word, `out_swing`, has no Syntakt counterpart). The ISR reads the local only when the builder returned an event (the `tst.l D7` path after 0x4008cf9e), so a `Consumed` returning 0 never reads an unwritten local. Our hook ignores it, which is right for a skip.

## 14. Pattern pointer, step array and track record layout on DN2 1.12 and Syntakt 1.42

Declared in `ports/fw/sequencer.toml` (`cf.sequencer.value.pattern_ptr`, `current_step`, `track_record_size`, `track_note_offset`; the last two are numbers, `cf_imm`), so the device tests read them through `portAnchorAddress` and hold no device constants. The addresses, offsets and hashes below were checked against the image bytes by a second agent (**[V]**); what the values mean is **[D]** (read once, not run), as marked.

| Item | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Transport start function (hash h_strict) | 0x400d624a (`be945cd8...`) | 0x400d806a (`7cd8090c...`, unique) | not used |
| Pattern pointer (literal at +0x4a of that function, `movea.l (ABS).l,A2`) | 0x4316501c | 0x42c5b9a0 (0x400d80b2) | not declared (the ISR loads 0x43bd8430 at 0x4008ce9a) **[D]** |
| Current step `u8[16]` (literal at +0x1c0; on Syntakt at +0x508 of the vector 121 ISR `FUN_4008c99c`, unique hash `c8e30c67...`) | 0x43164fe0 | 0x42c5b964 (`lea` at 0x400d8228; ISR loads it into D7 at 0x400d9f7a and passes the byte as the builder's step word) | 0x43bd83fc (`lea` at 0x4008cea2, A6 stepped per track at 0x4008d06e, filled by `move.b D2b,(A6)+` at 0x4008cc02) |
| Track record size (long immediate at +0x18 of the audio builder) | 0x6a5 | 0x6a5 (`move.l #0x6a5,D1` at 0x400d87ce) | 0x499 (0x4008b910; the ISR steps the record by `lea (0x499,A0)` at 0x4008cbfe) |
| Track default note offset (word at +0x3bc of the builder: `move.b (0x485,A1),(0x26,A3)`) | 0x485 (0x400d6d3c) | 0x485 (0x400d8b72) | none found **[O]** |

Not independently checked by the second agent (**[D]**): that the `movea.l` literal is the live pattern pointer (it is the same position, +0x4a, as DT2's), and that A1 in the note copy is pattern + track * record size (the builder's first lines multiply the track by the immediate). The DN2 and DT2 builders agree on every offset the layout reads (0x482, 0x48e, 0x48f, 0x6a55). The Syntakt record is a different layout (stride 0x499, finding 194 section 9); only the stride and the step array are declared for it, because the sequencer tests need no note byte there (the audio tests run on the SHARC devices).

### Which pattern, and where a panel trig takes its note (DN2 1.12, measured)

Measured on DN2 1.12 with the `sequencer-audio` test (stock machine list, `test/sine` on tracks 1 and 2, trigs from the panel), reading RAM through `mem.cf.peek` between steps **[D]**:

- The pattern is one buffer in these runs. `0x42c5b9a0` holds 0x4121998c from the first read. `0x42c5b9a8` is 0 until the first PLAY and equals 0x4121998c after it, and the byte `0x42c5ba2c` goes from 0 to 0xff at PLAY. Static (checked against the image, **[V]**): `FUN_400d99de` copies 0x42c5b9a0 to 0x42c5b9a8 at 0x400d9b10, 0x400da4b8 and 0x400da7e4, and writes 0x42c5b9a0 from A2 at 0x400d9b4c (also at 0x400da4d6 and 0x400da80e from 0x42c5b9a4, and 0x400d93f6 in `FUN_400d93b0`); 0x42c5ba2c is written at 0x400d82b2, 0x400d9c88, 0x400d9eb2, 0x400daa16 and 0x400daa96. So the pair is a double buffer that the first PLAY fills with the same address, and the declared `pattern_ptr` named the live pattern throughout; it was not the wrong copy. Whether a later pattern change makes the two differ is **[O]**.
- A panel trig does not leave the step on the track default. Each placed trig takes a note record of 6 bytes at pattern + 0x6a50 + 6 * index, where the index is the signed halfword at pattern + (track * 0x80 + step + 0x9528) * 2 (-1: none). Read back after trigs on track 1 (steps 1 and 9) and track 2 (steps 5 and 13): `[track, step, note, 255, 255, 0]`, the note being a copy of the track's default note (+0x485) at the moment the trig was placed. The builder copies the default note into the event only when the index is negative (`move.b (0x485,A1),(0x26,A3)` at 0x400d8b72, DT2 0x400d6d3c, **[V]**); the stores of the record base (`lea (0x6a50,A2)` at 0x400d8b96) and the index (0x400d8b9e) run on both paths, so with a record the note is the record's. The index load (`addi.l #0x9528` at 0x400d8a46, DT2 0x400d6c10) is the same on both devices **[V]**.
- So the old helper, which placed the trigs and then wrote +0x485, changed nothing audible: both tracks played C (60), 0.0120 at note 60 and nothing at 67 (the second tone's level 0.000064), and the skipped phase left half the level at 60. Writing the default note before the trigs gives one tone per track: 0.0059 at 60 on track 1 and 0.0061 at 67 on track 2; with track 1 skipped track 1 falls to 0.00002 (0.4% of its level) and track 2 stays at 0.0061. **[D]**
- The track select (`TRK` held + `TRIG 2`) and `pickSine` work on DN2: trigs landed on track 2 (the records above), and track 2 played the sine.


### Track length and the wrap rule (DT2 1.17, DN2 1.12) **[D]**

Read for the `dk_sequencer_track_length` call (static, `fw.py disasm`; nothing was run). The wrap code is in the per-tick handler after the per-track loop: DT2 1.17 0x400d8428..0x400d846e, DN2 1.12 0x400da2b4..0x400da2fc (`FUN_400d99de`). A5 is the pattern, A2 the track record.

- **Offsets on DN2 1.12**: pattern length word +0x1dd54 (`mvs.w` at 0x400da2c6 and 0x400da2ec), mode byte +0x1dd59 (0x400da2ba), track length word +0x48c (`mvs.w`), step-list count byte +0x5a4 (`move.b` at 0x400da2d8). DT2 1.17: +0x1db74 and +0x1db79 (0x400d8434, 0x400d842e), the same +0x48c and +0x5a4.
- **Two counters, two tests.** The step counter (`(A3)`, `current_step`) wraps when `length > step` fails (0x400da2d2 `cmp.l D7,D6; bgt`), with `length` = the track word when the mode byte is non-zero, else the pattern word; the step list is not consulted. The pass counter (`(A4)`) wraps by the same compare (0x400da2f8), with `length` = the step-list count when it is non-zero (`mvz.b`), else the same word as above; its wrap is the call of the pass function (D5, 0x40136c70 on DN2). `dk_sequencer_track_length` is the pass counter's length.
- **Widths and signs.** The length words are `mvs.w` (sign-extended to 32 bits); the counters are `mvz.b` (0..255); the list count is `mvz.b` (unsigned). The compare is signed (`bgt`). So a list count of 128 is 128, a word of 0 or 0x8000 and above is at most 0, never greater than a counter of 1 or more, and wraps at every tick: a pass of one step.
- **Which pattern copy.** A5 is set in the loop that precedes the wrap code: `[0x42c5b9a0]` (`seq_pattern_ptr`) when the track's flag byte (`0x42c5ba2c + track`) is negative (0xff, set at PLAY), else `[0x42c5b9a8]` (0x400d9fbe..0x400d9fca); the wrap code uses whichever the last track left (initially `[0x42c5b9a0]`, 0x400d9f74). DT2 has the same shape (`[0x4316501c]` and `[0x43165024]`, flags at 0x431650a8, 0x400d8162..0x400d816e) **[D]**. **[C]** an earlier version of this note said the two copies are equal in the steady state of play: they differ after any pattern switch (section 15 (a) says where each is written). The service reads the flag and both pointers and takes the rule of section 15 on every device, from the port values `pattern_ptr`, `previous_pattern_ptr` and `pattern_track_flag`.

## 15. Syntakt 1.42 track length: the rule, settled from the image bytes (2026-12-16)

All **[D]** (read with `fw.py` on `FUN_4008c99c`; the addresses of the pointers, the flag and its writers, and the rule "flag > 0 selects the previous pattern" were read by two agents independently, the second correcting the first). Addresses are Syntakt 1.42. The layout in section 14 (record stride 0x499) is confirmed by the loop bound 0x3bc5 = 13 x 0x499.

- **(a) The two pattern pointers and the flag.** **[D]** `[0x43bd8430]` is the live pattern, `[0x43bd8438]` the previous one. Writers (xref): live at 0x4008c438 (another function), 0x4008cb08, 0x4008d386, 0x4008d6a6; previous at 0x4008cb02 (the old live pointer is copied when a new pattern starts), 0x4008d360, 0x4008d68c. The two differ after any switch and are equal only when nothing has switched since both were set; before the first start the previous pointer is null (BSS, not checked). The track's flag byte `0x43bd84ae+t` is the number of steps the track still plays on the previous pattern during a queued switch: positive (set at 0x4008d866), counted down once a step (0x4008d8e4), then 0 for one step, then -1 (0xff, set when the pattern starts, 0x4008cc0c). The trig builder takes the previous pattern only when the flag is positive (`bgt`, 0x4008cf28); the length and mode lookup in the loop at 0x4008cece takes it for 0 as well (0x4008cee4..0x4008cef0), so at 0 the firmware itself is split for one step. The wrap code (0x4008d0ac..0x4008d1c8) does not choose per track: it uses the pointer the loop above it left in A2, that is, one left over from the earlier loop (the last track that ticked), and adds 0x499 a track to it. **The rule of the service, on all three devices: flag > 0 selects the previous pattern, otherwise the live one** (so the answer before the first play comes from the live pattern: previous is null and the flag 0). It does not reproduce the leftover-pointer quirk **[O: not run]**; the writer of the length itself (the editing path) was not found **[O]**. The same pair and flag on DT2 1.17 (`[0x4316501c]`, `[0x43165024]`, flags 0x431650a8; ISR `FUN_400d7b92`) and DN2 1.12 (`[0x42c5b9a0]`, `[0x42c5b9a8]`, flags 0x42c5ba2c; ISR `FUN_400d99de`) are read from the same loop (DT2 0x400d8162..0x400d816e, DN2 0x400d9fbe..0x400d9fca) and the ports resolve them by hash; the DT2 and DN2 flag countdown sites were not read here **[O]**. **[C]** the first read had "negative: live, else previous", which answers `E_BUSY` before the first play; the second read corrects it.
- **(b) Mode 1.** The wrap code tests the mode byte (+0x21379) only for non-zero, as on DT2 and DN2: 0 takes the pattern length (+0x21374), any other value the track's own length (+0x3c9). The value 1 is also compared (`== 1`, 0x4008d0f8, 0x4008cefc and others) but only to pick the scale: with 1 the scale index is the track's byte at +0x3cc, otherwise the pattern's byte at +0x2137a. The scale does not change the length. The existing rule fits. No other mode value is seen in the handler **[O]**.
- **(c) The builder reduces the step.** `FUN_4008b8fa` (called at 0x4008cf86) reads the count byte at track +0x458 and, when it is non-zero, indexes the list at track +0x459 with `step % count`. The same as DT2 and DN2, so `StepMasks::admits` is right on Syntakt once the count is readable.
- **(d) Track 12.** The loop runs tracks 0 to 12 (13 passes, `cmp 0xd` at 0x4008d070): the FX track is the thirteenth record and has the same fields. The service owns tracks 0 to 11 (`StTracks`), so a length query for 12 is `E_RANGE`. The FX track's own length is not offered.
- **Ports.** `cf.sequencer.value.pattern_ptr` (literal at +0x500 of the handler), `previous_pattern_ptr` (+0x54e), `pattern_track_flag` (+0x510), and the four offsets as immediates of the wrap code: track length 0x3c9 (+0x7f0), step list 0x458 (+0x7fe), pattern length 0x21374 (+0x80c), mode 0x21379 (+0x7c6). The resolver reads them back to exactly these numbers on the image.
- **Alignment.** The record size 0x499 is odd, so the track-length word at +0x3c9 sits at an odd address in every even track (an aligned 16-bit load is not defined there). DT2 and DN2 have the same problem (0x6a5 is odd, the track-length offset 0x48c is even, so odd tracks). The service reads every field a byte at a time now, on all three devices.
- **Device test.** `sequencer-length.device.test.ts` (Syntakt, no log protocol: the fixture `test/sequencer-skip` keeps its answer in the log ring): before the first play the service answers the length the firmware holds for track 1 (Syntakt boots in mode 1 with 64: the track word, not the pattern word); with the length word the firmware reads set to 12 it answers 12 and the step counter of track 1 reaches step 11 and wraps.

## 16. The pass counter at PLAY, CONTINUE, STOP and pause (2026-12-17)

**Static [D]** (the same read on all three images): the function that starts or continues the transport calls a per-track clear (DT2 0x400d633a in `FUN_400d624a`, DN2 0x400d815a, Syntakt 0x4008b314) that zeroes the pass counter of each track before the first trig is built; a queued pattern change zeroes it too. STOP and pause (one STOP) do not touch it.

**Seen on the emulator [V]** (DT2 1.17 and DN2 1.12, no DSP, the service and a fixture loaded; a PC probe at the stock trig builder reading the 16 counter words at each hit): the counter had reached 2 before each STOP and still stood at 2 after it (STOP leaves it alone). The first 8 builder calls after PLAY from boot, after STOP, STOP and PLAY, and after one STOP and PLAY all read 0 on every track. One STOP on the panel leaves both play words at 0 (seen by the LED test), so the paused state 2 and a CONTINUE come only from MIDI stop and continue, which were not driven: for them the clear is a static read **[D]**. Syntakt was not probed (same bytes by hash).

Consequence for shaping: the first pass of every start is pass 0 of the counter, so a mask tagged 0 is the one of that pass; the services publish it as `first` (`StepMasks`), kept until replaced, and it is played at each start, CONTINUE included (a CONTINUE would restart the counter too, so the pass that continues is a pass 0 again **[D]**).

**A queued pattern change, seen on DT2 [V]** (no service, a probe-free poll of the step word, the pass counter word and the pattern pointer every 5 ms of emulated time; pattern 1 of 16 steps with trigs on keys 1, 5, 9, 13, pattern 2 with trigs on keys 1, 3, 5, queued by PTN and TRIG 2 at step 6 of pass 2): the pattern pointer changed to the other pattern's at the step clock's wrap after step 15, and in the same 5 ms sample the step read 0 and the counter 0, so the first trigs of the new pattern are built at pass 0. Its length decides the pass: with 8 steps the counter went 1 at the next wrap, 8 steps (1 s) later; with 32 steps it was still 0 after 3.4 s. So at a pattern change the mask of pass 0 rules the whole first pass of the new pattern, and it is the mask the module published for the earlier pattern (its length and step list) until the module hears the change and publishes again: for the new pattern's pass 0 that is the first UI pass after the counter or the length changed, so the first steps of the pass can play under the old mask **[D]**, not heard here (no module loaded). A module that wants the first pass of a pattern shaped right republishes its pass 0 mask when the track length changes, as mantra does.

**MIDI start, stop and continue, seen on DT2 [V]** (`midi.usb.in` and `midi.in` give the same readings; start 0xFA, 96 clocks 0xF8, stop 0xFC, continue 0xFB; the unit followed the bytes without a setting changed): after 0xFA and 96 clocks the counter read 1; 0xFC left counter and step where they were (11 and 1) and the PLAY LED unchanged; 0xFB set the counter to 0 with the step still 11, so the pass that continues is pass 0 although it is the end of a pass (the same after a panel PLAY and 0xFC, 0xFB: step 14, counter 1 then 0). At a continue the steps up to the next wrap play under the mask of pass 0 and the module hears pass 0 again.

