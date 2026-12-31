# The midi service (design, 2026-12-30)

Status: steps 1 and 2 are built (`services/midi`, `digikit/midi-mappings`); steps 3 to 6 are not. Sections 0 and below are the proposal as it was before the probe. It replaces sections 1 and 4 to 6 of [the first mappings design](midi-mappings.md); the screens are in the prototype of lane mappings-look. Firmware facts come from findings 239 and 246 and were not read again here; step 0 is a probe for them. Marks: R = read in the code, F = from a finding, I = inferred.

## Decided after the probe (2026-12-30); this wins over the text below

The probe (finding 246, lane midi-probe) compared four ways to set a stock knob from a CC, on DT2 in the emulator, a sweep 0 to 127 in 250 ms:

| Way | Steps | Largest step | Longest delay |
| --- | --- | --- | --- |
| A: rewrite the message, stock's CC handler | 127 | 1 | 0.5 ms |
| B: store the value, the UI tick sets it | 9 | 18 | 18 ms |
| C: the knob turned on the panel | 7 | 10 | 14 ms |
| **D: call stock's per-knob function in the MIDI task** | 126 | 2 | 0.4 ms |

**One way for every knob: D.** The service calls the function with which stock itself sets one parameter for a CC (`ParameterSet` slot 13), in the MIDI task, by track and internal code. No list of stock knobs, no CC number, no MIDI channel of the track. So the limits of section 0 fall away: a track without a channel, knobs without a CC, two tracks on one channel, one target for a message.

1. **A mapping names its target** as a stock knob (track, code, and a check of the row behind the code, so that a changed OS is noticed) or as a module knob (track and `TargetId`; its code is looked up when the module is loaded, because the code of a machine type can change), or as an action (`TargetId`, fired in the UI tick).
2. **Calls in flight are counted.** The function may wait for a lock, so our code can be on the stack. The count goes up before the call and down after it; the service answers "not yet" to `can_stop` while it is not 0, and the take-down frees the memory last (#1614). The probe forced a reload in that moment: it waited; without the count the memory was freed under the call.
3. **Learn** sees the turned knob in slot 22 of the page views, which gets the turn before the value changes; the hook takes the turn, so nothing has to be put back. A tap of NO comes through the key subscription.
4. **Syntakt:** tracks 9 to 12 and the FX track are refused by number before any call.
5. **The code of a module knob** comes from a small question to the core, which passes it to the store that owns the knob (`machines` or `fx`): at most 200 bytes always loaded, inside the 1 KB for all of MIDI. It is asked again when modules come or go, and the slot of a module that leaves is dead before its rows are gone.
6. **Not mapped:** knobs of the TRIG page and of MIDI tracks, for which the function of stock does nothing. They are refused when a mapping is saved.
7. **Still to prove in step 1:** D on DN2 and the Syntakt, in live recording and with FUNC held; module knobs by D.

**No write changes or removes a mapping that its caller did not see** (Em, 2026-12-30). Slots are used again, so there is no call that writes by slot number: `dk_midi_add` keeps a mapping that is there already, and `dk_midi_change` and `dk_midi_delete` take the row that the caller saw and are refused when the slot holds another one (`DK_E_CHANGED`). A change to the control and knob of another mapping is refused (`DK_E_EXISTS`). The rules are in one place, beside the write (`mappings/store.rs`), and no caller has a check of its own. It is safe without a lock because the UI task is the only writer and the write stores the setting in memory, with no other work in between.

**LEARN is on only while somebody shows it** (2026-12-30). The service ends it after one second without a `dk_midi_learn_show`, the call of the header that shows it; a read of the state (`dk_midi_learn_state`, as the Workbench does) does not count. It does not rest on the firmware saying that the header went: the sweep and the removal by pointer run a view's detach callback, but the removal of the top view does not (finding 188 section 2.3).

**Steps, each a PR:** (1) the service: table, saved form, CC to stock and module knobs, count, reload; (2) learn, the light of NO, and MIDI MAPPINGS with its list, so that a user can try it; (3) actions and notes; (4) NRPN sources; (5) this project only; (6) the page of one mapping with range and menu. The budget: at most 200 bytes more always loaded; about 10 KB on demand with learn, the table and what every service carries.

## 0. The idea: right for CC targets, with limits
- **How:** the leaf is word 11 of the status table. It rewrites the three message bytes and `jmp`s the stock handler (DT2 0x4011f5c4, DN2 0x40120f38, ST 0x40104258; 246:11-13 F). Stock then does channel to track, look-up, clamp, live-record lock and cache on all three devices (239:51-52, midi-seam.md:102-113 F).
- **Not deeper:** 0x40121544 takes (track, cc, value, flag) (239:51 F). The dispatch pushed fewer arguments (I), and the leaf may not `jsr` (246 verdict).
- **Channel:** the leaf writes the target track's channel, read from stock's per-track channel words at message time (DT2 0x42936876.., 239:51 F).
  - A track with no channel: nothing happens.
  - Two tracks on one channel: both move.
  - Auto channel: not used; 239:51 is unclear on it.
- **Receive off** (flag 0x429368f2, 239:51 F; that it is the RECEIVE CC/NRPN setting is unproven): stock drops the rewritten message too.
- **NRPN targets: no.** They need four messages and the leaf has one `jmp`. A knob with a CC gets its CC, 7-bit as stock CC.
- **Left out:** the 5 to 13 knobs per device without numbers (midi-seam.md:123-127 F) and knobs with NRPN only (count unknown). One message moves at most one stock knob.
- **Module knobs the same way: not now.** It needs 6b, a hook in look-up 0x400dab9e, which is MIDI-task code that 246 does not cover. DN2 and Syntakt rows share one template number (239:43 F), the Syntakt has ten numbers per type (239:38 F), and FX numbers shadow stock (239:62 F). If 6b lands, a machine knob is a stock number with no new code here.
- **Rejected, queue plus `dk_param_receive` for stock knobs:** it needs a stock-knob list of at least 1.2 KB and store part v2 (midi-seam.md:131 F), lands a tick late, and its setter (1,0,1) is only "very likely" equal (midi-seam.md:113 F).

So there is one table and two deliveries: a stock number is rewritten; a `TargetId` (8 B, `runtime/core/abi/src/binding.rs:18-23` R) goes through one byte to the UI tick.

## 1. Owners, tasks, publishing
- `Midi`: the shell and tick.
- `Mappings`: 64 slots of 14 B, with `save`, `delete`, `list`, `reload`.
- `Route`: the pure decision `route(slots, msg) -> Pass | Rewritten | Taken`, in Rust and host-tested.
- `Received`: one byte per slot (bit 7 new, bits 0-6 value).
- `Learn`.
- `StockNumbers`: later, for labels.

**Files,** by the template (R, listing of `sdk/templates/service`, `services/lfo`, `services/shortcuts`):
- `services/midi/src/{lib,midi,mappings,route,received,learn}.rs`, each with `<noun>/tests.rs`.
- `dks/{module.toml,surface.toml}`, `dks/src/{lib,hooks,firmware,exports}.rs`, `hooks.s`.
- `tests/{contract.rs,fixture/,device/}`.
- The three port entries of the probe lane's `ports/fw/midi.toml:57-89` (R) change user to `core/services/midi`.

**Tasks.**
- MIDI task: an asm shim calls `Route` (ours, never blocks), then `jmp` stock or `rts`. Nothing of ours is on the stack when stock blocks.
- UI task: tick (drain, learn, reload), the exports, the learn hook.

**No lock, no second buffer.** The UI runs only while the MIDI task is blocked (246:23 F), so the leaf can interrupt the UI but not the reverse.
- An edit is per slot: one byte store kills the slot, the other 13 bytes are written, one byte store revives it. The leaf sees a dead slot or a whole one.
- The UI clears "new" with one `bclr` instruction, then reads the value.
- Unload: the loader writes the stock word back first (246 F).
- Project load: project slots are killed, then written. For part of one tick the device layer or stock answers (I).
- Layers: the leaf prefers a project slot, so nothing is hidden or copied.

## 2. Actions and notes
- The leaf keeps the last value in the slot's byte and sets "new" on 63 to 64. The UI tick calls `fire` (`binding.rs:1` R).
- Notes are word 9 of the same table, a second word patch. It needs its own run of the 246 probe.
- Lost under load: knobs keep only the latest value, as stock's cache does. Two hits on one action inside one tick fire once.

## 3. Learn
- **Hook:** the stock page's call of the setter after a turn (DT2 0x4006d9bc, midi-seam.md:20 F; `ports/fw/param.toml:36-44` R). It is a UI-task site and installs as `lfo`'s hooks do (`services/lfo/dks/module.toml:37-55` R).
- **Old value:** while armed, the hook skips the call, so the value never changes and nothing is stored or written back.
- **Target:** the stock number comes from row +0x18 of the descriptor table (239:13 F; `param.toml:4-13` R). No CC gives the hint NO CC.
- **Source:** the leaf copies the next CC, NRPN data or note into four bytes and swallows it. The tick saves, then arms again.
- **Ways out:** NO tap; 30 s of tick counts; list full; project load; module or service leaving (hooks restored first). Nothing is ever pending.
- **Module knobs:** need code to `TargetId`. That is a later step (decision 5).
- **Unproven:** that this is the only turn site, and how the service sees NO.

## 4. Saved form
- Value: `[version, count]` plus up to 64 entries of 14 B, 898 B of the 1024 (review §3 F).
- Entry:
  - byte 0: source kind 2 bits, target kind 2 bits, channel 4 bits;
  - number u16, its top bits holding scope and spare;
  - track, from, to;
  - 8 B target (`TargetId` or stock CC).
- One value per scope.
- A later version: the value is kept untouched, not used, and saves in that scope are refused (UPDATE DIGIKIT).

## 5. Calls for screens and workbench
Five: `list(first)`, `save(entry, slot)` (whole and idempotent), `delete(slot)`, `learn(start knob | start action | end)` with `status` (step, revision, last slot hit), and `stock_at(track, kind, number)` for a label. Actions come from the core's existing list. Names are the screen's own value.

## 6. Clash
- **How it replaces:** a matched message never reaches stock unchanged.
- **The text:** for each track on the source's channel, the service calls stock's pure look-up (DT2 0x400dab9e, 239:26 F) and reads the row's short name.
- It needs the filter type (Sound +0xa3, 239:28 F), which `CoreApi` lacks.

## 7. Tests
- Unit: `Route`, `Mappings` (full, layers, versions), `Learn` (every way out).
- Contract: the standard suite.
- Assembly: the word patch installs and restores.
- Device: `midi-map` (save, send, read the knob, FUNC held, record lock, restart) and `midi-reload` (the probe on the real service).
- Em's way in: the workbench MIDI panel sends; a mappings list with Save, Delete and Learn talks to a stub module that needs `midi`.

## 8. Steps and bytes (all inferred; each step measures after its first part, 6c.17)

| Step | Em can try | Code | Data |
|---|---|---|---|
| 0. Probe | nothing shipped | 0 | 0 |
| 1. CC to stock knob, device scope, made in the panel | CC 20 moves the cutoff | ~1,900 | 896 |
| 2. Module knobs and actions | CC moves a SHOT knob, fires an action | ~350 | 64 |
| 3. Learn, stock knobs, NO light | learn from the panel | ~550 | 12 |
| 4. Project scope | project wins | ~250 | 0 |
| 5. NRPN sources, notes | NRPN, note to action | ~200 | 32 |
| 6. Learn a module knob | | open | |
| 7. Screens, `stock_at` | | ~250 | 0 |
| Total | | ~3.5 K of 4 K | 1,004 of 1,024 |

- Always loaded: 0 B, if `dk_param_receive` (32 B measured, review §3 F) is on main.
- The leaf is about 65 instructions, about 400 B in Rust; stock's own look-up is 226 B (review §3 F).
- No part is measured.
- Left out: NRPN targets, knobs without a CC, two stock knobs from one message, key to knob, "selected track", Syntakt tracks 9 to 12 until proven, its FX track always.

## 9. Risks, and the probe before step 1
**Smallest probe:** the 246 fixture's leaf rewrites CC 20 channel 1 into CC 74 on track 1's channel. First read the two dispatch sites (DT2 0x4011f178, 0x4011f1e2) for where the argument points.
- Fail case: running status keeps the status byte in that buffer, so the next message takes the wrong channel. The design then needs a copy and a changed pointer.
- Same run: the receive flag; a track without a channel; ColdFire instructions per step with 64 slots (246:84 method).

Other risks:
- Hardware has never tried the swap (246:89).
- A service leaving without a reload (246:92).
- The CC number means another knob after a machine change.
- One learn site for all pages.

**Order:** 0, 1, 2, 3; 4 and 5 in either order; 7 after 3. 6b is independent.
**Conflicts:** step 5 needs a second probe run; the clash text needs the filter type; step 6 against the 0 B budget.

## To decide
1. **Stock knobs by stock's own CC.** It works while the track has a MIDI channel. The mapping follows the CC number when the machine changes (against 6c.9). Knobs without a CC cannot be mapped. Recommend yes.
2. **One message, one target** (6c.2 said several). Recommend yes for now; the saved form allows more later.
3. **Stock's RECEIVE CC/NRPN off also switches mappings off.** Recommend yes: one rule. Otherwise only stock knobs go silent.
4. **Two hits on one action within about 33 ms count as one.** Recommend accept.
5. **Learn of a module knob:** up to 150 B always loaded (review §3), or try a 0 B walk first. Recommend try first, and ask again if it fails.

## LEARN, decided 2026-12-30

Em's yes: show a knob by **pressing** it, not by turning it (finding 250), and about 12 KB for the service.

- **Why press:** a push of a data knob is a key that a service can take on all three devices. The turn of a module's knob never reaches the place that was planned for it, and a turn changes the value.
- **Flow:** LEARN on, NO blinks. Press a knob: it is selected, and nothing of the firmware opens. Move a control: the mapping is saved. Then the next knob. A tap of NO ends it, so do about 30 seconds without a press or a control, and the end of the service. Holding NO, or NO with another key, does not end it.
- **Owner:** `Learn` in the service: off, waits for a knob, waits for a control. The page of the module and the page in the Workbench only start it, stop it and show its state.
- **From the knob to its code:** the open page is asked (finding 250), and the same rule as for a save says whether it can be mapped. What cannot be mapped is refused with a short text and LEARN goes on.
- **Names:** the service gives the name of a knob as the firmware writes it. A knob of a module has its name only while the module is loaded.
- **Order:** 2a the service (LEARN, names, light), 2b the module `midi-mappings` (screen and Workbench page).
- After a change of track or of page the header of the firmware's page shows for a second, so that the user sees where LEARN is. The service gives the number of the open page with LEARN's state.
