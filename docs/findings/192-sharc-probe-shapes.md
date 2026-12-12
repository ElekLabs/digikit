# 192: SHARC probe shapes, cost per instruction shape

`test/sharc-shapes` (`tests/fixtures/modules/sharc-shapes`, [SHARC shapes](../INSTRUMENTATION.md#sharc-shapes)) runs one instruction or
loop shape per value of its PROBE parameter. This file holds what each shape costs on the rig and on the emulator, and what the SHARC
fast tier does with it (2026-12-09, emulator on DT2 1.17 and DN2 1.12, plain core, no fast PGO profile: `module:cost` printed "plain
(no fresh PGO profile)", key `7b5a9afc...` DT2). Every number is [D]: one run per probe.

Marks: **[D]** measured or read once. Nothing here is [V]. No device run is part of this finding.

## Method

- **Rig [D]**: `node tools/devtools/rig_profile.ts test/sharc-shapes --device DEV --param probe=VALUE*256`, instructions per steady
  block (32 frames, one voice, note 60) that ran in the module's own code (the `test/sharc-shapes` owner line); the runtime adapter is
  counted apart (DT2 1034, DN2 1187 per block). The output of every shape is pinned by `tests/shapes.rig.test.ts` on both devices.
- **Emulator [D]**: `mise run module:cost -- test/sharc-shapes --device DEV --emu --profile tests/fixtures/modules/sharc-shapes/calibration.profile.toml`
  (one daemon built with `sharc-profile`, one case per value, `set-param` on PROBE, a held note, a 5 s capture window, `--emu-window`).
  One voice plays per case on both devices (the rows' `calls` of the window equal its blocks, 7,502 to 7,602 for about 7,580 blocks).
  Columns, all raw counts of the window: the module's DSP row (`dsp_rows`, instructions per block); the instructions credited to the
  module by address (load table and address map); **fast insns per block**, the sum of `insns` over the exits of the module's roots in
  the window (`sharc.tier_report` roots, `exits[].insns`: instructions the kernel retired before leaving) over the window's blocks;
  its share of the row; and the exits of the window per block (`kind at site count/blk`). The return to the runtime is in every
  probe and is not listed. A site is `symbol+offset` in the module's SHARC image (`module.addrmap.json`). The tier report counts
  declines (`declined_*`): **none occurred in any probe**.
- **Device [O]**: the same profile with `--port`; cycles per block. Not run here.

## Reading the tables

- **Rig and emulator agree [D]**: the credited column equals the rig module count wherever the address map covers the code (idle 104,
  `mac` 722, `imm` 1,139, `alu` 1,763, `cond` 1,008, ...). The rows are 14 above (118 for `idle`): code outside the module's map
  (`idle` has no other). The map misses 46 of `cnt`, 3 of `call` and 320 of `ind` (rig 592, 806 and 1,194): `ind` jumps through a
  table into code of the module that the map does not list [O].
- **DT2 and DN2 give the same table [D]**: every row, credited count and exit list is the same on both devices, to one instruction
  (`ind`: 1,001 fast on DT2, 1,002 on DN2). The code is the same and so is the engine's handling of it; the two devices differ in
  what else the DSP runs (see "The whole DSP per window").
- **The voice ends [D]**: the machine returns `DK_DONE` after 10 s (state word 0 counts the samples, cleared at note-on), as the SDK
  template does; a case holds one voice for its 7 s of warm-up and window and the voice is gone before the next case. A probe case's warm-up plus capture window must stay under 10 s: the voice is gone after that. An earlier run
  of this finding left the voice running (the machine returned `DK_OK`) and DN2 stacked N voices in case N: see [C] below.
- The stock firmware's DSP dominates the window: the module is under 1 % of the counted instructions on DT2 and 0.5 % in `cond`.

## DT2 1.17 and DN2 1.12

| PROBE | shape | rig module insns/block | emu row | credited by address | fast insns/block | fast share of row | exits per block (kernel left: kind at site, count) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | `idle` | 104 | 118 | 104 | 104 | 88 % | return only |
| 1 | `mac` | 722 | 736 | 722 | 722 | 98 % | return only |
| 2 | `imm` | 1139 | 1153 | 1139 | 1139 | 99 % | return only |
| 3 | `cnt` | 592 | 606 | 546 | 590 | 97 % | edge at p_cnt+0 1/blk; stop at p_cnt+24 1/blk; exit at p_cnt+27 1/blk |
| 4 | `br` | 659 | 673 | 659 | 659 | 98 % | return only |
| 5 | `brd` | 758 | 772 | 758 | 758 | 98 % | return only |
| 6 | `simd` | 378 | 392 | 378 | 378 | 96 % | return only |
| 7 | `abs` | 577 | 591 | 577 | 92 | 16 % | stop at p_abs+2 1/blk; stop at p_abs+16 1/blk |
| 8 | `mr` | 616 | 630 | 616 | 99 | 16 % | stop at p_mr+6 1/blk; stop at p_mr+21 1/blk |
| 9 | `alu` | 1763 | 1777 | 1763 | 1762 | 99 % | return only |
| 10 | `call` | 806 | 820 | 803 | 487 | 59 % | call at p_call+19 1/blk; call at h1+2 64/blk; edge at p_call+19 63/blk |
| 11 | `ind` | 1194 | 1208 | 874 | 1001 (DN2 1002) | 83 % | ret at ind_l+9 1/blk; stop at ind_t+7 64/blk; ret at ind_l+9 63/blk |
| 12 | `den` | 684 | 698 | 684 | 107 | 15 % | guard at p_den+23 1/blk |
| 13 | `cond` | 1008 | 1022 | 1008 | 1008 | 99 % | return only |

## The whole DSP per window

Counted instructions of the whole DSP (stock firmware included) in the capture window, fast / block / interpreted tier, per cent;
the module is under 1 % of them:

- DT2: stock:5/94/1 | 0:8/91/1 | 1:8/91/1 | 2:8/91/1 | 3:8/91/1 | 4:8/91/1 | 5:8/91/1 | 6:8/91/1 | 7:8/91/1 | 8:8/91/1 | 9:8/91/1 | 10:8/91/1 | 11:8/91/1 | 12:8/91/1 | 13:8/91/1
- DN2: stock:58/42/1 | 0:57/43/1 | 1:56/43/1 | 2:55/44/1 | 3:54/45/1 | 4:53/47/1 | 5:51/48/1 | 6:50/49/1 | 7:48/51/1 | 8:46/52/1 | 9:45/54/1 | 10:42/56/1 | 11:40/58/1 | 12:38/61/2 | 13:35/63/2

The two devices differ by far more than any probe does: on DT2 the stock DSP runs 91 to 94 % of its instructions in the block tier and
5 to 8 % in the fast tier; on DN2 35 to 58 % are fast. On DN2 the fast share falls with the case number (58 to 35 %) while the module's
own rows do not change [O]: the engine's root set on DN2 changes during the run (the report counts 812 roots at the end) and the cause
is not read here.

## Fast-tier report of the whole DSP (probe 13 window, the last of the run)

DT2: 557 roots, 174 built, 366 refused, 17 untried. DN2: 812 roots, 208 built, 575 refused, 29 untried. Refusal reasons, DT2 / DN2 roots:
`14a: normal-word address outside the plain range` 190 / 334 (before the fix of item 1); `chased entry retires few instructions` 89 / 193; `6b_shiftimm opcode
0x19` 16 / 15; `20a` 12 / 1; `7d` 6 / 0; `2a_short: MR data move` 5 / 13; `2a_short: compute cu=2 opcode=0x40` 4 / 2; `5b_move register
code 105 outside R/I/M` 4 / 2; `18a: MODE1 write with the bank model` 0 / 1. These counts are of the roots, not of the instructions they would cover.

## Ranked emulator problems the probes expose

Sites are in `packages/emulator/sharc/src/fast` and name the line that makes the decision; hypotheses are [O] until a fix is measured.
Ranked by the instructions of a probe that leave the fast tier and by the roots refused on the stock image.

1. **Absolute `DM(addr)` accesses are refused at entry.** `abs` retires 92 of its 591 instructions per block in the kernel (16 %): the
   kernel stops at `p_abs+2` and `p_abs+16` every block and the 96-iteration loop runs in the block tier; the module's other abs roots
   (`p_abs+5`, `+8`, `+19`, `+25`, `+28`, `+31`, `+34`) and `cnt` +0 are refused with `normal-word address outside the plain range`;
   190 (DT2) and 334 (DN2) stock roots are refused for the same reason. Decision (before the fix; `g_14a` in `lower/gen_forms.rs`, the generated
   lowering of the 32-bit-address load and store): the address `f1 << 16 | f0` is refused below
   `589824` (0x90000) and from `402653184` (0x18000000) up, and then below `950272` (0xE8000) or above `67108863` (0x3FFFFFF), so
   only 0xE8000 to 0x3FFFFFF passes there (the first entry of `NW_PLAIN`, `glue.rs:363`); the same checks repeat in the branches
   that follow (`:13509`, `:13537`). On the rig the
   module's data sits at byte 0x200a0000 (`place.ts` DATA_BASE), word 0x8028000, inside the window 0x8000000 to 0x8046000 that
   `addressing::normal_word_to_byte` maps (`tests.rs:1157`) and `NW_PLAIN` leaves out. Hypothesis [O]: the same holds on the emulator,
   so a mapped but ordinary address is refused only because the lowering scales plain addresses by 4.
   **Fixed (branch `perf/sharc-fast-abs-address`) [D].** The hypothesis holds. An absolute normal-word access (14a, load or store) is resolved when it is
   lowered: `Lower::g_abs_nw` gives the byte address `helper::map_address` gives (`addressing::normal_word_to_byte`, else the address itself), and the access
   then takes the path of any constant address (`mem_xfer_w`: window or flat access, with the store bookkeeping), in the generated lowering
   (`tools/sharc_dev/sharc_lowergen.py`, new trace op `absnw`) and the hand-written one (`form_14a`). A long word keeps the plain range for its first half (the core's second
   half is one word on in a mapped space and four bytes on elsewhere, then mapped again by the access itself, so the second half of 0x3FFFFFC is
   0x4000000, mapped to 0x60000000, as in the lowering: parity vectors at 0x3FFFFF8, 0x3FFFFFC and 0x4000000 pin it); the SIMD companion half of a single word does too. `CORE_FINGERPRINT` is unchanged (the
   lowering generator is not among its sources). `sharc_cells` (A = main, B = branch binary, same core library, `--seconds 3,6`, runtime fixtures of
   the toll agent): parity `=` (pcm, dsp, cf) in every cell; host insns B/A: DT2 runtime 0.977 (25.442 to 24.855 G/s), DN2 runtime 0.940 (25.947 to
   24.383 G/s), DT2 stock 1.006, DN2 stock 1.0002. The runtime toll over the stock image (A/stock): DT2 +7.3 % to +4.8 %, DN2 +16.2 % to +9.2 %.
   Refused stock roots with "outside the plain range" (probe-0 window, tier report): DT2 154 to 0, DN2 315 to 0. New probes 14 `abss` (short word) and
   15 `absw` (three symbols of the data window) check on the rig. DT2 stock gains 0.6 % host insns **[D]**: per-root tier report (`sharc_cells --cov`, dt2-stock, 3 audio s): two newly built roots, 0x1c0b1e and 0x1c0b7b (their entry is a 14a, refused before), retire 2 insns per call and stop; the six or more chased roots that ran the code after them in the fast tier before (0x1c0b33 to 0x1c0bdc, 0.5 M insns) are not made now, so those insns run in the block tier (fast roots 108 to 81, fast insns 4.02 M to 3.51 M). **[O]** The per-probe fast share is not re-measured: `module:cost`
   prints the tier split of the whole DSP only (the fast insns of the `abs` window exceed the idle window's by about 2.8 M on DT2, which fits most of the
   extra 467 insns per block now being fast; the DN2 windows differ in length and give no clean delta).
2. **A chased entry is dropped for good after 64 short calls.** After a stop the engine makes a root at the next pc (`add_chased`,
   `mod.rs:1309`); if its first 64 calls retire fewer than 3 instructions each it is refused: `mod.rs:1808` to `:1813`, with
   `CHASE_TRIAL` and the cost rule `chase_pays` (`CHASE_MIN_INSNS` is gone; see the review round below). It hits `abs` (+22), `mr` (+15, +27), `call` (`h1+5`, `h2+0`,
   `p_call+19`), `den` (+20, +23) and `cnt` (+24); 89 (DT2) and 193 (DN2) stock roots. Each is a place where the interpreter takes over
   for the rest of the routine. Hypothesis [O]: the rule judges the entry stub, not the loop that follows it.
   **Fixed (branch `perf/sharc-chase-rule`) [D].** Two causes, not one. (1) Only a root that was itself chased queued the entries behind its stops, so a
   root that is built (since the 14a fix) and stops after two instructions left the code behind it to the block tier: DT2 stock `0x1c0b1e` stops at `0x1c0b24` with a
   gap of 80 instructions to the next fast call. Every built root that is not an `Auto` root now chases the entry after each of its stops (`chasing` in the
   build path). (2) The bar of 3 instructions per call judged a stub that retires one or two before a stop; the entries behind its stops are made at build time and are
   judged on their own calls, so the stub does not carry the chain. Review round: a bar of one instruction per call kept entries that cost more in glue than the block tier (Pluck fast insns 118.8 M to 108.4 M, DN2 1.0009). `chase_pays` is now a cost decision: a call costs `FAST_GLUE_PER_CALL` = 2,100 host insns of glue (exact all-in cost, `out/call-cost/report.md`, DN2 stock: about 1,400 for a `stop` exit, 2,100 to 2,600 for a `ret` exit; a slot does not record its exit kind outside `cov`, so the conservative `ret` value is used. **[C]** the 1,370 first used here and finding 187's 3,300 were model residuals) and saves (block - 14) per instruction retired (kernel 190 per 14 insns, finding 187), with block = 55 for generated code (46 to 63, finding 187) or 1,000 in the interpreter; break-even 52 insns per call for generated code (51.2), 3 for the interpreter (2.13) (flag `interp` of the entry, set at build from the engine's `aot` test). A refused entry stays in the lookup, so its children (queued at its build) are still entered from the block tier (`wants`, `lib.rs` `block_plan` `fast_pc`). Chased entries are capped at `MAX_CHASED` = 2,048 (the 65,536-bit bloom filter stays near 3 % false positives). A bar of 8 instead gives back the gain
   (B/A 1.000 on DT2 runtime). `sharc_cells` (A = #1081 branch binary, B = branch binary, same core library, `--seconds 3,6`, runtime fixtures of the toll
   agent), host insns B/A with the cost rule: DT2 stock 0.9940, DT2 runtime 0.9936, DN2 stock 1.0002, DN2 runtime 1.0005; parity `=` (pcm, dsp, cf) in every cell
   (the same as with the bar of one, so the cost rule changes no state by more than 0.1 %). Chased entries made, dropped after the trial (`--cov` run, 3 audio s): DT2 stock 75 and 6,
   DT2 runtime 102 and 5, DN2 stock 1 and 0, DN2 runtime 116 and 27; the total never nears the cap. Pluck on DT2 by `module:cost` on the same
   command and window settings: A (main) fast 118.8 M, block 1,489.1 M, interpreted 11.9 M; B fast 109.1 M, block 1,489.7 M, interpreted 10.4 M; roots 229 to 249, built 128 to 142,
   chased entries refused 15 to 10. The fast insns of the window fall 118.8 M to 109.1 M (108.4 M with the bar of one): the window is the whole DSP and its fast share is not the cost, which
   `sharc_cells` measures (host insns B/A above); which entries moved to the block tier is not read per entry **[O]**.
   `test/sharc-shapes` on DT2 (17 captures), refused 112 to 102, built 120 to 148, chased entries refused 24 to 6. The whole-DSP fast share of those windows goes
   down (7.2 % to 6.4 % over the probe captures, 118.8 M to 108.4 M fast insns on Pluck) while `sharc_cells` shows more fast insns per audio s **[O]**: the windows
   differ in length and start, so the two are not comparable; `sharc_cells` is the measurement of record.
3. **Multiplier-register compute forms are refused.** `mr` retires 99 of 630 per block in the kernel (16 %): it stops at `p_mr+6` and
   `p_mr+21` every block and the 128-iteration `MRF`/`MRB` accumulate loop runs in the block tier. The refusals are `compute cu=1
   opcode=0x14`, `0x16`, `0xb4`, `0xb6`, `0x1` and `0x3` (the forms in `mr`'s source: the clears, the MRB accumulate and the
   reads; which opcode is which is not read here [O]) and `MR data move` at `p_mr+33`. Decision: the `(1, ...)` arms of `compute_full` lower only `0x30`, `0x70`, `0x7c`, `0xbc` and `0x09`
   (`lower/move_misc.rs:148` to `:152`); everything else falls to `lower/move_misc.rs:157`, and `MR data move` is `:65` to `:66`. 5
   (DT2) and 13 (DN2) stock roots are refused with `MR data move`, 4 and 2 with `compute cu=2 opcode=0x40`. Hypothesis [O]: the missing
   opcodes are the MRB twins and the clears of the MRF forms that are lowered.
4. **Every call, return and indirect jump leaves the kernel.** `call` retires 487 of 820 in the kernel (59 %) and leaves 64 times per
   block through `call` at `h1+2` and `edge` at `p_call+19` (3 instructions of work between exits); `ind` leaves 64 times per block
   at `ind_t+7` and returns dynamically at `ind_l+9` 63 times. Decision: a call is built as an exit site, `Tail::Call(0)` at
   `cfg.rs:485` (kind `call` at `lower/mod.rs:837`), when `call_ok` holds (`cfg.rs:412`) and a stop (`cfg.rs:445`) when not; an indirect
   jump that is not the return shape is `Stop("indirect jump shape")` at `cfg.rs:439`; a return is the `Cls::Return` node of
   `cfg.rs:598`. Hypothesis [O]: a call is a region boundary and the callee its own root, so a helper called in a loop pays an exit
   and a dispatch per call.
5. **A denormal operand exits before the instruction.** `den` retires 107 of 698 per block in the kernel (15 %): the kernel guards out
   at `p_den+23` once per block and the 96-iteration loop with a denormal operand runs in the block tier. Decision:
   `guard_not_denormal` at `lower/mod.rs:1310` to `:1323` (called by `rd_f_op`, `:1303`): the guard `self.guard(ok)` at `:1323` leaves
   for a nonzero denormal operand (`float_alu.rs:8` to `:11` only documents it). Hypothesis [O]: the exit is correct but permanent for the
   root: a loop that keeps a denormal in a register never re-enters.
6. **On DT2 the stock DSP is mostly block tier (91 to 94 %), on DN2 35 to 58 % fast.** Not a probe result, but the same refusals
   (items 1 and 2) accounted for 190 + 89 of the 366 DT2 refusals before the fix of item 1; after it only the 89 of item 2 remain. Site: as 1 and 2.

Not a problem here: the plain float loops (`mac`, `imm`, `cnt`, `br`, `brd`, `simd`, `alu`, `cond`) retire 96 to 99 % of their row in
the fast tier; delayed and non-delayed branch loops and SIMD cost nothing extra.

## Real modules **[D]**

Measured 2026-12-09 on DT2 1.17 and DN2 1.12 with `mise run module:cost -- ID --device D --emu` (plain core 7b5a9afc; three captures of about 7,600 DSP blocks per module and device). Host instruction counts come from a local, uncommitted port of the `SHARC_ATTRIB` counters (a0cab4aeb) onto the split engine, run with `sharc_cells` on a stock and a Pluck x4 fixture (steady state per audio second).

- Real modules run 98 to 99.7 % of their credited instructions at fast roots: Pluck 99.7 % (DT2 and DN2), ASCEND DN2 98.2 %. The probe gaps (items 1 to 5) cost them about 1 % of their host cost, so none is worth an engine change on module grounds alone.
- Pluck x4 on DT2 costs +2.76 G host instructions per audio second over the stock 27.55 G (+10 %), down from +11.25 G on 2026-12-04 (the decode storm fix, #966).
- Fast-call glue is about 1,370 host instructions per call at about 15.6 module instructions per call (1.04 M non-stock fast calls per second). Entries from stock into module code are per block and voice slot (48,000 per audio second = 1,500 blocks x 32 slots), not per sample.
- The ASCEND DN2 "exit" kinds at +480 and +608 are not guards: they are the DO-loop-body regions of `_asc_pass_p` and `_asc_pass_q` leaving at the loop fall-through (`region.rs:197`). They retire no interpreted instruction afterwards, and cost about 0.8 % of ASCEND's host cost (an earlier reading of 9 % was wrong **[C]**).
- **[O]** Credit by address undercounts a module whose roots run inside a chain: ASCEND DT2 is credited 2 instructions per block against a DSP row of about 5,784, and tb303 DT2 14 (Pluck on DT2 and every module on DN2 are credited). `sharc.profile` credits a whole dispatch to its entry pc (`engine/src/sharc_profile.rs`), and the module roots of ASCEND DT2 (+360, +289, +449, +577, +235) carry 70.7 M instructions in the tier root table (`tier.roots[].insns` of `calibration/ascend-1.emu.window.json` in the ascend-dt2 run: roots at `dsp_base` 12116268 + the offsets: 13,067,450 + 15,685,380 + 15,126,410 + 19,983,050 + 6,856,300, over a window of 2.11 G instructions) but no pc row at all, so they run without being dispatched as an entry the profile sees (fast-call path). The cause is in the engine's recording, not in `module-cost.ts`; the fix is per-root attribution in the profile (the same gap as `ind` in the Open list). Not proven by a run of the recording path.

## Gap 3 fix: conditional 4a, 4b, 7a, 7b and delay slots **[D]**

2026-12-12, origin/main plus one commit (`perf/sharc-fast-cond-slots`), plain core 7b5a9afc (DT2) and d4185c49 (DN2), both labels the same core library.

- **Deciding sites (origin/main)**: an execution condition on a form outside `COND_FORMS` (`lower/cond.rs:38`) refuses `conditional FORM` at `lower/mod.rs:1743`; 4a, 4b, 4d, 7a and 7b were not listed (the forms also carried their own dead guards, `mem_imm.rs:65`, `:81`, `:202`, `mem_addr.rs:417`). A delay slot is checked by `lowerable` (`cfg.rs:338`, a scratch `lower_insn`) at `cfg.rs:606` (a delayed return) and `:667` (a delayed jump or call); a refused slot turns the transfer into `Stop "delay slot (why)"` (`:635`, `:685`; `slot_why`, `cfg.rs:370`). "Poisoned" is the sweep's word for that stop; nothing in the code uses it. So `slot ok` already followed what `lower_insn` accepts: the DT2 stop at 0x1c4f32 was `conditional 4b` in slot 2, refused by the `COND_FORMS` rule alone.
- **Lowered now**: 4a, 4b, 7a and 7b, with `commit`'s conditional effects like the forms already listed. A conditional 7a only on a linear index register (`cond_precondition`, `cond.rs`): the reference core runs a conditional 7a on its circular path (`forms_dag._type_7a`: wraps on B/L, stops when M is not smaller than L) and an unconditional one as a plain add; the fuzz found it (interpreter `native-trap ... _type_7a:167` against a kernel that ran the instruction).
- **Still refused**: 4d with a condition (the reference core stops on it, `forms_move._type_4d`: no behaviour to match); 7a with L != 0; conditions outside `cond_read`; everything refused for other reasons (MODE1 write in a slot, 20a, register codes).
- **Tests**: `fast::lower::tests::conditional_forms_lower_exactly_those_the_core_defines` (the decision per form, per width, per condition class: Z, signed compares, a complemented flag, a multiplier and a shifter flag lower, an untracked one does not; a conditional form in SIMD is refused; 7a on L != 0); control programs `ctl_cond_4a`, `ctl_cond_4b_normal_word`, `ctl_cond_4b_short_word`, `ctl_cond_7b`, `ctl_cond_7a_plain`, `ctl_cond_7a_short_word_scale`, `ctl_cond_7a_normal_word_scale`, `ctl_cond_slots` and `ctl_cond_lstale` of `gen_control_programs_match_the_interpreter`: both DAGs, EQ, NE, LT, GE and NOT AV, both flag states, state equal to the interpreter after every chunk, and the kernel must retire at least as many instructions as the program has conditional ones (24 each; a program too long for the step budget is declined whole, so each is one form) (a refused form ends the kernel at it, which `best > 0` did not see). `ctl_cond_lstale` is a delayed jump whose slot 1 writes L1 and slot 2 is a conditional 7a: `cfg::lowerable_after` makes that a stop at the jump (`delay slot (...)`) instead of a dropped region (`lb_stale`). The gen fuzz (`gen_lowering_*`); `fast_diff forms --cond` takes its list of forms from `COND_FORMS` (it lacked 3d); probes 16 to 20 of `test/sharc-shapes` with exact models on both devices. The assembler gives the 32-bit forms (4b, 7b) only outside a hardware loop, so c4b and c7b run in a branch loop.
- **Measurement** (`sharc_cells`, A = origin/main binary, B = this branch, `--seconds 3,6 --cov`, DT2 `dt2-sample-trig`, DN2 `trig1-hold`; parity pcm/dsp/cf `=/=/=` in every cell):

| state | host insns A | B | B/A | fast M/s A -> B | interp M/s A -> B |
| --- | --- | --- | --- | --- | --- |
| dt2-stock | 23.851 G | 23.860 G | 1.0004 | 1.2 -> 1.2 | 1.28 -> 1.28 |
| dt2 (runtime) | 24.847 G | 24.506 G | **0.9863** | 18.6 -> 21.0 | 1.83 -> 1.69 |
| dn2-stock | 22.332 G | 22.337 G | 1.0002 | 264.9 -> 264.9 | 0.64 -> 0.64 |
| dn2 (runtime) | 24.384 G | 24.383 G | 0.9999 | 295.7 -> 295.7 | 1.34 -> 1.34 |

  DT2 0x1c4f32: 47,001 stops a second (root 0x1c4ed2, 6.67 M insns in the 3 s window) -> 0; the root now returns at 0x1c4f7c (141,002 returns, 13.86 M insns). DN2 0x1c06fa: 76,730 stops a second in both, the slot is `5a_move: MODE1 write enables a broadcast load` (gap K, not a conditional form). Static stops and refusals in the cov report (DT2 / DN2 runtime): `conditional` 1 / 2 -> 0 / 0; `delay slot` stops 1 / 1 -> 0 / 1; refused roots 46 / 22 -> 46 / 22 (the four DT2 refusals with a slot reason are 20a and register codes). The +0.04 % of dt2-stock is outside the change (no conditional 4a/4b/7a/7b is reached there; host noise of the host instruction counter is 0.02 %).

## Corrections

- **[C]** Earlier versions of this finding gave DT2 and DN2 different fast shares for `mac` (92 % and 96 %) and `den` (37 % and 24 %),
  and a voice count per case on DN2. They came from the estimate of that version (the difference of the cumulative root counters
  between two cases over the render calls, divided by the voices of the case) and from a machine whose voice never ended, so DN2
  stacked N voices in case N and the difference carried the earlier cases' roots. With one voice and the window's own exit counts the
  two devices give the same row, credited count and exits, and `mac` is 98 % and `den` 15 % on both. In these runs nothing in the engine differed
  between the devices for these shapes **[D]**.

## Open

- [O] The device column (cycles per block of each probe on a Digitone II and a Digitakt II) is not measured.
- [O] `ind` credits 874 of its 1,194 instructions by address: the missing 320 per block are not attributed to the module.
- [O] The fall of the DN2 fast share across the run (58 to 35 %).
- [O] PGO core: this run used the plain core; a run on the PGO core could change the shares of items 3 to 5.
