# 231. How much room there is: stock load by stage, the cost of our parts, ColdFire memory (DT2 1.17, DN2 1.12)

Steps 2, 3 and 5 of section 7 of [signal-path](../design/signal-path.md). Everything here is on the emulator: **no figure is a device figure.** Unit: emulator
instructions per DSP block (one instruction per cycle, so 666,667 per block at 1 GHz and 1500 blocks a second). No device calibration exists
(`devices/calibration/` holds only profiles, no fitted `dk.calibration/1`), so cycles are not given as measured; where a cycle figure appears it uses the model
factors of `devices/cycle-factors.json` (DT2 nominal 1.134, high 1.407; DN2 nominal 1.138, high 1.326), which come from the manuals' cycle tables and are
the same "nominal and high bound" as finding 06. Marks: **[D]** measured or read once here, **[O]** open, **[C]** corrects an earlier claim. No **[V]**.
Measured on main `6df942c6dc` (the later fast-forward to `a1e4911ac9` changed no DSP code). The DSP core of the emulator for 1.17 is the one generated from the
1.16 DSP blob, which is byte-identical to 1.17's (finding 53); likewise 1.11 and 1.12.

## 1. Stock load by stage (step 2)

How: a daemon with `sharc-profile`, stock firmware, no module, no card, DSP mode `sharc` (the audio cost is the subject), `wb profile record --cpu sharc`
over 2,600 to 5,000 blocks, then the per-PC counts mapped to functions with sharcdb (`out/sharcdb/dt2-1.17.sqlite`, `dn2-1.12.sqlite`) and summed by stage with a
scratch script (`out/runs/headroom/scratch/stage_sum.py` and the `*_rules.json`; not committed: the committed form is built,
`wb profile report FILE --stages dt2-1.17`, see [stage-profile](../design/stage-profile.md)). The SHARC profile credits a dispatch whole to its entry PC (INSTRUMENTATION "DSP profile"), so a count is right
to the function that holds the entry. `wb profile report` itself prints only unnamed functions for stock code; it agrees with the totals below
(DT2 209,194.5 per block, DN2 333,525.0).

```sh
uv run python -m tools.devtools.verify_build profile-daemon --device dt2,dn2 --env-out out/runs/headroom/pd-env.json
D=out/runs/headroom/dt2   # and dn2 with Digitone_II_OS1.12.syx
uv run python -m tools.emulator.native_emu --daemon --sharc-profile firmware/Digitakt_II_OS1.17.syx --run-dir $D --free
node tools/devtools/wb.mjs profile record --cpu sharc --seconds 10 --run-dir $D --out $D/idle.profile.json     # idle
# busy: tools.control.digi_client --run-dir $D tap 18 (keyboard mode), call input.button button=N down=true for N = 25..40, then record again
mise run wasm:dkprof; node tools/devtools/wb.mjs profile report $D/idle.profile.json --top 40
python3 out/runs/headroom/scratch/stage_sum.py $D/idle.profile.json out/sharcdb/dt2-1.17.sqlite dt2-1.17 out/runs/headroom/scratch/dt2_rules.json
```

**Digitakt II 1.17**, per block, no module. Idle and "busy" (all 16 trig keys held in keyboard mode, 3,400 blocks) are equal to 2 instructions (209,195 and 209,197) **[D]**.

| Stage | Instructions per block | Share of load | Share of block | Functions (DT2 sw addresses) | Mark |
| --- | ---: | ---: | ---: | --- | --- |
| frame in | 23,333 | 11.2% | 3.50% | orchestrator `1c2b24` (frame copies, 16,478), per-track unpack `1c24e9` (6,454), `1c29fd`, `1c238a` | role [D] (finding 53), split [D] |
| voice | 35,609 | 17.0% | 5.34% | voice-loop driver `1c642a` (16,465, with its dispatch tables), sample setter `1c4afe` (15,676), voice renderer `1c4ecf` (3,468) | [D] (findings 53, 114, 189) |
| filter | 25,386 | 12.1% | 3.81% | default filter type 1: coefficients `1cd906` (11,787), process `1cdbb2` (13,599) | [D] roles (finding 148); that the default type is 1 is **[O]** |
| voice chain | 43,479 | 20.8% | 6.52% | saturator `1cb3d8` (18,035; 2 of its 34 calls are the master's), `1cbc44` (9,938), SRR `1cdecb` (6,518), level `1cdd8b` (5,388), pan `1c71ec` (3,600) | names [D] (finding 53); `1cbc44` is a guess (an envelope or LFO: a jump from `1cbb57`, 310 instructions a call, about 30 calls a block) |
| sends and FX | 40,722 | 19.5% | 6.11% | sends driver `1c18a6` (3,807); chorus `b82680`, `b8245d`, `b8235f` (14,663); reverb `b80fd0`, `b8063e`, `b8055d`, `b80314` (15,272); delay `b820b1`, `b819bd`, `b81896`, `b81baf`, `b81f28` (5,674); `b88ef4` (1,306) | driver [D], FX names from finding 53; which unit is which is a guess ([O]); `b88ef4` is a guess |
| master | 6,193 | 3.0% | 0.93% | master `1c207b` (2,550), dynamics tree `b828f7`, `1cc44e` (2,713) | [D] (finding 53) |
| post and output | 11,757 | 5.6% | 1.76% | post-master `1c14e7` (2,693), ring pack `1c28b5` (8,109), block handler `1c74cd` (955) | role "probably USB out" is **[O]** (finding 53) |
| shared maths | 20,079 | 9.6% | 3.01% | powf `1c0d68` (15,074; 198 calls a block, called by the voice code and the master), divide `1c06ba`, `1c0c3f`, `1c0b1d`, `1c0e99` | split between stages not known ([O]) |
| unassigned | 2,637 | 1.3% | 0.40% | `1c02a4` (808), `b88200`, `b8853a`, others | not mapped |
| **Total** | **209,195** | 100% | **31.38%** | | |

Room left: 457,472 per block (68.6%) in instructions. With the model factors the load is 35.6% (nominal) to 44.1% (high bound) of the block, room 372,000 to 429,000 cycles **[O]** (model, not
measured). `patchkit budget` (85% of a block at the high bound, stock busy 208,640 from 1.16): 194,244 instructions for modules; our measured stock figure is 0.27% above that constant.

**Digitone II 1.12**, per block, no module. Idle and "busy" (same keys, 4,389 blocks) are equal to the digit (333,525) **[D]**, which means the held keys did not change the DSP work here: see the note below.

| Stage | Instructions per block | Share of load | Share of block | Functions (DN2 sw addresses) | Mark |
| --- | ---: | ---: | ---: | --- | --- |
| frame in | 10,128 | 3.0% | 1.52% | orchestrator `1c2712` (frame copy, unpack, filter converter inline) | [D] |
| voice | 186,974 | 56.1% | 28.05% | driver `1c8ef1` (25,964); FM TONE engine `1c54c7` and `1c57d2` with the oscillators `1c3911` (54,544), `1c37b4` (38,960), `1c35a7` (31,744); decimator `b826c8` (15,282) | [D] (finding 18: the engine runs 16 times a block at 10,411 instructions, 49.8% of the DSP); `b826c8` is the decimator by its place **[O]** |
| filter | 11,892 | 3.6% | 1.78% | `b82342` (10,466), `b82096` (1,424) | [D] roles (finding 148) |
| voice chain | 27,167 | 8.1% | 4.08% | saturator `1cdb56` (17,061), envelope `b80345`, `b80432`, `b80c39`, level `b8251b`, `b8258f` | names [D] (finding 53) |
| sends and FX | 44,186 | 13.2% | 6.63% | sends driver `1c1738` (9,288, with the slot sum), reverb tree `b836ac`, `b82d1a`; chorus `b84d5c`, `b84b39`, `b84a3b`; delay `b8478d`, `b83f72` | driver [D]; FX unit names guessed |
| master | 14,756 | 4.4% | 2.21% | master `1c1f1e` (6,570), `b80c6e`, `1cdc30`, `1c6664` | [D]; `b80c6e` is placed in master by the closure and may belong to the FX |
| post and output | 14,513 | 4.4% | 2.18% | post-master `1c244d` (13,557, includes the USB pack, finding 53), `1c9e76` | [D] |
| shared maths | 20,520 | 6.2% | 3.08% | powf `1c0c76` (18,481), divide `1c06ba`, `b809f2` (small IIR), `b81368` | [D] |
| unassigned | 3,389 | 1.0% | 0.51% | `1c02a4`, `b8a912`, others | not mapped |
| **Total** | **333,525** | 100% | **50.03%** | | |

Room left: 333,142 per block (50.0%). Model factors: 56.9% (nominal) to 66.3% (high) of the block, room 224,000 to 287,000 cycles **[O]**. `patchkit budget`: headroom 92,796 instructions for modules (stock busy 334,529 from 1.11; ours is 0.30% below).

**Note on busy.** Finding 06 measured the extra cost of sounding voices with a card sample: DT2 one voice 211,000 against 208,600 idle (+2,400, +1.2%), 16 keys +0.5%; DN2 chord16 335,003 against 334,500 (+0.15%). The key holds of this run on a stock image with no card did not
change the DSP count at all, so they are an idle repeat and **not** evidence of sounding voices; use finding 06 for "busy". Both devices therefore run at a load that is almost independent of what plays **[D]** (finding 06).
Per-voice facts that bear on step 4 **[D]**: DT2 runs the filter chain on every voice every block (the filter row alone is 12% of the block); DN2 runs the 16 FM engines whether or not a voice sounds (finding 18, "Silent voices").

**Syntakt 1.42, digital side, the peer CPU** (rerun of finding 171, same commands, emulator, no DSP image: the peer has no SHARC): frame handler 86,217 per frame (68.1% of 126,619), outside it 40,402 per frame (31.9%), the largest run 86,225; with four notes 87,123 (68.8%), largest 89,884,
outside 39,496. Equal to finding 171 within 1 instruction. The peer clock is not known, so the share is a model **[O]**.

## 2. The cost of our parts (step 3)

How: the SHARC-only rig (exact instructions per block on the generated core, no emulator, no firmware). `core/fx` is measured with the rig of `packages/sharc-rig-kit` (`FxRig`) through a scratch
script (`out/runs/headroom/scratch/fxcost.mts`, the same set-ups as `runtime/platform/fx/tests/fx-send.rig.test.ts` and `fx-send-slots.rig.test.ts`, the half test effect `_te_half` of `tests/support/fx_effects.s`, about 210 instructions, steady block):

```sh
nice node out/runs/headroom/scratch/fxcost.mts dt2    # and dn2; needs dist/patchkit (nx run patchkit:cli) and DIGI_SHARC_RIG=dist/bin/sharc-rig
mise run module:cost -- digikit/pluck --device dt2    # also digikit/freqshift, digikit/ascend, test/sine; each device; rig only (no --emu)
```

| Item (per block) | DT2 | DN2 | Share of 666,667 (DT2 / DN2) | Note |
| --- | ---: | ---: | ---: | --- |
| master hook, empty chain (no row) | 27 | 27 | 0.004% | the stub, the scan |
| master hook, four free rows | 44 | 44 | 0.007% | about 4 to 5 per free row |
| one master effect row, half test effect | 831 | 831 | 0.12% | the effect about 210; the adapter about 620 |
| send hook, empty chain | 27 | 27 | 0.004% | |
| send hook, one send row, all amounts 0 | 1,335 | 1,599 | 0.20% / 0.24% | the row's effect runs once |
| send row, 1 track (DN2: 1 slot) with an amount | 1,485 | 1,750 | 0.22% / 0.26% | |
| send row, 4 tracks (slots) | 1,935 | 2,203 | 0.29% / 0.33% | |
| send row, 16 tracks (slots) | 3,735 | 4,015 | 0.56% / 0.60% | about 150 per track |
| machine voice, `digikit/pluck` | 905 | 905 | 0.14% | 28.3 per sample; one voice |
| runtime adapter around one machine voice | 1,134 | 1,287 | 0.17% / 0.19% | measured with one voice; whether it grows with the voices is **[O]** |
| machine voice, `test/sine` | 839 | 839 | 0.13% | the adapter 1,059 / 1,212 |
| effect module `digikit/freqshift` (in the effect slot) | 4,132 | 4,132 | 0.62% | adapter 878 |
| effect module `digikit/ascend` | 5,742 | 5,742 | 0.86% | adapter 653 |

Sixteen pluck voices would be 14,480 (2.2% of a block) plus the adapter, and the 16-track send row 3,735 to 4,015 (0.6%): our parts together stay under 4% of a block in these set-ups **[D]**, against a stock load of 31% (DT2) and 50% (DN2). Earlier figures of findings 55, 62 and 67 (empty chain 16, one effect 732, send 1,414 / 3,664) were measured on an older adapter; the adapter has since gained the stats marks and the quick scan, so those figures are **[C]** 11 to 100 instructions short (empty chain 16 now 27, one effect 732 now 831, send 1 track 1,414 now 1,485, 16 tracks 3,664 now 3,735).
The emulator-instruction figures are not cycle figures: the cycles per instruction of the module's own code are not measured on a device **[O]**.

## 3. ColdFire memory on the Digitakt II (step 5)

Read-only: `patchkit apply` and `size` over the committed objects, and one cold boot of the patched and of the stock image on the emulator to read the firmware's heap (no card, no project, no run-time module):

```sh
dist/patchkit/patchkit --root . apply --firmware firmware/Digitakt_II_OS1.17.syx -o out/runs/headroom/pm/dt2.syx --plan out/runs/headroom/pm/dt2.plan.json --addrmap out/runs/headroom/pm/dt2.map.json
dist/patchkit/patchkit --root . size --set device --device dt2 --firmware firmware/Digitakt_II_OS1.17.syx --top 12
uv run python -m tools.emulator.native_emu --daemon --cf-only out/runs/headroom/pm/dt2.syx --run-dir out/runs/headroom/dt2cf --free
python3 out/runs/headroom/scratch/heap.py out/runs/headroom/dt2cf 402b45ac 1206605440   # the buddy free lists (descriptor, finding 100) and DKRT_MEM
```

| Region | Size | Used | Free | Mark |
| --- | ---: | ---: | ---: | --- |
| `cf.expansion` `0x47e8b000-0x47fe0000` (RAM the stock firmware never uses) | 1,396,736 | 523,528 | **873,208** | [D] plan regions |
| of it: runtime object | | 381,872 | | text 135,018, data 7,691, bss 238,160 |
| of it: `core/sample-pool`, `core/ui`, `core/rows` | | 56,676, 29,108, 25,834 | | |
| of it: the other 12 patches (usb, lfo-table, input, dsp-link, dyndsp, fx, health ...) | | 29,670 | | |
| keep range `0x47fe0000-0x47fe1000` (crash record, probe word) | 4,096 | in use | 0 | [D] `memory.toml` |
| firmware heap (32 MiB buddy, `0x44f39c40`) | 33,554,432 | stock 5,434,128 at idle | stock free 28,120,304 | [D] one boot, no card |
| the runtime's claim on that heap | | arena 524,288 (+16-byte guards) takes a 1 MiB buddy block; relay pool 2,560; the package block (606,712 placed with the menu) not yet claimed here (no card) and would take 1 MiB | after the arena: free 27,067,632, largest block 16,777,216 | [D] arena; package [O] |
| SHARC L2 | 1,048,576 | `dsp.l2` region used 531,968 of 922,756 (module area `dsp_area_bytes` 524,288) | 914,564 free below `0x200fa000` (finding 100) | [D] |

- **[C] Finding 161's "51,272 bytes free" is out of date.** The runtime's arena (512 KiB), package block (about 600 KiB) and staging buffer no longer sit in `cf.expansion` as bss; they are claimed from the firmware's heap at boot (`runtime/core/src/rs/src/memory/`, `memory.toml`), so the runtime object's bss fell from 1,092,000 to 238,160 and `cf.expansion` has 873,208 free. The cuts 1 to 3 of finding 161 (a per-device arena, a half-size stage, folding the upload buffer) now buy heap, not expansion.
- What stock leaves unused: the 1.33 MiB expansion region (we use 37%), the 4 KiB keep range, and the firmware heap: 28.1 MB free at idle, but one buddy allocator whose largest free block is 16 MiB and whose stock use grows with the project **[O]** (not measured under load).
- The buddy rounding is the cost to watch: an arena of 524,288 bytes plus guards occupies 1,048,576 on the heap, and the package block likewise. A request of 524,288 bytes in all, guards included (an arena 32 bytes smaller), would fit a 512 KiB block and give back 512 KiB of heap **[O]** (read from the allocator's rounding, not tested).
- Stock Digitakt II also keeps the sample pool (400 MiB of DDR, SHARC side) apart from all of this (finding 100).

## 4. The three largest items, and what is guessed

1. DT2: the voice chain (20.8%), sends and FX (19.5%), the voice and its filter (17.0% and 12.1%). The filter and the whole chain run for silent voices too.
2. DN2: the voice (56.1%): 16 FM engines at about 10,400 instructions each run whether or not a voice sounds, and the oscillator trio alone is 125,000 (37.6%).
3. Both: shared maths (powf: 15,000 on DT2, 18,500 on DN2), then sends and FX (13 to 20%).

Guessed, not decoded: the roles of `1cbc44`, `b88ef4` (DT2) and `b82d1a`, `b80c6e`, `b826c8` (DN2); which FX unit each tree is; that a stage is the whole set of functions listed (closure by call and jump edges of sharcdb, not checked by a second agent); the split of shared maths between stages; that the default filter is type 1.

## 5. What only hardware gives (step 1, one session with each device)

- the stock load per block in real cycles (`PROFILE_DSP` through the debug module, `wb profile calibrate run --profile light` and `heavy`), which replaces the model factors and the "emulator instructions";
- the fitted factor (`calibrate fit`) between the device and these emulator counts, per kind of instruction (`kernels` profile);
- the real maximum block of the stock load (the `max_stock_block_delta`) with a card sample playing, and with all 16 tracks playing;
- the real Syntakt peer clock and the peer frame budget (finding 171);
- the real heap use of stock under a full project (the free-heap figure above is an empty boot), and whether the arena can be requested without the buddy rounding.
