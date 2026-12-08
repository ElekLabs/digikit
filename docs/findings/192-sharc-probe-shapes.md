# 191: SHARC probe shapes, cost per instruction shape

`test/sharc-shapes` (`tests/fixtures/modules/sharc-shapes`, [SHARC shapes](../INSTRUMENTATION.md#sharc-shapes)) runs one instruction or
loop shape per value of its PROBE parameter. This file holds what each shape costs on the rig and on the emulator, and what the SHARC
fast tier does with it (2026-12-09, emulator on DT2 1.17 and DN2 1.12, plain core, no fast PGO profile: `module:cost` printed "plain
(no fresh PGO profile)", keys `7b5a9afc...` DT2 and `d4185c49...` DN2). Every number is [D]: one run per probe.

Marks: **[D]** measured or read once. Nothing here is [V]. No device run is part of this finding.

## Method

- **Rig [D]**: `node tools/devtools/rig_profile.ts test/sharc-shapes --device DEV --param probe=VALUE*256`, instructions of the generated core
  per steady block (32 frames, one voice, note 60), the whole block: the rig's runtime adapter is in the count, so `idle` (probe 0) is the
  floor and a shape's own cost is its row minus `idle`. The output of every shape is pinned by `tests/shapes.rig.test.ts` on both devices.
- **Emulator [D]**: `mise run module:cost -- test/sharc-shapes --device DEV --emu --profile tests/fixtures/modules/sharc-shapes/calibration.profile.toml`
  (one daemon built with `sharc-profile`, one case per value, `set-param` on PROBE, a held note, a 5 s capture window, `--emu-window`).
  Columns: the module's DSP row (`dsp_rows`, instructions per block), the instructions credited to the module by address (load table and
  address map), and the fast-tier report of the window (`sharc.tier_report`). A root is "of the module" when its pc is in the module's SHARC
  range (`dsp_base` of the load table plus the address map); `calls` and `insns` of a root count since the daemon started, so the share
  below uses the difference to the previous case's report (it includes the warm-up and the reset, about 1.5 windows): fast-tier share =
  instructions retired by the module's `built` roots per render call over the row per voice. It is an estimate; `exit at` counts and
  `refused` reasons are the window's own. The tier report counts declines (`declined_*`) in the window: **none occurred in any probe**.
- **Device [O]**: the same profile with `--port`; cycles per block. Not run here.

## Reading the tables

- The emulator row equals the rig count minus the adapter on both devices (row minus 103 equals rig minus the `idle` floor, for example
  `mac` 721 - 103 = 618 = 1641 - 1023): the instruction counts agree; the finding is about which tier ran them.
- **DN2 stacks voices [O]**: the profile's cases leave their note's voice running on DN2 (a voice of this module never ends and the stock
  machine put back by the teardown does not free it), so case N holds N voices and the raw row is N times the single voice (probe 9: 10
  voices, 17,622). The tables divide by the voice count (the row ratio to DT2, which holds one voice: DT2 has one voice per track and each
  note retriggers it); the exit counts are per voice and block. The per-voice rows of the two devices are identical, as the code is. Fix for a
  later run: wait for the release or restart the module between cases.
- **Credited by address** is the module's share of the row; the gap (14 to 65 instructions per block, 334 on `ind`) is code the load table
  and the address map do not attribute (the `idle` row has 14 outside the map; `ind` jumps through a table into code the map lists, so its gap
  is [O]).
- The stock firmware's DSP dominates the window: `stock` is 0 module instructions, and the module is under 1 % of the counted
  instructions (DT2).

## DT2 1.17

| PROBE | shape | rig (insns/block) | emu row (per voice) | credited by address | fast-tier share of its insns | refused roots touched | exits per block (kernel left: kind at site, count) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `idle` | 1023 | 103 | 89 | 86 % | none | only the return to the runtime |
| 1 | `mac` | 1641 | 721 | 656 | 92 % | p_mac+27 | guard at p_mac+27 1/blk; exit at p_mac+30 1/blk |
| 2 | `imm` | 2058 | 1138 | 1124 | 97 % | none | only the return to the runtime |
| 3 | `cnt` | 1511 | 591 | 534 | 100 % | p_cnt+24 | edge at p_cnt+0 1/blk; stop at p_cnt+24 1/blk; exit at p_cnt+27 1/blk |
| 4 | `br` | 1578 | 658 | 644 | 98 % | none | only the return to the runtime |
| 5 | `brd` | 1677 | 757 | 743 | 97 % | none | only the return to the runtime |
| 6 | `simd` | 1297 | 377 | 363 | 100 % | none | only the return to the runtime |
| 7 | `abs` | 1496 | 576 | 562 | 19 % | p_abs+22 | stop at p_abs+2 1/blk; stop at p_abs+16 1/blk |
| 8 | `mr` | 1535 | 615 | 601 | 18 % | p_mr+15, p_mr+27 | stop at p_mr+6 1/blk; stop at p_mr+21 1/blk |
| 9 | `alu` | 2682 | 1762 | 1748 | 94 % | none | only the return to the runtime |
| 10 | `call` | 1725 | 805 | 788 | 68 % | h1+5, h2+0, p_call+19 | call at h1+2 64/blk; edge at p_call+19 63/blk; call at p_call+19 1/blk |
| 11 | `ind` | 2113 | 1193 | 859 | 80 % | h3+0 | stop at ind_t+7 64/blk; ret at ind_l+9 63/blk; ret at ind_l+9 1/blk |
| 12 | `den` | 1603 | 683 | 669 | 37 % | p_den+20, p_den+23 | guard at p_den+23 1/blk |
| 13 | `cond` | 1927 | 1007 | 993 | 95 % | none | only the return to the runtime |

## DN2 1.12 (per voice; raw row in brackets)

| PROBE | shape | rig (insns/block) | emu row (per voice) | credited by address | fast-tier share of its insns | refused roots touched | exits per block (kernel left: kind at site, count) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `idle` | 1189 | 103 | 89 | 86 % | none | only the return to the runtime |
| 1 | `mac` | 1807 | 721 (x2 voices: 1442) | 656 | 96 % | p_mac+27 | guard at p_mac+27 1/blk; exit at p_mac+30 1/blk |
| 2 | `imm` | 2224 | 1138 (x3 voices: 3414) | 1124 | 97 % | none | only the return to the runtime |
| 3 | `cnt` | 1677 | 591 (x4 voices: 2364) | 534 | 100 % | p_cnt+24 | edge at p_cnt+0 1/blk; stop at p_cnt+24 1/blk; exit at p_cnt+27 1/blk |
| 4 | `br` | 1744 | 658 (x5 voices: 3290) | 644 | 98 % | none | only the return to the runtime |
| 5 | `brd` | 1843 | 757 (x6 voices: 4543) | 743 | 98 % | none | only the return to the runtime |
| 6 | `simd` | 1463 | 377 (x7 voices: 2639) | 363 | 100 % | none | only the return to the runtime |
| 7 | `abs` | 1662 | 576 (x8 voices: 4609) | 562 | 18 % | p_abs+22 | stop at p_abs+2 1/blk; stop at p_abs+16 1/blk |
| 8 | `mr` | 1701 | 615 (x9 voices: 5536) | 601 | 18 % | p_mr+15, p_mr+27 | stop at p_mr+6 1/blk; stop at p_mr+21 1/blk |
| 9 | `alu` | 2848 | 1762 (x10 voices: 17622) | 1748 | 95 % | none | only the return to the runtime |
| 10 | `call` | 1891 | 805 (x11 voices: 8856) | 788 | 68 % | h1+5, h2+0, p_call+19 | call at h1+2 64/blk; edge at p_call+19 63/blk; call at p_call+19 1/blk |
| 11 | `ind` | 2279 | 1193 (x12 voices: 14318) | 859 | 81 % | h3+0 | stop at ind_t+7 64/blk; ret at ind_l+9 63/blk; ret at ind_l+9 1/blk |
| 12 | `den` | 1769 | 683 (x13 voices: 8880) | 669 | 24 % | p_den+20, p_den+23 | guard at p_den+23 1/blk |
| 13 | `cond` | 2093 | 1007 (x14 voices: 14100) | 993 | 95 % | none | only the return to the runtime |

## The whole DSP per window

Counted instructions of the whole DSP (stock firmware included) in the capture window, fast / block / interpreted tier, per cent (the module
adds under 1 % on DT2, more on DN2 where case N holds N voices):

- DT2: stock:5/94/1 | 0:8/91/1 | 1:8/91/1 | 2:8/91/1 | 3:8/91/1 | 4:8/91/1 | 5:8/91/1 | 6:8/91/1 | 7:8/91/1 | 8:8/91/1 | 9:8/91/1 | 10:8/91/1 | 11:8/91/1 | 12:8/91/1 | 13:8/91/1
- DN2: stock:58/42/1 | 0:57/43/1 | 1:56/43/1 | 2:55/44/1 | 3:54/45/1 | 4:53/46/1 | 5:52/47/1 | 6:51/48/1 | 7:48/49/3 | 8:46/50/3 | 9:49/49/2 | 10:44/53/3 | 11:43/54/3 | 12:38/56/6 | 13:41/57/2

The two devices differ by far more than any probe does: on DT2 the stock DSP runs 91 to 94 % of its instructions in the block tier and
5 to 8 % in the fast tier; on DN2 41 to 58 % are fast. The module-level shapes below are the same on both.

## Fast-tier report of the whole DSP (probe 9 window)

DT2: 544 roots, 169 built, 356 refused, 19 untried. DN2: 791 roots, 195 built, 564 refused, 32 untried. Refusal reasons, DT2 / DN2 roots:
`14a: normal-word address outside the plain range` 186 / 333; `chased entry retires few instructions` 84 / 184; `6b_shiftimm opcode
0x19` 16 / 15; `20a` 12 / 1; `7d` 6 / 0; `2a_short: MR data move` 5 / 13; `2a_short: compute cu=2 opcode=0x40` 4 / 2; `5b_move register
code 105 outside R/I/M` 4 / 2; `18a: MODE1 write with the bank model` 0 / 1. These counts are of the roots, not of the instructions they would cover.

## Ranked emulator problems the probes expose

Sites are in `packages/emulator/sharc/src/fast`; hypotheses are [O] until a fix is measured. Ranked by the instructions of a probe
that leave the fast tier and by the roots refused on the stock image.

1. **Absolute `DM(addr)` accesses are refused at entry.** `abs` runs 19 % (DT2) and 18 % (DN2) in the fast tier: the kernel stops
   at `p_abs+2` and `p_abs+16` every block and the 96-iteration loop (about 480 of 576 instructions) runs in the block tier. 186 (DT2)
   and 333 (DN2) stock roots are refused for the same reason. Site: `lower/gen_forms.rs:13483` to `:13510` (the `Type14a`
   normal-word address check; generated, from the lowering of `tools/sharc_dev/sharc_transpile`), reached through `cfg.rs:734`. Hypothesis:
   the check only admits addresses in the external-memory window and refuses every other direct normal-word address (the module's data
   sits elsewhere), though both are plain loads and stores.
2. **A chased entry is dropped for good after 64 short calls.** After a stop the engine makes a root at the next pc; if its first 64
   calls retire fewer than 3 instructions each it is refused (`chased entry retires few instructions`). It hits `abs` (+22), `mr`
   (+15, +27), `call` (`h1+5`, `h2`, +19), `ind` (`h3`), `den` (+20, +23), `cnt` and `mac`; 84 (DT2) and 184 (DN2) stock roots.
   Each is a place where the interpreter takes over for the rest of the routine. Site: `mod.rs:1809` to `:1814` with `CHASE_TRIAL`
   and `CHASE_MIN_INSNS` at `mod.rs:529` and `:530`. Hypothesis: the rule judges the entry stub, not the loop that follows it; a
   stub that falls into a long loop through the interpreter's DO-loop setup looks short.
3. **MR (multiplier result register) forms stop the kernel.** `mr` runs 18 % fast: it stops at `p_mr+6` and `p_mr+21` (the `MRF = 0`
   and the saturating `SAT MRF (SI)` reads) and the 128-iteration `MRF += R*R (SSI)` loop (512 of 615 instructions) runs in the
   block tier. 5 (DT2) and 13 (DN2) stock roots refused with `MR data move`, 4 and 2 with `compute cu=2 opcode=0x40`. Site:
   `lower/move_misc.rs:66` (`refuse("MR data move")`), `compute_full` there. Hypothesis: `MRF`/`MRB` moves and the integer
   multiply-accumulate with the SSI variant are not lowered at all, so any loop that holds one is not entered.
4. **Every call, return and indirect jump leaves the kernel.** `call` (68 %) leaves 64 times per block through `call` and `edge`
   exits (`h1+2`, `p_call+19`, 3 instructions of work between exits); `ind` (80 %) stops 64 times per block at `ind_t+7` and
   returns dynamically at `ind_l+9` 63 times. Site: `cfg.rs:412` to `:446` (`call_ok`, `Stop("call")`, `"indirect jump shape"`)
   and `mod.rs:1781` to `:1805` (dynamic exits, `dyn_flat`). Hypothesis: a call is a region boundary and the callee is its own
   root, so a helper called in a loop pays an exit and a dispatch per call; the cost is one kernel entry per three instructions.
5. **A denormal operand exits before the instruction.** `den` runs 37 % (DT2) and 24 % (DN2) fast: the kernel guards out at `p_den+23`
   once per block and the 96-iteration loop with a denormal operand (about 430 of 683 instructions) runs in the block tier. Site:
   `lower/float_alu.rs:8` to `:11` (`rd_f_op` leaves for a nonzero denormal operand), and the guard at `lower/mod.rs:900`.
   Hypothesis: the exit is correct but permanent for the root: a loop that keeps a denormal in a register never re-enters.
6. **On DT2 the stock DSP is mostly block tier (91 to 94 %), on DN2 41 to 58 %.** Not a probe result, but the same refusals
   (items 1 and 2) account for 186 + 84 of the 356 DT2 refusals. Site: as 1 and 2.

Not a problem here: the plain float loops (`mac`, `imm`, `cnt`, `br`, `brd`, `simd`, `alu`, `cond`) run 92 to 100 % in the fast tier and
retire at the rig's instruction count; delayed and non-delayed branch loops and SIMD cost nothing extra.

## Open

- [O] The device column (cycles per block of each probe on a Digitakt II and a Digitone II) is not measured.
- [O] `ind` credits 859 of its 1,193 instructions by address (DT2): the missing 334 per block are not attributed to the module.
- [O] PGO core: this run used the plain core; a run on the PGO core could change the shares of items 3 to 5.
