# A module filter and the voice: rows, voice index, note start, stereo, type bytes

DT2 OS 1.17 and DN2 OS 1.12. Open firmware questions of the filter design (card filters at the stock filter's dispatch, DSP type 6 or 7). Marks: **[D]** read or measured once here, **[O]** open, **[C]** corrects an earlier claim. Nothing here is **[V]**: no second agent has checked it. No device was used.

How: the static databases (`tools.coldfire.fw`, the `insn` table of `dsp/firmware.sqlite`), the dispatch sources, and one short emulator run per device (`dk:dev -- emulator --dsp sharc`, stepped one DSP block at a time through `tools/control/digi_client.py`, notes by MIDI DIN, `dsp.peek` and `mem.cf.peek`). Frame halfword k is byte 2k of the frame copy: DN2 0x25c48c, DT2 0x2558dc on the DSP.

The dispatch itself (handler tables, entry 0, S = 0) is in the filter seam finding of `lane/filter-probe` (its number there is 252).

## 1. What is per track and what is per voice **[D]**

| | DT2 1.17 | DN2 1.12 |
| --- | --- | --- |
| Voices | 32, two per track (2t, 2t+1) | 16, shared by the tracks |
| Filter knob words in the frame | per track | per voice |
| Raw filter type in the frame | halfword 0x5a + t | halfword 0x5a + v |
| S in the DSP voice record | 0x250768 + 0xdc v | 0x255694 + 0x234 v |
| Track of a voice | v >> 1 | frame halfword 0x52d + v |

DN2 ColdFire:

- The vector 191 frame builder loops over the 16 voices. It loads the staged filter byte at 0x40027586 (`move.b (0xd8d,A0),D0b`) and stores it to the frame at 0x40027590 (`move.w D0w,(0xb2,A3)`, A3 = frame + 2 + 2v). The machine type is at 0x4002757c..0x40027582, the owner word at 0x40027596.
- **[C]** [Finding 148](148-filter-machines.md) left the DN2 staging copy open. It is per voice: FUN_4002549c(sound, v) copies sound+0x14 (0xca bytes) to 0x80003b12 + 0xca v and sound+0xde (0x99 bytes) to 0x8000487c + 0x99 v. Its callers are in vector 191, before the frame is built. A step with a sound of its own passes that sound, so a voice can hold a filter that its track's sound does not have. FUN_4002591e copies an edited sound to the voices that its track owns.
- The copy is skipped when the voice already holds the same sound pointer. A raw poke of sound+0xdf does not reach a voice that keeps its sound.

A voice learns its track from halfword 0x52d + v of the same frame ([finding 90](90-dn2-track-owner-and-worker.md)). Measured with a stolen voice: in the first block with the trigger bit, the owner, the raw type and the pitch in the DSP's frame copy were already those of the new note. A free voice keeps its last owner, so take only values below 16.

Consequences for the DSP row of a module filter:

- A row per track (16), found through the owner word, holds its values before any note. It is right in the first block, also after a steal.
- A row per track cannot serve a sound lock whose module filter differs from the track's. The design's rule (type 6 only when the row names the same filter, else 7) then gives no filter on that voice, not a wrong one.
- Rows per voice would serve sound locks. The ColdFire knows sound and voice in FUN_4002549c. The DSP record lags the frame by one block (section 3), so a `core/dsp-link` chunk that leaves with the same frame would arrive in time. Whether the link can promise that for 16 voices is **[O]**.

## 2. The voice index at the two handlers **[D]** (static), **[O]** (not read in a run)

| Handler | DT2 1.17 (FUN_1c642a) | DN2 1.12 (FUN_1c8ef1) |
| --- | --- | --- |
| Coefficients | R13 = v, 0..31 (zeroed through DM(I6-2) at 0x1c6493 and 0x1c6501, `R13 = inc(R13)` at 0x1c6a77, loop while R13 < 32) | R3 = v, 0..15 (zeroed at 0x1c8f4d, `R3 = inc(R3)` at the skip target 0x1c927e, loop while R3 < 16) |
| Process | R7 = 32 - v (0x20 at 0x1c6bf2, `dec` at 0x1c6eb7) | R15 = 16 - v (0x10 at 0x1c9563, `dec` at 0x1c98b9) |
| Skip target, to leave by | 0x1c69ed / 0x1c6eb7 | 0x1c927e / 0x1c98b9 |

A handler must keep these registers: they are the stock loop counters.

## 3. How a handler learns that a new note began

- **[D]** The frame trigger mask (halfword 0x11, bit v on DN2, bit t on DT2) is set for one block. Measured on both devices.
- **[D]** DN2: the DSP's voice record follows one block later. A stolen voice showed trigger, owner and type in the frame copy at block N, and the new S in its record at block N + 1. **[O]** The same lag on DT2 (no type change was made to arrive there).
- So a handler often does not see the pulse. A voice that had a stock filter (S not 0) calls no handler of ours in block N; its first call is at N + 1, when the bit is clear again.

One rule covers it, with no mark byte and no ColdFire write:

1. Each call stores the trigger bit of this block and the block counter (`_dv_diag` word 0, which loaded DSP code imports).
2. A new note = the stored trigger bit is set, or the handler did not run for this voice in the previous block.

The stored bit delays the clear to the block in which the record has the new note's values. A retrigger on a voice that already had a module filter takes this path. **[O]** Which trig kinds set the mask (retrig, trigless lock) was not checked.

## 4. Stereo

### DN2: the right channel **[D]** (static)

With S = 0 no `_gs_` hook is on the way: the twins of the filter are retargets of the calls in dispatch cases 1 to 6 ([dn2-stereo.md](../design/dn2-stereo.md) 1.5), and case 0 jumps past them. So a stereo slot keeps an unfiltered R. The other twins (first order, U/Y, shaper, held sample, gain, pan) still run on R.

Smallest way: the module process handler does it. After L, if `_gs_stamp[v]` equals `_dv_diag` word 0, call the module's process a second time on `_gs_rbuf + 128 v` (32 floats, in place) with the same coefficients and a second state for that voice. Clear that state on a new note and after a block without R.

- `_gs_rbuf` and `_dv_diag` are in the import table of `core/dyndsp`; `_gs_stamp` is not. `core/dyndsp` is patched into the image, so adding the import needs a flash. In the source `_gs_stamp` lies 64 bytes before `_gs_rbuf`; relying on that layout is fragile.
- At most 8 slots are stamped in a block (the literal `R2 = 8` in `_gs_post`, `dsp-voice-dn2-stereo.s`), so at most 8 voices pay for a second pass.
- Cost, with the resonator bank of commit 461a46eaa5 (rig counts: coefficients 626 a voice, process 1196 a channel): 9,568 instructions a block for 8 stereo voices, 19,136 if the cap were lifted to 16. Times the DN2 high factor 1.326 this is 1.9 % and 3.8 % of a block of 666,667 cycles.

### DT2: a stereo sample **[D]** (static)

- A stereo sample is two voices, 2t and 2t+1, with a buffer each ([finding 96](96-stereo-machine-processing.md), "DT2 paired-input pan comparison").
- The converter FUN_1c24e9 is called for voice 2t and 2t+1 with the same track number (FUN_1c2b24, calls at 0x1c2c9a and 0x1c2ca9, loop of 16). So both get the same type and knob words; the trigger is shared, so envelope and key tracking agree.
- Both reach the handlers, each with its own v. State per voice is all that is needed; no extra code.
- Both voices of a track run the filter also for a mono sample: 16 tracks are 32 passes, 58,304 instructions a block with the bank above.

## 5. Filter type 6 and 7 (and 16 to 31) in a sound

The byte is DT2 sound+0xa3 (record +0xd3), DN2 sound+0xdf (record +0xf5).

| Path | What happens | Mark |
| --- | --- | --- |
| Load of a sound record | DT2 FUN_400db3b2 keeps `(u8)(b + 1) < 7`, DN2 FUN_400dd34e the same: 0..5 and 0xff stay, **6, 7 and 16..31 become 0** | [V] (148) |
| Who uses that load | The kit loader (400db898), the live project loader with its sound pool (400df95a), MmcFs::vfunc_12 (files of the +Drive), 400db80c, 400db830, 400dfecc; DN2 has six call sites of 400dd34e, one in MmcFs::vfunc_12 | [D] |
| Save | DT2 FUN_400dba94, DN2 FUN_400dd80a write the byte unchanged | [D] |
| Copy of sound, track, filter page, undo | Byte copies; the page paste (DT2 40049978, 4004644a) goes through the setter, which has no bound | [D] |
| Sound locks | A locked sound comes from the pool through the loader above. DN2 stages it per voice (section 1); DT2 stages per track (FUN_4002d438) | [D] |
| Frame to the DSP | `move.b`, `ext.w`, no bound. S = table[type]: 6 and 7 give 0 (no filter); 16..31 read other data, S of 7 or more, so no stage and no handler | [V] bytes (148), [D] |
| Page of the filter | Accessor `type <= 5` unsigned, else the row of the last stock machine; its three knobs get no slot and do nothing | [V] (148) |
| Picture of the curve | No curve; envelope graph and page dots are drawn | [V] (148) |
| Name in the list | "ERROR"; the list has no entry for it | [D] |

So a value outside 0..5 is cut at one rule, the loader bound (DT2 0x400db484, DN2 0x400dd420, `move.b #7`), which every load path above uses. It is replaced on the DSP path only by what the design sends (6 or 7). **[O]** The converters of older record versions (DT2 401c75be, 401c76e0, 401c7802) and SysEx import were not read; records of version 3 go to the loader as they are.
