# 161. The pattern change and the play positions (DT2 1.17)

Where a pattern picked while the sequencer plays is queued, where the change is applied at the end of the pattern, and where the step positions live. Static
reading of the image (Ghidra export, `tools/coldfire/refscan.py`, `tools/coldfire/disasm.py`), then the emulator (`core/direct-jump` device test). DT2 OS 1.17
only; the Digitone II is not read. Marks: **[V]** a second agent checked it against image bytes, **[D]** read or measured once, **[O]** open. Nothing here is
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
| `0x43165038` | s32 | the start step of the pattern a change switches to (requested copy `0x43165040`, cleared when a change is staged); `0x4316503c` / `0x43165044` an end step (-1 none) |
| `0x431650a6` | u16 | per track: wait a part of a step after the change (its start is off its speed's grid) |
| `0x43164fa0` | u32[16] | per track: playing (1) |

## The queue **[D]**

- A pick goes through `FUN_400d7712(list, n)` (9 callers, the pattern pages and the chain code): it copies `n` 24-byte requests into the ring `0x43158f94`,
  count `0x43158f90`, index `0x43158f8c = -1`. Stopped, it applies the first one at once (`FUN_400d756e`); playing, it only fills the ring.
  A request: `+0` pattern, `+4` kit, `+0xa` master length, `+0xc`, `+0x10`, `+0x14` a flag byte (1: stop after the pattern, -1 none).
- The ring is read through the object `0x4316513c` (vtable `0x402a1bf8`; a song or chain object is the other value, `0x43165140`): slot 0 `0x400d5abc`
  advances and copies the next entry, slot 1 `0x400d5a78` copies it without advancing (the peek), slot 2 `0x400d5a04`.

## The change **[D]**

1. Tick 2 of each step (`0x400d86d4`): peek the next request into `0x64(sp)`. At `0x400d8728` the end test starts (`mvs.w 0x43165130,d1`): with a master
   length, `(step + 1) % master == 0` (`0x400d8ddc`); else `step >= length - 1`; or the end step. When the next step ends the pattern, `0x400d87a0` stages it:
   `0x43165020` = the pattern, master length to `0x43165132`, start `0x43165040 = 0`, end -1, a MIDI program change (`FUN_400d5b3e`), `0x43165128 = 1`.
   The ring is not compared with the pattern: the same pattern is staged again at every end (the loop).
2. Tick 0 of the next step (`0x400d87f8`): the global step advances and wraps; with `0x43165128` set the ring advances (slot 0), the pattern, kit, master
   length and start switch (`0x400d894a`..`0x400d89ce`), and from `0x400d8a9c` (`move.l 0x43165038,d0`) the global step is set to the start and each track's
   start (`0x43165066[t]`, `ceil(start * ticks / track ticks)`, the remainder into `0x43165086[t]` and the bit in `0x431650a6`) and countdown are derived;
   `0x400d8ba6` stores the delay bits. The loop at `0x400d8bd2` copies the starts into the track steps when each countdown ends (at once at the same speed).
   The track starts are not taken modulo the track length.
3. A change of the playing pattern without an end of pattern does not exist in the stock code: there is no direct or temporary jump mode (the manual has none
   either).

`0x431650d0`..`0x431650e4` (read at `0x400d7c70`..`0x400d7db8`, a second switch with a countdown `0x431650dc`) has no static writer (refscan over the image);
what writes it is **[O]**; the pick path above does not use it.

## core/direct-jump **[D]**

Three replace hooks (ports/fw/seq.toml): `cf.seq.hook.apply_test` at `0x400d8852` (tick 0, after the global step advanced) stages the change at this step
boundary when the switch is on, nothing is staged, the ring index is -1 (a request list not yet taken), no song object waits and the first request is another
pattern without the stop flag; the stock apply peeks the ring again, so the latest pick wins. `cf.seq.hook.start_load` at `0x400d8a9c` gives that change the
start `global step % new length`; `cf.seq.hook.reseat_tail` at `0x400d8ba6` sets each track's start to its old next step modulo its own length on a PER TRACK
pattern. The trigs of a step are read on the tick after the step boundary (the per-track tick counter `0x43164ff0[t]` wraps on the boundary tick, the read
runs when it is 0, at the start of the next tick), so a change staged and applied on the boundary tick plays from that step. The ring index (`0x43158f8c`) is
-1 from a pick until the change's ring advance. The sequencer clock `0x43158f7c` advances by 900000 per tick. The device tests (`runtime/platform/direct-jump/tests/`)
read the playing pattern, the global step and track 1's step while it plays, and the stress test probes every pick and trig read.

Measured (`core/direct-jump:test-device--dt2`, 120 BPM, two empty 16-step patterns): off, a pick at step 5 changes 1375 ms later at step 0; on, the change
comes at the next step boundary (first build, tick-2 staging: 140 ms after the pick), the global step goes 5 -> 6 and the trig reads of track 1 go from pattern 1 step 5 to pattern 2 step 6. A PER TRACK pattern 2
with a 5-step track 1: the global step goes 8 -> 9 and track 1 to step 4 (9 mod 5). Rapid picks (stress test, 120 and 255 BPM): steps continuous and 6 ticks apart, 90 of 99 picks from the next step and 9 (picks in the tick between a boundary and its trig read) from the one after; tick interrupt 685 instructions per tick (median), at most about 4900 on a change tick.

The setting: the DIGIKIT menu (system package) finds `direct_jump_info` in the image's info table and applies the key `seq/direct_jump` from the SETTINGS
list build at the boot (the switch is on before SETTINGS is opened).
