# Words 29 and 30 as two more values of a track (DT2 1.17)

Marks as in AGENTS.md. Emulator only (DSP mode `link`), one temporary device test, not committed. Extends findings 196 and 200. SHOT on track 3, a stock SAMPLE track on track 1.

## The gate

`vector_191_handler` (0x4002dd0c) splits word 28 (sample number) into words 29 and 30 of its working copy before the LFO tick and rebuilds 28 from them after it, when `FUN_4002dcee(track)` is nonzero. **[D]** The function is "this track is no MIDI track" (mask 0x800047c0, from kit +0x552e). **[D]** (decompile). The note functions 0x401200f2 and 0x401204ec also call it, so the function itself must not be patched; only the two sites of the handler. **[D]**

The probe replaced, at 0x4002e8d8 and 0x4002e96e, the six bytes `move.l Dn,-(sp); jsr (A3); addq.l #4,sp` by a `jsr` to a stub in free RAM that answers 0 for track 3. Code pokes need `mem.cf.write`: after `mem.cf.poke` the run ended in an access error. **[D]**

## Measured **[D]**

| Fact | Result |
| --- | --- |
| Without the patch, words 29/30 = 0x1200/0x3400 in the Sound | the frame (+0xe2, +0xe4) holds the split of word 28 |
| With the patch | the frame no longer holds the split |
| A poke of the Sound object | does not reach the frame, not even after a TRIG key; a project load does |
| Project save and load | 0x1200/0x3400 come back and are in the frame |
| LFO1 with destination 29 (Sound words written, project loaded) | the frame word at +0xe2 sweeps (0x1767 to 0x7f00) |
| Stock track 1 with the patch installed | its frame words stay the split of its word 28 |
| Change to a stock machine | words 29 and 30 become 0 |
| SHOT after a chosen sample, and saved and loaded | words 29 and 30 are 0 |

## Open **[O]**

- A p-lock and live recording on 29 or 30 of such a track; copy and paste of a track and a pattern; a new sample on the stock track with the patch installed.
- Other readers of words 28 to 30 (sample loading, the borrowed pool slots, the picker, slices).
- A parameter row cannot name word 29 or 30: `core/rows` (flashed) makes the index as `25 + slot + (slot >> 2) * 2`. A knob for them needs that rule changed. The machine row has fields for knob positions only, so default fill and the LFO destination list do not see such a parameter.

## Words 69 and 70

They are the FX send amounts of the track already (findings 64 and 244). The frame does not carry them (finding 64), and a saved p-lock lane for them comes back as word 0 or 1 (finding 196). **[D]**
