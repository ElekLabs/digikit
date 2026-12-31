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

## Lock, turn, copy **[D]**

A second run pointed SHOT's `START` row at word 29 (encoder E), from the card: the machines service builds the whole row (`lower_param_row`), and the run overwrote its index word after it. So a knob for 29 or 30 needs no flashed change. **[C]** An earlier version of this file said it did; the formula in `core/rows` is for image-compiled rows only.

| Fact | Result |
| --- | --- |
| Knob turn | the Sound word and the frame word follow |
| P-lock on step 9, then play | the frame holds the base value and the locked value in turn |
| Live recording of a turn, knob then turned to 0, play | the recorded values come back |
| Pattern copy, clear, paste | the locks go and come back |
| Track copy, clear, paste | the Sound word goes to 0 and comes back |
| New sample on the stock track beside it | its frame words 29/30 follow word 28 |

The gate hook can come from the card too (next section).

## The gate from the card **[D]**

The machines service gates both sites with card hooks (`cf.machine.hook.sample_split` / `sample_join`, `ports/fw/machine.toml`); no flashed change. Emulator, DSP mode `link`, `loop-words.device.test.ts`: SHOT's LOOP and XFD turned, p-locked and played back, moved by an LFO, saved and loaded, and the track copied, cleared and pasted; the stock sample track beside it kept its split sample number.

- The type byte the frame builder mirrors (0x80003cd0 + 0x9a per track) never holds a run-time type: `FUN_400da514` admits types below 7 to the copy. The gate reads the sound: the one the mirror names (0x8000470c + 4 per track, a sound lock), else the live kit's (kit + 0x34 + 0x450 per track), type at +0xa2.
- A p-locked value stays in the DSP frame after the locked step until the next trig, as for any lock.

## Open **[O]**

- Other readers of words 28 to 30 (sample loading, the borrowed pool slots, the picker, slices).
- LFO destination list and default fill for a parameter on 29 or 30: the machine row has no field for it.

## A change to SHOT, and page binds **[D]**

With 0x1200 and 0x3400 written into words 29 and 30 on each of the seven stock machines, the change to SHOT left both at 0. So a sound starts with 0 there on a change to SHOT too.

A SHOT page can bind a parameter only if the machine's knob list names it (`ck_native`, `services/machines`), else the module fails its load with `E_FORMAT`. A throwaway build that left a bound parameter out of the list failed that way; a sixth parameter as such was not shown to fail. A parameter on word 29 or 30 has no knob position, so this check needs a rule for it.

## Digitone II spare words **[D]**

With today's SHOT, words 26, 27, 43, 46, 62, 63 and 64 of the Sound read 0 fresh and after each of the five stock machines at their defaults. Each of them is a parameter of some stock machine (FM TONE, MIDI and others, parameter table), so a sound whose knob there was turned before the change to SHOT keeps that value.

## Syntakt, words 55 to 69, tracks 1 to 8 (static, nothing written)

- In the peer frame: no. It carries words 17 to 26 and the filter and amp words (finding 173).
- A copy by MAIN into the 7 unused bytes at +0x1a9: open. No writer or reader is known, and the peer host that would read them is flashed.
- Cleared when a sound loads: open.
- Lock lanes saved with the pattern: open. In RAM a step holds 72 words per track (finding 200).

## Words 69 and 70

They are the FX send amounts of the track already (findings 64 and 244). The frame does not carry them (finding 64), and a saved p-lock lane for them comes back as word 0 or 1 (finding 196). **[D]**
