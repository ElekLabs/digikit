# P-lock turns skip the value-class step (DT2 1.17, DN2 1.12)

Static read of the DT2 1.17 and DN2 1.12 MAIN OS (`section_3_MAIN_OS.bin`, load base 0x40000400) with `tools.coldfire.disasm`.
Question: why does FUNC + TUNE step by octaves on the SRC page, but not while a trig is held (p-lock edit)?
Marks: **[V]** read by two agents against the image bytes; **[D]** read once; **[O]** open; **[C]** corrects an earlier claim.
DN2 1.12 (`Digitone_II_OS1.12.syx`, sha256 7e5b8a73…) has the same lock setter, page turn, FUNC step and octave snap; section 1 has its addresses and section 5 the DN2 read.
Fix: `core/plock-class-step` ([README](../../runtime/platform/plock-class-step/README.md)) on the hook `cf.param.hook.lock_step` at the step call of `SoundParameterSet` +0x4c (section 8). Sections 1, 2 and 6 describe the lock setter +0x5c, which the measured p-lock edit does not reach **[C]**.

## 1. The turn path of a parameter page

| Step | DT2 1.17 | DN2 1.12 | Mark |
| --- | --- | --- | --- |
| SRC page turn, slot 17 (`SourcePageView` vtable 0x401edc90 / `MultiSourcePageView` vptr 0x401d4db0; anchor `cf.page.fn.source_turn`) | `0x400184ea`, calls the next row at 0x4001850a | `0x4001704e`, calls it at 0x400172d0 | [V] |
| `ParameterPageView` slot 17 (vtable 0x401f8794 / vptr 0x401e1448), the shared turn of the parameter pages | `0x4006cb14` | `0x40067470` | [V] |
| Value class of the code (anchor `cf.param.fn.value_class`, rows of 0x44 bytes; code past the last row gives row 0) | `0x400c892e`, rows 0x4293c040, 0x113 codes | `0x400c257c`, rows 0x4243425c, 0x141 codes | [V] |
| `steps(evt, fine, coarse)`: delta `$10(a0)`, FUNC byte `$14(a0)` picks coarse or fine, `muls.l` | `0x40111aaa` | `0x4011341e` | [V] |
| Encoder filter `(block, index, count, cfg, pushed)` (finding 122) | `0x40111cda` | `0x4011364e` | [V] |
| Held-key query (anchor `cf.input.fn.key_down`) | `0x4011e150` | `0x4011fac4` | [V] |
| Plain turn setter, page vtable +0x58 `(view, code, delta, func, &flag)` | `0x400696da` | `0x40063fd6` | [V] |
| Lock setter, page vtable +0x5c | `0x4006c31a` | `0x40066c76` | [V] |
| Setter of the key-0x16 path, page vtable +0x60 (calls +0x70, then +0x74: add and clamp) | `0x40069928` | `0x40064224` (slot only) | [V] DT2, [D] DN2 |
| `SoundParameterSet` vtable +0x2c, the FUNC-aware step | `0x4003baa0` (vtable 0x401f2e60) | `0x4003780e` (vtable 0x401dbc04) | [V] |
| TUNE step function (invoker of the class `std::function`), the octave snap | `0x400c9286` | `0x400cb8ee` | [V] |
| Octave list step `(semi, delta, list)`, list -60, -48, ... 60 | `0x400c88fa`, list 0x4020a31c | `0x400c2548`, list 0x401f2ff8 | [V] |
| Live-set clamp (anchor `cf.param.fn.set_value`) | `0x4003b570` | `0x40037326` | [V] |
| T1 range accessor `range(code)` (finding 149) | `0x400da368` | `0x400dc154` | [V] |

In 0x4006cb14:
- `4006cc18 jsr $400c892e` gets the class (a3). `4006cc38 move.l $8(a3),-(a7)` pushes the coarse step and `4006cc3c move.l $4(a3),-(a7)` pushes the fine step, then `4006cc42 jsr $40111aaa` and `4006cc62 jsr $40111cda` **[V]**.
- After a non-zero result it tests the held keys with `0x4011e150`. 0x11 (FUNC) at 0x4006cc72 sets d7 when the code is not 0x2c (`4006cc84 moveq #$2c` .. `sne d7`). Then 0x10 (TRIG) at 0x4006ccec and 0x16 at 0x4006cd0c **[V]**.
- TRIG held, `0x400da2c6(code) == 0` and d6 = `!0x4005ab0e(this+0x6c) && 0x4004df14(this+0x74)`: page vtable +0x5c (`4006cd4c movea.l $5c(a0),a0`) with `(view, code, index, delta)`. No FUNC argument **[V]**.
- No key held: page vtable +0x58 (`4006ce5a movea.l $58(a0),a0`), `0x400696da(view, code, delta, func, &flag)`, which passes FUNC on **[V]**.
- Key 0x16 held: +0x60 (`4006cdf8`). Other branches go to +0x64 or +0x9c **[D]**.

So the p-lock turn gets the same class steps as a plain turn. The difference is in the setter, and the lock setter is not told about FUNC.

## 2. The lock setter does add and clamp

0x4006c31a loops over the 16 steps (`d2` 0..15) and edits each held one **[V]**:
- code 10: its own path (0x4004dd4c, 0x4004dd98) **[D]**;
- codes 0x4e, 0x58, 0x62 (`4006c400 moveq #$4e,d0` ... `4006c414 bne.b $4006c43e`): the parameter object's vtable +0x20 with the delta **[V]**;
- every other code: the current value (`4006c3ec movea.l $28(a0),a0`), `4006c444 jsr $400da368` for min and max, `4006c44a add.l $4c(a7),d4` (value + delta), the clamp at 0x4006c458..0x4006c462, and the write `jsr (a0)` with a0 = 0x4003b570 at 0x4006c476 **[V]**.

The plain turn reaches `SoundParameterSet` vtable +0x2c (0x4003baa0). It does two things **[V]**:
- With FUNC set (`4003bac4 tst.b $4f(a7)`) and a step function in the class row (`4003bb68 tst.l $3c(a0)`), it calls the class's `std::function` (`4003bb7e pea $34(a0)`, `4003bb82 movea.l $40(a0),a0`) with the current value, the delta, and the T1 min, max and default.
- Otherwise it calls vtable +0x20. Then it tail-calls 0x4003b570.

For TUNE the function is 0x400c9286 **[V]**: init code at 0x401bf36a..0x401bf37a stores it as the invoker (0x4293ac80; manager 0x4293ac7c = 0x400c5a78) of the `std::function` at 0x4293ac74, and 0x401c28dc copies that object to row 202 + 0x34 (0x4293f61c). It does `addi #-$4000; asr #8` (semitones) and calls 0x400c88fa with the list {-60, -48, ..., 60}. That moves to the next or the previous octave, one jump per event, and returns `(r + 0x40) << 8`, so the fine tune is dropped. This is the octave snap.
Neither the lock setter 0x4006c31a nor 0x40069928 reaches 0x4003baa0 **[V]**. A FUNC + TUNE lock edit therefore adds `delta` (coarse 3, after the filter) and clamps.

## 3. TUNE

- Code 202 (0xca): T1 row 0x402124f4 (base 0x4020f59c, 0x3c bytes a row) holds `00000019 00000400 00007c00 00004000`: min 0x400, max 0x7c00, default 0x4000; names "Tune", "Sample", "TUNE". Codes 212 and 221 are TUNE rows with the same range **[V]**.
- Its value-class row 0x4293f5e8 is built at `401c28c0 move.l d1,$4293f5e8.l` (flags 0x20) with +4..+0x13 copied from template 0x4020a348 = `{1, 3, 6, 0x44d2e670}`: fine 1, coarse 3, cfg 0x44d2e670 (finding 122: 1/256 steps, count x12 pushed) **[V]**. +0x34 (0x4293f61c) is copied from the `std::function` at 0x4293ac74 (`401c28dc`), whose invoker is 0x400c9286 (section 2) **[V]**. The same object goes to codes 212, 221, 230, 239 and 248 (`401c2b96`, `401c2de4`, `401c303a`, `401c329c`, `401c34f4`) **[V]**.
- The other two snap invokers use other lists: 0x400c93be {-64, -48, -32, -24, -16, -12, -8, 0, 8, 12, 16, 24, 32, 48, 64} and 0x400c9622 {-64, -32, 0, 32, 64} **[D]**.

## 4. MasterPageView 0x40075502 [C]

An earlier note (unchecked, before this file) named `0x40075502` as the trig-held turn and its fixed steps as the cause. It is `MasterPageView` slot 17 (vtable 0x401f9c84, slot at 0x401f9cd0) **[V]**:
- it picks a path from page vtable +0x88 (`4007551c jsr (a0)`): modes 0x11/0x12 and 0x16 edit with fixed steps, every other mode goes to `400755aa jsr $4006cb14` **[V]**;
- the fixed steps: `40075608 pea $2` (coarse), `4007560c pea $1` (fine), `40075614 jsr $40111aaa`; and `40075750 pea $2`, `40075754 pea $1`, `4007575c jsr $40111aaa` (class 10 hard-coded at `40075738 pea $a`) **[V]**.

Nothing in the bytes ties these modes to a held trig, and the SRC page does not reach 0x40075502. The master page's fixed steps are a separate matter.

## 5. DN2 1.12

The DN2 functions have the same instructions as the DT2 ones; only absolute addresses and the code counts (0x140/0x141 against 0x112/0x113) differ **[V]**.
- Lock setter 0x40066c76..0x40066dee: 136 instructions, the same as 0x4006c31a. The code test `704e b083 6710` is at 0x40066d5c (+0xe6). The object step is at 0x40066d72 (+0xfc), add and clamp at 0x40066d9a (+0x124), the write at 0x40066dc0 (+0x14a, `jsr` through d6 = 0x40037326). It does not read FUNC **[V]**.
- Page turn 0x40067470: the trig-held branch calls +0x5c at 0x400676a8 with `(view, code, index, delta)`. As on DT2 it also needs `0x400dc0b2(code) == 0` and d6 from 0x400496d2. The no-key branch calls +0x58 at 0x400677b6 with the FUNC flag. The FUNC test is at 0x400675d8 (d7 set when the code is not 0x2c) **[V]**.
- `SoundParameterSet` +0x2c 0x4003780e: FUNC (`tst.b $4f(a7)`) and row +0x3c set call the invoker (0x400378f0) with `(row + 0x34, value, delta, min, max, default)`, then tail-branch to 0x40037326 with the result **[V]**.
- The DN2 TUNE codes are 238 (TUN1, "Osc1 Tune"), 242 (TUN2, "Osc2 Tune"), 263 and 293 (TUNE). T1 rows 0x401fbb6c, 0x401fbc5c, 0x401fc148 and 0x401fc850 (base 0x401f83a4) hold min 0x400, max 0x7c00, default 0x4000, the same as DT2 **[V]**.
- Their class rows get flags 0x20, `{1, 3, 6, 0x44508e5c}` from 0x401f3044 (fine 1, coarse 3), and +0x34 copied from the `std::function` at 0x42432e98 (`400c80ae`, `400c81b6`, `400c8772`, `400c8f78`). Init at 0x400c3de2..0x400c3e00 sets its invoker (0x42432ea4) to 0x400cb8ee and its manager to 0x400bfd86 **[V]**.
- 0x400cb8ee is the octave snap, the same as 0x400c9286: `(v - 0x4000) >> 8`, the list {-60, ..., 60} from 0x401f2ff8 through 0x400c2548, and `(r + 0x40) << 8` **[V]**.

So stock DN2 FUNC + TUNE snaps octaves without a held trig, and a lock edit adds and clamps as on DT2. This is a static read; no device run was done **[V]**.

## 6. Hash of the lock setter

The tool is `tools.coldfire.cffacts.compute`, with one contiguous body (entry to after the `rts`). It reproduces the port-file hashes of `cf.param.fn.value_class` on both images (DT2 0x400c892e..0x400c8952 `254d9fca…`, DN2 0x400c257c..0x400c25a0 `ad9a012d…`) **[D]**.
- DT2 0x4006c31a..0x4006c494 and DN2 0x40066c76..0x40066df0 give the same `h_strict` `5441b4f3569c13b6cf8f7f1ad7596680` (136 instructions) **[D]**.
- The strict hash keeps the `#$4e/#$58/#$62` immediates and the in-function branch offsets. A function with this hash therefore holds the 20 bytes `704eb0836710103c0058b0836708103c0062b083`, and those bytes occur once in each image (0x4006c400, 0x40066d5c). So the hash is unique on both **[D]**.
- Confirm with `tools.patchkit.port_resolve` once the cfdb (`out/cfdb/<image>-emac`, needs Ghidra) is built **[O]**.

## 7. The lock edit a held trig reaches [C]

Sections 1, 2 and 6 take page vtable +0x5c (0x4006c31a) as the p-lock path. It is called only when d6 is set (`4006ce06 tst.b d6`), d6 = `!0x4005ab0e(this+0x6c) && 0x4004df14(this+0x74)`, after the TRIG test **[D]**. With no key 0x16 and a3 clear, the page turn asks `0x4005b336(this+0x6c)` (`4006ce28`); when it is set it calls page vtable +0x9c with `(view, code, delta)` (`4006cf00`) **[D]**.
- Emulator probes (a second agent): the lock setter +0x5c runs only while logical key 0x10 (TRK) is held, and TRK + turn writes all 16 steps; a trig-held turn runs page +0x9c, then +0x98, then `SoundParameterSet` +0x4c **[D]**.
- A PC probe in the device test (DT2 1.17, grid recording, trig 1 held, SRC page) sees every trig-held write at the store call of `SoundParameterSet` vtable +0x4c (DT2 0x4003a614, DN2 0x4003640c), never at the plain setter **[D]**.
- +0x4c: `value = +0x40(obj, code, step)` (the lock), `new = +0x20(obj, code, value, delta)` (add and clamp), `+0x44(obj, code, new, step)` (store) **[V]**. DN2 has the same instructions; the body has `h_strict` `62b155d2ef5ba02d64a60c81af047731` on both images and occurs once in each **[D]**.
- So the measured p-lock edit, like the lock setter, adds and clamps and is not told about FUNC. The fix replaces the 6-byte step call at +0x4c + 0x30 (`jsr (a3); movea.l (a2),a0; move.l d3,-(a7)`, DT2 0x4003a644, DN2 0x4003643c).
- Measured on DT2 from TUNE 16388: stock FUNC + TUNE with a trig held writes 16796 or 16812 in two runs (no octave), the fix writes 19456 (0x4c00, +12 semitones), the same value as the turn without a trig; without FUNC the lock moves by the stock add and is not snapped (32 or 52 in most runs; one run on a loaded host moved 3104 to 22560, off the octave grid, because the encoder scales by event rate) **[D]**.

## 8. Open

- DN2 1.12 device run of the fix: blocked here by `mise run emu:ready -- dn2` (`sharc_mmr_reset.parse_reset_tables` refuses the HWR rows DDE_CFG and DMA35_CFG at 0x31026108) **[O]**.
- The +0x60 and +0x64 paths, and the TRK hook on DN2 1.12 (site 0x40066d9a, not declared) **[O]**.

## 9. TRK + FUNC + turn [D]

- TRK + turn reaches the lock setter +0x5c (section 2). With FUNC held the page turn passes the coarse delta, and the setter adds it to each step's value and clamps with the descriptor range (`0x400da368` copies min, max and default from row + 8) **[V]**. It is not told about FUNC, so TRK + FUNC + TUNE moves by a coarse add, not an octave.
- Fix: `cf.param.hook.lock_set_step` on `cf.param.site.lock_set.range_call` (DT2 0x4006c43e, +0x124 of the setter: `move.l d3,-(a7); lea $30(a7),a0`; d2 step, d3 code, d4 value, delta at 0x48(sp); the store at site + 0x26). With FUNC held and a class step function it calls that function as +0x2c does.
- The octave list step `0x400c88fa` returns the semitone unchanged when no list entry lies beyond it in the turn's direction, so the TUNE class step stays at -60 and +60 (0x400 and 0x7c00) at the ends **[V]**.
- Class steps beyond TUNE: on DT2, 240 of 275 codes have one; most (invoker 0x400c1702, for example LEV and PLAY) jump to the default under FUNC, others to min or max, ±12 semitones or the midpoint (a second agent's emulator read) **[D]**.
- The cfdb check of the hashes in sections 6 and 7 **[O]**.

## 10. The "missed" FUNC + TUNE lock and TUNE SNAP [D]

- The stock encoder decoder (`cf.input.fn.enc_decoder`, DT2 `0x4011e598`): `move.l (0x47ddec1c).l,d0` at +0x38, `sub.l (push_time[enc]),d0; cmp.l d0,d1` (d1 = 0x27) and, when `clock - push_time <= 0x27`, `clr.l (a2)` at +0x46: the turn and the counts still pending are dropped **[D]** (read once here; finding 58 has the function). The clock is counted by `0x4011df48` and wraps at 0x1000 (`subi 0x1000` of the clock and of `0x47ddeb7c`, not of the push times), and an encoder never pushed keeps push time 0: every turn in the 0x28 ticks after a wrap is lost, on every knob, stock code.
- Device test (DT2, `tests/plock-class-step.device.test.ts`, second case): 4-count events 700 ms apart, 24 a run, twice each: with a trig and FUNC held the lock was written on 8 and 9 events, FUNC + TUNE without a trig on 9 and 8 (the stock encoder filter keeps counts back after a rest, finding 122); each path had one event dropped in the decoder's window. Two events scheduled by instruction count 12 ticks after a wrap were dropped (the drop path hit, no write), also on the stock reference image without a trig. So "FUNC + TUNE on a held trig sometimes misses the lock" is the stock filter and this window (a test artefact where one remote turn is one decoder call), not a fault of the lock edit **[D]**.
- TUNE SNAP SEMI (`plock_semi` in `src/hook.s` of core/plock-class-step): the two lock edits step a TUNE code (descriptor range 0x400..0x7c00, default 0x4000) to the next semitone in the turn's direction; the plain turn keeps the octave snap **[D]** (the same device test).
