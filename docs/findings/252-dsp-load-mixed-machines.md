# 252. DSP load with our machine on some tracks: the stock engine a slot saves (DN2 1.12, DT2 1.17)

Question: the runtime refuses a selection when `max(voice cost) x 16 + effects > DSP_HEADROOM` ([sdk plan](../plans/sdk.md) "Voice rule"). The headroom is
what is left beside the stock load, but a slot that holds our machine runs no stock engine. Is the replaced voice counted twice? Measurement only: no
budget, rule or product code changes in the measurement. Marks: **[D]** measured once here; **[O]** open. No **[V]**. Every figure is from the emulator, in SHARC+
instructions per DSP block. **None is a device figure.**

## Method [D]

A `sharc-profile` daemon (`verify_build profile-daemon`), started by `dk:dev digikit/debug,digikit/pluck --dsp sharc` with `SHARC_AOT=0`,
`SHARC_FAST_REGIONS=`, `SHARC_BLOCKTRANS=` (interpreter only, so a per-PC count is exact and the count at an engine's entry PC is its calls).
`sharc.profile` was read before and after `step` windows of 150 blocks of emulated time; the difference divided by the DSP blocks is the load. Single blocks
were read the same way with one-block steps. Track machines were set with the debug module's SETUP. The 16 tracks were played with the TRIG keys
(in the factory project, MIDI notes on channels 9 and 11 to 16 started no voice). The slot machine types were read back from the DSP frame copy. Our
machine is `digikit/pluck` (SHOT needs a sample pool and was not measured). Stock DT2 tracks had no sample loaded. The images are patched: runtime,
`core/dsp-voice`, debug module and pluck loaded, no effect. The scripts were temporary and are not committed.

## Loads [D]

| Case (16 tracks, all playing unless stated) | DN2 1.12 | DT2 1.17 |
| --- | ---: | ---: |
| all stock, idle (DN2: FM TONE) | 337,993 | 205,100 |
| all stock | 338,162 | 203,849 |
| all PLUCK, after the notes ended (still ringing) | 186,632 | 230,849 |
| all PLUCK, long after | 165,273 | 213,054 |
| all PLUCK | 192,590 | 235,013 |
| 8 PLUCK and 8 stock | 265,411 | 219,469 |
| DN2 all WAVETONE | 299,090 (released 300,420) | |
| DN2 all FM DRUM | 291,463 (released 291,289) | |
| DN2 all SWARMER | 302,860 (released 302,680) | |

- "All PLUCK, idle" before any note does not exist: a slot takes a machine type only at a trig (below).
- Mixed is linear: the mean of the two 16-track loads is 265,376 (DN2) and 219,431 (DT2), 35 and 38 from the measured values.
- **FM TONE is the most expensive stock engine** of the DN2, by 35,000 to 47,000 instructions a block over 16 slots. A stock baseline of 16 FM TONE
  voices therefore covers the other three.

## Per slot (DN2) and per track (DT2) [D]

| | DN2 | DT2 |
| --- | ---: | ---: |
| stock engine a slot of ours does not run | 11,122 | 313 |
| pluck and adapter code in its place | 2,024 | 2,260 |
| net change against stock | -9,098 | +1,948 |
| rig: pluck, one voice, steady | 905 | 905 |
| rig: adapter around one voice, block hook included | 1,287 | 1,139 |
| `machines.voice_cost` of pluck (`module.toml`) | 2,068 | 1,902 |

"Code in its place" is the count at the PCs that only the PLUCK case runs; "engine not run" is the measured difference plus that count. The split between
pluck and adapter inside the in-place figure was not made; it agrees with the rig sum within 8% (DN2) and 11% (DT2).

- On the DN2 the reading of the program holds: a slot of our type calls no FM oscillator and no FM TONE engine (16 calls of `0x1c54c7` a block become 0),
  and the decimator `0xb826c8` falls from 15,822 to 1,758. The filter, amplitude and track chain functions count the same as in stock.
- On the DT2 an empty sample voice costs almost nothing (the renderer `0x1c4ecf` runs 94 instructions a voice; a track has two voices), so there is little
  to save. A voice that plays a sample costs more (finding 06: about 2,400 for one card sample) **[O]** (not measured here).
- `machines.voice_cost` is the module's own instructions. It does **not** contain the adapter ([`budget.rs`](../../packages/dkprof/src/budget.rs),
  `check_machine`; `module:cost` prints the adapter apart).
- The cost of a slot with no engine at all was not separated: no stock machine that takes a slot runs without one.

## Transitions [D]

- Changing a track's machine by hand does not change any slot (DN2) or track (DT2) type. A held stock note goes on in the stock engine, through its
  release and after: the load stays equal to stock (338,148 against 338,167; 203,950 against 203,949). The type changes at the next trig. The same holds
  in the other direction.
- No slot runs both. A slot runs the engine of its type. On the DN2 a stock note still releasing in one slot and our new note in another run side by side,
  each counted once. On the DT2 the type is per track, so a new trig ends the old engine for that track.
- After its note ended a slot of ours keeps its type and keeps running: the load falls by 372 a slot (DN2) and 260 (DT2) at once, and by 1,708 and 1,372
  once pluck has stopped computing. The adapter still runs.
- Sixteen trigs sent together did not start in one block: on the DN2 the slots changed type over successive blocks, about one a block. The largest single
  block seen with 16 notes starting was 201,235 (DN2, from a steady 192,590) and 245,539 (DT2, from 235,013); DN2 shows spikes of the same size about every
  fourth block with no note starting. All stock: 339,523 (DN2) and 206,707 (DT2). A true 16-note block was not produced **[O]**.
- Not tried: a pattern change, and a preset (sound) lock on a step that changes the machine. Both change the type at a trig, like the cases above **[O]**.

## Does `load = stock_busy + 16 x max(0, ours + adapter - replaced) + effects` predict it?

Inputs: `stock_busy` 334,529 (DN2) and 208,640 (DT2) from `devices/cycle-factors.json`; ours + adapter from the rig (2,192 and 2,044); replaced from the
table above (11,122 and 313). No effects. Error is formula minus measured: positive is on the safe side.

| Case | DN2 formula | DN2 error | DT2 formula | DT2 error |
| --- | ---: | ---: | ---: | ---: |
| all stock | 334,529 | -3,633 | 208,640 | +4,791 |
| 8 and 8 | 334,529 | +69,118 | 222,488 | +3,019 |
| all PLUCK | 334,529 | +141,939 | 236,336 | +1,323 |

Without the `max(0, ...)` the DN2 gives 191,649 for all PLUCK (error -941) and 263,089 for 8 and 8 (error -2,322).

It says too little in these cases:

- The all-stock DN2: the patched image with the runtime and the debug module loaded is 3,633 above `stock_busy` (and 4,637 above the unpatched 333,525 of
  [finding 231](231-headroom.md)). `stock_busy` has no term for the runtime's own hooks.
- The DT2 with a credit larger than what the replaced voice really costs. With no sample on the track the saving is 313, not the cost of a playing voice.
  A credit of 2,400 (finding 06) would give 202,944 for all PLUCK against 235,013 measured, 32,069 too little. On the DT2 a fixed credit is not safe.
- A block in which notes start: the steady formula does not hold it. The budget checks the note-on block apart.

## Instructions against cycles [O]

A credit in instructions is not the same credit in cycles. [Finding 157](157-device-emulator-calibration.md), on a real DN2, gives 1.01 to 2.69 cycles per
emulator instruction by kind of code (ALU 1.01, memory 2.69). With `x` for ours plus adapter and `R` for the engine saved, the credit is safe in cycles
only while `x x f_ours <= R x f_fm`. At the worst pair (`f_ours` 2.69, `f_fm` 1.01) that is `x <= 0.375 R`, about 4,200 a slot on the DN2. Pluck (2,192)
is inside it; a module near 4,000 (SHOT, `voice_cost` 2,646 plus adapter) is at the edge; a module near the per-voice budget (5,799) is outside it. The factor
of the FM engine and of our code is not known. So a credit should not convert both sides with the one "high" factor (DN2 1.326): ours at its high bound, the
saved engine at its low bound.

### What the owner can measure on a real DN2

The firmware's HEALTH event carries the DSP load (average and largest, in percent of a block; one every ten seconds).

1. `mise run transfer -- install digikit/debug digikit/pluck --port "Digitone II" --restart`.
2. New project. All 16 tracks FM TONE. One trig on every track on step 1, long notes. Play.
3. `mise run dk:log -- --port "Digitone II" follow`. Wait for three HEALTH lines and note DSP average and largest.
4. Set all 16 tracks to PLUCK. Play the same pattern. Note three lines again.
5. Repeat with 8 and 8.

Cycles saved per block = (load at step 2 - load at step 4) / 100 x 666,667. The emulator saves 145,572 instructions for the same change. Their ratio is the
factor of the credit; below 1.0 means a credit in instructions is too large. **[O]**: not run here, and the HEALTH line was not checked on a device in
this work.

## The rule that uses it (2026-12-30)

The selection rule is now `16 x max(0, voice cost + adapter - replaced) + effects <= headroom` ([sdk plan](../plans/sdk.md) "Voice rule"), with
`adapter` 1,287 (DN2) and 1,139 (DT2) and `replaced` 11,122 x 1.01 / 1.326 = 8,471 (DN2) and 0 (DT2), from `devices/cycle-factors.json`. Ours is converted
at the headroom's high factor and the saved engine at its low one. The DN2 values are emulator counts: the check on a real DN2 above is still **[O]**.

- On the DN2 none of our machines now adds load (the dearest claim, 5,684, plus 1,287 is under 8,471). On the DT2 each voice adds 1,139 more than before.
- With our machines, alone or with both of our effects, nothing that fitted before is refused on either device (computed from the `module.toml` claims).

## A measured factor for our own code [O]

The rule counts our instructions at the headroom's "high" factor (1.326 DN2, 1.406 DT2) and credits the saved engine at the low one. Finding 157 gives up
to 2.69 cycles an instruction. By hand, 16 voices at the DN2 ceiling of 12,983 are 90 percent of a block at 1.47 and 132 percent at 2.69. The DSP load of
16 SHOT voices on a real DN2 decides. Nothing below is built.

Where the factor would enter, in one place: a value `own` of our machine code per device beside `high` in `devices/cycle-factors.json`, taken by
`DeviceCost::voice_terms` into `VoiceTerms`, whose `claim` becomes `max(0, (cost + adapter) x own / high - replaced)` and whose `ceiling` is its inverse.
The ledger, the menu, `patchkit fit` and `module:check` follow. A factor on our cost changes the formula, so the report needs the factor too: the
offset on `core.dsp_cost` cannot say it. A lower ceiling alone would
refuse only what `module:check` measures and leave the device's count as it is.

What a voice would claim (the dearest claim counts for all 16 voices; `tb303` is a DT2 module):

| Machine | DN2 now | DN2 1.47 | DN2 2.0 | DT2 now | DT2 1.47 | DT2 2.0 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| pluck | 0 | 0 | 0 | 3,041 | 3,178 | 4,324 |
| shot | 0 | 0 | 0 | 3,748 | 3,917 | 5,329 |
| bd | 0 | 0 | 326 | 5,517 | 5,765 | 7,844 |
| pd | 0 | 0 | 1,593 | 6,357 | 6,643 | 9,039 |
| analog | 0 | 0 | 2,042 | 6,655 | 6,955 | 9,463 |
| tb303 | | | | 9,146 | 9,558 | 13,005 |
| ceiling of a machine's own cost | 12,983 | 11,585 | 8,174 | 11,001 | 10,476 | 7,398 |

Claims are computed from the `module.toml` costs of 2026-12-30. A claim of up to 5,799 (DN2) or 12,140 (DT2) fits an empty device, so at 2.0 only
`tb303` on the DT2 would be refused. SHOT's cost is changing in other work.

## The adapter after it reads by the places of the row [D]

**[C]** The adapter of the rule is now 1,318 (DN2) and 1,415 (DT2), not 1,287 and 1,139: the dispatch code reads each parameter from the place the voice row
names (row word 14), and it is measured with a machine of the most parameters. Same method as above (block hook and call of one steady block on the rig, less
PLUCK's own 905): DN2 2,092 + 131 - 905, DT2 2,169 + 151 - 905. The old code gave 1,287 and 1,139 again by this method. Most of the DT2 step is the three
more parameters it now reads for an eight-parameter machine (about 73 instructions each); the place lookup itself is about 15 a parameter.
