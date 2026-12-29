# 246: swapping the MIDI task's CC handler word without a park gate (probe)

Probe for the `midi` service of the design branch `lane/device-model` (`docs/design/midi-mappings.md` section 4): DT2 1.17, DN2 1.12, Syntakt 1.42. Emulator and image
bytes only, no device. The idea: a service takes the 4-byte word through which the MIDI task calls the control change (CC) handler (a `[[patch]]`, [ports/fw](../../ports/fw/README.md)),
writes a leaf of its own there, and the loader writes the stock word back at unload, with no park gate.

Verdict: **GO, for a leaf of the probe's shape**: in the emulator, on all three devices, no control change was lost, doubled or sent into freed memory by the swap, without a park gate. **Conditions: the leaf never blocks, calls or takes a lock, and leaves by `jmp` or `rts`; only the UI task (or a task below the MIDI task) writes the word; real hardware is not tried.**** Marks: **[V]** a second agent checked against image bytes (none here yet), **[D]** read or measured once, **[O]** open.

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
