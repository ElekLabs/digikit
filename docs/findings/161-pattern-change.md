# 161. The pattern change and the play positions (DT2 1.17)

Where a pattern picked while the sequencer plays is queued, where the change is applied at the end of the pattern, and where the step positions live. Static
reading of the image (Ghidra export, `tools/coldfire/refscan.py`, `tools/coldfire/disasm.py`), then the emulator (`core/direct-jump` device test). DT2 OS 1.17
only; the Digitone II is not read. Addresses are virtual: the main OS section (`out/sections/dt2-1.17/section_3_MAIN_OS.bin`) loads at `0x40000400`. Marks: **[V]** a second agent checked it against image bytes, **[D]** read or measured once, **[O]** open. Nothing here is
**[V]** yet.

## The tick interrupt **[D]**

- `FUN_400d7b92` (4704 bytes, h_strict `4d212ab6...`, unique) is vector 121 (installed by `FUN_400d77ce` at `0x400001e4`, level 2), forced by vector 108
  (`0x400d5bb4`, a naked handler), as on 1.16 (finding 19). It runs once per tick; `0x43158f84` is the sub-tick remainder (0 on a tick).
- `0x4020e28c` is the table of ticks per step by speed index (`+0x1db7a` of a pattern, `+0x48f` of a track in PER TRACK mode). At 1x a step is 6 ticks.
- `0x43164f9a` (u8) is the tick within the step of the pattern clock; it wraps at the ticks per step of `0x43165054` (the speed now in use).

## Play positions **[D]**

| Address | Type | What |
| --- | --- | --- |
| `0x4316501c` | ptr | the playing pattern (a slot of the pattern table `0x41776cb8`, stride `0x1db8c`, finding 09). `+0x1db74` length (s16), `+0x1db76` change length, `+0x1db79` length mode (1 PER TRACK), `+0x1db7a` speed; track t at `+t*0x6a5`: `+0x48c` its length, `+0x48f` its speed |
| `0x43165024` | ptr | the pattern before the last change (the trig scheduler reads it on the change step) |
| `0x43165130` | s16 | master length (below 2 the pattern length counts) |
| `0x43164f98` | u16 | the global step: `+1` on tick 0 of each step, wraps at the master length |
| `0x43164fe0` | u8[16] | each track's next step: advanced on the track's own tick count (`0x43164ff0[t]`), wrapped at its length |
| `0x43165066` | s16[16] | the step each track starts at after a change; copied into `0x43164fe0[t]` when the track's countdown `0x431650a8[t]` ends |
| `0x43165038` | s32 | the start step of the pattern a change switches to (pending copy `0x43165040`, cleared when a change is staged); `0x4316503c` / `0x43165044` an end step (-1 none). The image stores only 0 and -1 in the pending words (`0x400d7ce8`, `0x400d87be`, and the boot's copy at `0x400d7898`), so the stock start is always 0 |
| `0x43165086` | s16[16] | per track: the part of a step (in ticks) it waits after a change; `0x431650a8[t]` and `0x431650b8[t]` are its countdowns, derived from the speeds in use (`0x43165054` the pattern's, `0x43165055[t]` the tracks') |
| `0x431650a6` | u16 | per track: wait a part of a step after the change (its start is off its speed's grid) |
| `0x43164fa0` | u32[16] | per track: playing (1) |

## The queue **[D]**

- A pick goes through `FUN_400d7712(list, n)` (9 callers, the pattern pages and the chain code): it copies `n` 24-byte requests into the ring `0x43158f94`,
  count `0x43158f90`, index `0x43158f8c = -1`. Stopped, it applies the first one at once (`FUN_400d756e`); playing, it only fills the ring.
  A request: `+0` pattern, `+4` kit, `+0xa` master length, `+0xc`, `+0x10`, `+0x14` a flag byte (1: stop after the pattern, -1 none).
- Requests are read through the object in `0x4316513c` (the source now; `0x43165140` is the source the next change switches to). For picks and chains it
  is the ring, `0x402a1bf8` (its method table; `0x400d8f80` sets both words to it): slot 0 `0x400d5abc` advances and copies the next entry, slot 1
  `0x400d5a78` copies it without advancing (the peek; with index -1 it copies entry 0), slot 2 `0x400d5a04`. `0x400d8f94` installs another object (a
  song). The change itself tests `source == 0x402a1bf8` at `0x400d8a4a`.

## The change **[D]**

1. Tick 2 of each step (`0x400d86d4`): peek the next request into `0x64(sp)`. At `0x400d8728` the end test starts (`mvs.w 0x43165130,d1`): with a master
   length, `(step + 1) % master == 0` (`0x400d8ddc`); else `step >= length - 1`; or the end step. When the next step ends the pattern, `0x400d87a0` stages it:
   `0x43165020` = the pattern, master length to `0x43165132`, start `0x43165040 = 0`, end -1, a MIDI program change (`FUN_400d5b3e`), `0x43165128 = 1`.
   The ring is not compared with the pattern: the same pattern is staged again at every end (the loop).
2. Tick 0 of the next step (`0x400d87f8`): the global step advances and wraps; with `0x43165128` set the ring advances (slot 0), the pattern, kit, master
   length and start switch (`0x400d894a`..`0x400d89ce`), and from `0x400d8a9c` (`move.l 0x43165038,d0`) the global step is set to the start and each track's
   start (`0x43165066[t]`, `ceil(start * ticks / track ticks)`, the remainder into `0x43165086[t]` and the bit in `0x431650a6`) and countdown are derived;
   `0x400d8ba6` stores the delay bits. The loop at `0x400d8bd2` copies the starts into the track steps when each countdown ends (at once at the same speed).
   The track starts are not taken modulo the track length, and the loop takes the length mode and the speeds from the old pattern (a5, loaded at the
   head of the interrupt): right for the stock start 0 only.
3. A request with pattern 0 or the flag byte 1 stops the sequencer instead (`0x400d890a`..`0x400d8944`, then the stop on the next tick 0 at `0x400d85be`).
   No branch from outside enters `0x400d885c`..`0x400d8ba6`: the apply test at `0x400d8852` is the only way in.
4. The speed in use (`0x43165054`) is stored on tick 0 before the change (`0x400d87fe`), so the first step after a change to a pattern of another
   speed lasts a step of the old speed (measured, stock and direct jump alike).
5. A change of the playing pattern without an end of pattern does not exist in the stock code: there is no direct or temporary jump mode (the manual has none
   either).

`0x431650d0`..`0x431650e4` (read at `0x400d7c70`..`0x400d7db8`, a second switch with a countdown `0x431650dc`) has no static writer (refscan over the image);
what writes it is **[O]**; the pick path above does not use it.

## core/direct-jump **[D]**

Three replace hooks (`ports/fw/seq.toml`, `runtime/platform/direct-jump/src/jump.s`; the design is in [docs/plans/direct-jump.md](../plans/direct-jump.md)):

- `cf.seq.hook.apply_test` at `0x400d8852` (tick 0, after the global step advanced) stages the change at this step boundary when the switch is on, nothing
  is staged, the ring index is -1, the source is the ring now and next, and the first request is another pattern without the stop flag. The stock apply
  peeks the ring again, so the latest pick wins.
- `cf.seq.hook.start_load` at `0x400d8a9c` gives that change the start `global step % new length`.
- `cf.seq.hook.reseat_tail` at `0x400d8ba6` starts every track on that step (PER TRACK: its old next step modulo its own length) with no part-step
  wait, in place of the stock loop's result.

The trigs of a step are read on the tick after the step boundary (the per-track tick counter `0x43164ff0[t]` wraps on the boundary tick, the read runs
when it is 0, at the start of the next tick), so a change staged and applied on the boundary tick plays from that step. The ring index (`0x43158f8c`) is
-1 from a pick until the change's ring advance. The sequencer clock `0x43158f7c` advances by 900000 per tick.

Measured on the DT2 emulator, without the SHARC:

- `core/direct-jump:test-device--direct-jump--dt2`, 120 BPM, two empty 16-step patterns. Off: a pick at step 4 changes about 1390 ms later, 15 -> 0. On:
  the change comes at the next step boundary, the global step goes 4 -> 5 and the trig reads of track 1 go from pattern 1 step 4 to pattern 2 step 5.
  PER TRACK pattern 2 with a 5-step track 1: the global step goes 7 -> 8 and track 1 to step 3 (8 mod 5).
- `core/direct-jump:test-device--direct-jump-stress--dt2`, 120 and 255 BPM, 16 against 12 steps, pattern 2 at 2x, PER TRACK: steps continuous, never
  past the length and one step apart in sequencer ticks; 123 of 138 picks from the next step and 15 (picks in the tick between a boundary and its trig
  read) from the one after; tick interrupt 685 instructions per tick (median), at most about 4800 on a change tick (3100 on an idle tick without a
  change).

**[O]** Song mode and chains with the switch on, external clock, swing and hardware are not tested. `0x431650d0`..`0x431650e4` has no static writer.

The setting: the DIGIKIT menu (system package) finds `direct_jump_info` in the image's info table and applies the key `seq/direct_jump` from the SETTINGS
list build at the boot (the switch is on before SETTINGS is opened).
