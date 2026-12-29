# 249: swapping the MIDI task's CC handler word without a park gate (probe)

Probe for the `midi` service of the design branch `lane/device-model` (`docs/design/midi-mappings.md` section 4): DT2 1.17, DN2 1.12, Syntakt 1.42. Emulator and image
bytes only, no device. The idea: a service takes the 4-byte word through which the MIDI task calls the control change (CC) handler (a `[[patch]]`, [ports/fw](../../ports/fw/README.md)),
writes a leaf of its own there, and the loader writes the stock word back at unload, with no park gate.

Verdict: **GO, for a leaf of the probe's shape**: in the emulator, on all three devices, no control change was lost, doubled or sent into freed memory by the swap, without a park gate. **Conditions: the leaf never blocks, calls or takes a lock, and leaves by `jmp` or `rts`; only the UI task (or a task below the MIDI task) writes the word; real hardware is not tried.**** Marks: **[V]** a second agent checked against image bytes (none here yet), **[D]** read or measured once, **[O]** open.

Later sections (2026-12-29): the leaf can also rewrite a message ([way A](#rewriting-a-message-for-stock-way-a)); [four ways to set a stock knob](#ways-to-set-a-stock-knob-a-b-c-d)
with their sweeps; [knob turns and NO](#knob-turns-and-no-for-learn); [NRPN](#nrpn).

The `midi` service (`services/midi`) now does this, by way D. The probe fixtures and their device tests are removed: the code is at commit `14f1d9cc86` and its two
successors on branch `lane/midi-probe`. The service's device test covers the swap under a stream (a reload); the swap forced at each instruction of the window is not run again.
Slot 13 of the two sets is in the ports as `cf.param.fn.receive_sound` and `cf.param.fn.receive_fx` **[D]**.

## Static facts

| Fact | DT2 1.17 | DN2 1.12 | Syntakt 1.42 |
| --- | --- | --- | --- |
| Status table (16 words by status nibble) | `0x4021e67c` | `0x40208048` | `0x4024248c` |
| Word 11 (CC) | `0x4021e6a8` | `0x40208074` | `0x402424b8` |
| Stock handler | `0x4011f5c4` | `0x40120f38` | `0x40104258` |
| MIDI input task, priority 7 ([184](184-extensibility-phase0-facts.md)) | `0x4011f08e` | `0x40120a02` | `0x40103e0a` |
| Dispatch loads `movea.l (table,Dn*4),A0` | `0x4011f178`, `0x4011f1e2` | `0x40120aec`, `0x40120b56` | `0x40103ef4`, `0x40103f5e` |

- **[D]** The word's readers are the two dispatch loads of the task. The table base is taken by one `lea` (into A2, which holds the base, not the word). refscan of the table's range
  and a byte search for the handler's address found no other reference: the handler has no direct caller, and no copy of the word is made. No code writes the table.
- **[D]** Both input queues (DIN and USB) go through the same table in the same task. Entries 0..7 are an `rts` stub. Running status, NRPN assembly and channel matching are before
  or after the word (`0x4011f5c4` -> `0x40121964` -> `0x40121544`), so they do not change who reads it. **[O]** whether any path calls `0x40121544` for a CC without the word
  (static: its one caller is `0x40121964`, called only from the handler).
- **[D]** No interrupt calls through the word.
- **[D]** On a patched image the USB dispatch is not at its stock address: `core/platform` hooks `cf.midi.site.rx`, which is `movea.l (A2,D1*4),A0; jsr (A0)` itself, so the load and
  the call of the USB path run in the resident core's tail after `dkrt_midi_rx` (which returns at once for a CC). The load is still directly before the `jsr`; the stock handler
  returns into resident code, not into the service. Seen in the run (return address of every USB dispatch). The DIN dispatch is stock.
- **[D]** Scheduler (DT2 `0x400012c8..`): strict priority, a ready list per level, the highest non-empty list runs. A task leaves its list only by its own block (semaphore,
  queue, mutex) or its exit: the suspend function has one caller, the task exit path, and the set-priority function has none (refscan and byte search, all three images; the
  suspend wrapper is byte-identical). No priority inheritance was seen in the mutex lock. So a task of priority 6 or lower (the UI task, BgWorker, console) runs only while the MIDI task is blocked.
- **[D]** The window is load -> `jsr` -> leaf -> `jmp`. It has no call, no lock and no wait; an interrupt in it returns to the MIDI task unless it wakes a task above 7 (the engine,
  p8, which loads nothing). After the leaf's `jmp` nothing of the leaf is on the stack: the stock handler may block, and the swap then happens with no code of ours live.
  This holds for a leaf of this shape only: one that calls stock (`jsr`, or a compiled function without a sure tail call) keeps its own code on the stack while stock blocks.
- **[D]** The word is data: read by the CPU that writes it, so no cache operation is needed for it (the loader flushes anyway). The table is in plain DDR with no write protection
  set by the boot (CACR and ITT0 only).

## What was run

Fixture service `test/midi-word` (`tests/fixtures/modules/midi-word`: leaf `addq.l #1,(count).l; jmp <handler>`), client `test/midi-word-user`, and the device test
`tests/fixtures/modules/midi-word/tests/probe/midi-word.device.test.ts`, DSP mode link. Ports: `cf.midi.site.status_table`, `cf.midi.fn.cc_handler`, `cf.midi.hook.cc_word`
(`ports/fw/midi.toml`); `test/midi-word` is in the test port's fixture list (`packages/patchkit-module/src/fwgen.rs`).

All runs passed on the committed test (`nx run-many -t test-device--dt2 test-device--dn2 test-device--st -p test/midi-word-probe-tests`, 41 minutes, DT2 the longest). **[D]**

Each cycle: DIN CCs at the wire rate (31,250 baud) on channel 1 and USB CCs on channel 2 (batches of 21 messages a millisecond), while another module is unloaded and loaded and
the fixture service is reloaded (restore, free, load, install; a service has no unload of its own). The phase of the job against the stream moves with the cycle number. The
control run does the same without the service, so the word is stock and never written.

| | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| Cycles with the service / control | 200 / 50 | 20 / 20 | 20 / 20 |
| Load, unload and reload jobs with the service | 458 | 45 | 45 |
| CCs sent with the service, DIN / USB | 49,860 / 44,352 | 4,980 / 4,416 | 4,980 / 4,416 |
| Dispatches that saw the stock word (inside a reload) | 18,703 | 2,064 | 1,602 |
| CCs through the leaf | 78,224 | 7,670 | 8,170 |
| USB lost, service and control | 0, 0 | 0, 0 | 0, 0 |
| DIN lost, service / control | 181 of 49,860 / 40 of 12,480 | 0 / 0 | 11 of 4,980 / 17 of 4,980 |

Asserted in every cycle: the stock handler is never entered more often than CCs were sent; the word at each dispatch is the old leaf, the stock handler or the new leaf; the word
read at the stock handler's entry equals the word the dispatch loaded (no swap inside the window); the handler runs in the MIDI task and returns into the dispatch (nothing of the
leaf on the stack); after the streams stop, 8 CCs set their values exactly and the leaf's counter rises by 8. Every reload returned 0, so every install found the stock bytes
again (it refuses otherwise, `E_HOOK_STOCK`). No fault.

**Forced swaps.** The emulator was stepped one instruction at a time to each point of the window, on the DIN and the USB path, and the stock word was written there: after the load
(before `jsr`), at the leaf before and after its count, and in the stock handler. At each the CC was delivered once and counted once.

**Negative controls.** (1) The same points with the leaf's memory also overwritten by `rts`, as freed and reused memory: the CC is lost at every point where the leaf is still
needed, and delivered when the MIDI task is already in the stock handler. So the window is real, and only the scheduler keeps it closed. (2) The word left at a wrong address (the
table's `rts` stub): the checks report the word and count the swallowed CC.

## Losses that are not the swap

- **[D]** DIN at the full wire rate can lose control changes in the emulator with the stock word and no service: 23 of 200 in the first moments after a card load (the same
  indices with and without the leaf), and the rates in the table above. Some messages arrive one cycle late. USB lost none. The test counts DIN losses and requires none only of
  USB.
- **[D]** Some control changes reach the stock handler and write no value of the knob (both with and without the leaf), mostly while a module is unloaded or loaded. One was seen to
  write code 205, value 0, in place of the knob's code 36.
- **[D]** A module unload or load writes the knob's current value again.
- **[O]** Whether hardware does any of these.

## Note timing

- **[D]** A reload while the transport plays is refused (`E_RELOAD_PLAYING`, -83), and the word stays. So a reload never swaps the word under a running pattern.
- **[D]** DT2, sequencer playing under the DIN stream, 63 step intervals in ColdFire instructions: stock word median 16,456,108 (16,454,886 to 16,545,017); leaf in place
  median 16,457,939 (16,455,604 to 16,544,405). The spread is the same with and without the leaf.

## Not proven

- **[O]** Real hardware: caches (the emulator models none; a reload puts new code at the address of the old leaf, which needs the instruction cache flush the loader already does
  for any module), interrupt latency, the USB controller.
- **[O]** A stream under load (DSP code runs nowhere here: mode link).
- **[O]** A second patcher of the same word, and a service stop with no reload (the loader has no such path for a service today).
- The `midi` service's own leaf is larger (a lookup and a `put`): the argument holds only while it never blocks, takes no lock and leaves by `jmp` or `rts`.

## Rewriting a message for stock (way A)

Question: can a leaf of this shape turn CC 20 on channel 1 into the filter frequency CC on another track's channel and let stock do the rest? **Yes on DT2, DN2 and Syntakt.** **[D]**

### Static

- The dispatch passes `(msg, size, flags)`: `flags` is 0x10/0x8 (DIN, on the auto channel or not) or 4/2 (USB). DT2 `0x4011f178`/`0x4011f1e2`, DN2 `0x40120aec`/`0x40120b56`, Syntakt
  `0x40103ef4`/`0x40103f5e`. **[D]**
- The CC handler (DT2 `0x4011f5c4`, DN2 `0x40120f38`, Syntakt `0x40104258`) reads the three message bytes once, at entry, and takes the channel from the status byte. It does not
  read the size; DT2 and DN2 copy `flags` into the event they post, the Syntakt handler reads neither. The task does not read the message again after the call. Running status is
  expanded before the dispatch: every message has its own status byte. **[D]**
- Words of SETTINGS > MIDI CONFIG, one data block, named by the menu's own code (DT2 labels `TRACK %d CHANNEL`, `FX CONTROL CH`, `AUTO CHANNEL` at `0x40097f6a`/`0x40097edc` and
  `RECEIVE CC/NRPN` at `0x40098e1c`, with accessors at block +0x5c+4t, +0x58, +0xd8): **[D]**

| | DT2 | DN2 | Syntakt |
| --- | --- | --- | --- |
| Auto channel (block +0x58) | `0x42936872` | `0x42432ab9` | `0x41b9e2e8` |
| Track channels (+0x5c, by track; FX next) | `0x42936876`, 16 | `0x42432abd`, 16 | `0x41b9e2ec`, 12 |
| Receive CC/NRPN | `0x429368f2` (+0xd8) | `0x42432b39` (+0xd8) | `0x41b9e358` (+0xc8) |

  The DN2 and Syntakt names follow from the same code shape; the Syntakt's toggle was read (`0x400217f8`, +0xc8), DN2's labels were not.
- **The leaf hands over bytes of its own** (one static 4-byte message: one MIDI task, no lock) by writing `4(sp)`, and writes the plain `flags` value when the source was the auto
  channel. In place also works but only as three byte stores: a DIN message is 3 bytes in a buffer and the next one follows at once. A 4-byte store put a stale byte over the next
  message's status (seen: CC 75 value 20 arrived as CC 20 value 75). **[D]**
- Limits of the way: it addresses a channel, not a track. A target track with no channel cannot be reached; a target on the auto channel would reach the active track (the fixture
  consumes both cases); tracks that share a channel all move. **[D]**

### Run

Fixture `midi_rewrite_leaf` (12 bytes after the counting leaf), test `tests/probe/midi-rewrite.device.test.ts`, value scaled to 20..110, DSP mode link. Passed on all three: DIN and
USB single messages to tracks 1 and 3 (stored word and live cache write); running status on DIN, mapped and unmapped mixed, both ways of handing over; no channel; target and source
on the auto channel; two tracks on one channel; receive off (the leaf runs, stock ignores); FUNC held (written); live recording (DT2 and DN2: the step lock holds the scaled value;
Syntakt locks not read, **[O]**). **[D]** The sound's word follows the live write by a few ms.

Instructions from the dispatch's load to the stock handler, the same on the three devices: stock 2; 64 entries searched without a match 329; match at the last entry 362; match at
the first 47. **[D]**

## Ways to set a stock knob (A, B, C, D)

DT2, filter frequency of track 1 with a note held, CC 20 swept 0..127 at line rate (bytes of 0xFE between messages). The live word `0x800033aa` (what `0x4002d7a4` writes: the CC
path, the setter and the page all end there) sampled inside the emulator every 0.5 ms. Test `midi-sweep.device.test.ts`; plot `out/midi-probe/midi-sweep.png`. **[D]**

| 250 ms / 1 s | A rewrite, stock | B store, UI tick | C knob turned | D leaf calls slot 13 |
| --- | --- | --- | --- | --- |
| Steps | 127 / 127 | 9 / 31 | 7 / 27 | 126 / 127 |
| Largest step | 1 / 1 | 18 / 5 | 10.3 / 1.25 | 2 / 1 |
| Delay, median ms | 0.06 / 0.04 | 0.7 / 3.4 | 0.6 / 3.8 | 0.0 / 0.0 |
| Delay, max ms | 0.5 / 0.4 | 18 / 15 | 14 / 12 | 0.4 / 0.3 |
| Total ms | 245 / 977 | 263 / 991 | 258 / 988 | 245 / 977 |

B's delay counts from the message whose value was applied; the values in between never arrive. C is 127 single detents: the firmware moves less than a unit per detent at these rates
(end value 37 and 22), and applies them once a UI pass; its delay counts from the last detent before the change. A step of 2 in D is two messages inside one 0.5 ms sample.

- **D is slot 13 of the parameter set** (`+0x34` of its vtable; DT2 Sound `0x4003d212`, Fx `0x4003d3fc`; DN2 `0x40038e88` / `0x40038f78`; Syntakt `0x40014086` / `0x40014176`):
  `(set, code, raw16, track, lock)`, raw = value << 8. The set is `cf.param.fn.object_of(project, code, track)`. It clamps to the row's range, records the lock in live recording
  when `lock` is 1, writes the live word and puts the value in `ParameterUpdateCache`. It sends nothing. Trig and MIDI sets have a stub there; stock sends those through the setter
  `(1, 0, 1)` in the MIDI task (`0x4003cf1e`). **[D]**
- What may block in it: the cache's mutex (`0x400f3888`; the drain holds it only to swap its two buffers) and, in live recording, the lock function `0x40042af0` (heap mutex
  `0x4011e954`, a `std` mutex `0x4019e3ca`). A takes the same locks in the same task. **[D]** static; D was not run in live recording or with FUNC held **[O]**.
- **D cannot leave by `jmp`.** Slot 13 takes five words and the dispatch's caller owns three, and the object lookup is a call anyway. So D is an ordinary call with a count of calls
  in flight in the service's data, and `can_stop` answers busy while it is not 0.
- **Why the count is enough.** The MIDI task (7) is above the UI task (6), and a take-down runs in the UI task, so it runs only while the MIDI task is blocked. Between the dispatch's
  load of the table word and the leaf's `addq` there is no call and nothing that blocks, and between its `subq` and the `rts` there is none either. So whenever a take-down runs, the
  MIDI task is either outside the leaf (count 0, and it will read the word again before its next entry) or blocked in a call inside it (count 1). `can_stop` is asked again just
  before the word is restored and the tick stops. The argument needs: one writer of the count (the MIDI task), and no block added before the `addq` or after the `subq`.
- **Run.** The service's tick held the cache's mutex, a D call blocked on it, and the service was reloaded (the request sent before the block: USB SysEx is read by the blocked
  task). With the count: the reload waited for 3 s, finished after the release, and the value landed (90). Negative control, count ignored: the service was freed and loaded again
  under the blocked call; the new copy sat at the same address, so the return landed in identical code and no fault showed. **[D]**
- **Module knobs.** Their rows are in stock's table (the bound sites in `0x400da03c`, the range and the owner functions are patched by `core/rows`), so `object_of` and slot 13 by
  code should reach module machine and fx knobs too: one path for every knob. Static only, not run. **[O]** A code belongs to a machine or effect type, and nothing seen in slot
  13 checks that the track runs it: the caller must.

### For B (the UI tick)

- The setter by code and track reaches every row whose owner has a set (`object_of` picks Sound, FX, or the Trig and MIDI sets by the code), with or without a CC or NRPN; rows of
  owner -1 are no knobs. Not run for rows without a CC. **[O]**
- A code is the row number. Owner, mirror index, CC, NRPN and names are the same at every code on DT2 1.15C, 1.16 and 1.17 and on DN2 1.11 and 1.12 (Syntakt: one release here).
  Machine knobs have one code per machine type at the same mirror indices 25..34. After an update compare the whole row at the code: (owner, mirror index) repeats in FX owners and
  short names repeat too. **[D]**
- Panel turns reach the setter in the UI task, through the set's slot 11 (below). The UI pass came every 29 to 32 ms idle and every 3 to 7 ms while stock CCs arrived (A), but not
  for D: stock's handler posts an event per CC and that wakes the pass, so posting one would give B its tick at once. Not tried. **[O]**
- Syntakt: tracks 0..7 are digital, 8..11 analog, 12 the FX track (`devices/syntakt.toml`), so a track number decides before any call.
- Nothing in B (or D) needs the resident part: the functions are port anchors, `cf.param.fn.object_of` needs its first user.

## Knob turns and NO, for learn

- **[C]** `0x4006d9bc` is not the knob turn. It is the branch of `ParameterPageView::vfunc_2` that resets the parameters of the held encoders ("Clear %s"), with `(0, 1, 1)`.
- One knob's turn is slot 22 of the page views (DT2 `0x400696da`, DN2 `0x40063fd6`, Syntakt `0x40037f9a`, the same function in every `ParameterPageView` subclass):
  `(page, code, delta, ...)`, which calls the set's slot 11 (`0x4003baa0`), a tail jump to the setter `(1, 1, 1)`. A run showed the setter entered with the return address
  `0x40069782` of that function. **[D]**
- It is not the only place: slot 23 (`0x4006c31a`) adds a delta on several tracks `(0, 0, 0)`, the sample slot (code 10) does not use the setter, and views outside the class (not
  searched one by one) have their own. **[D]** / **[O]**
- A hook at the entry of slot 22 gets the code and can return without the call, so the value does not change. Not tried. **[O]**
- NO without a view: a service takes a row of the platform table `key_subscribers` (`core/input`), as `shortcuts` does. Every key event is offered, press and release; answer 0 to
  let stock have it, or claim the press. **[D]** `runtime/platform/input/README.md`.

## NRPN

- Stock has one: DT2 `0x401214f0`, DN2 `0x40122e98`, Syntakt `0x4010613c`: `(track, nrpn14, value14, on_auto_channel)`, tail of the CC handler's chain for CC 6 and 38, in the MIDI
  task. It takes a track, not a channel, and skips the channel match and the receive setting. **[D]**
- The leaf cannot `jmp` to it: it takes four words and the dispatch's caller owns three. It needs a call, with the count of way D. **[D]**

## The counting leaf again, with the new fixture code

The DT2 run of `midi-word.device.test.ts` with the fixture as it is now (a tick and `can_stop` added), 10 cycles: the swap, control, forced and negative cases passed. The
sequencer timing case failed once with the leaf in place (80 trig calls, then no more; no fault) and passed when run alone (median step 16,456,458 instructions, stock 16,455,910;
reload while playing refused, -83). The cause of the one failure is not known. **[O]**

