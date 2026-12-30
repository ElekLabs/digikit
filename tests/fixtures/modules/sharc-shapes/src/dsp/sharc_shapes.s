// test/sharc-shapes: one machine whose parameter PROBE picks one instruction or loop shape. Each shape is a separate routine with its own
// symbol and runs a fixed, data-independent amount of work per render call from constants and tables of this file only, so a profile
// of a run with one PROBE value shows what that shape costs and what the emulator does with it (fast tier, interpreter), and a run on a
// device shows its cycles. The probe is chosen at run time (the parameter word), so one build serves the rig, the emulator and a device.
//
// The shapes follow the instruction forms of the stock DSP (1.17 image) and of the Pluck, ASCEND and TB-303 modules. PROBE is the
// parameter value 0 to 127 (the word is the value times 256); a value past the last probe runs the idle probe.
//
//   PROBE  routine      shape
//   0      _sh_p_idle   nothing but the dispatch and the output: the baseline
//   1      _sh_p_mac    float multiply-accumulate in a literal-count DO loop, post-modify loads and stores (Pluck and ASCEND filters)
//   2      _sh_p_imm    float recurrence on state words with immediate-offset loads and stores, no pointer update (TB-303 state)
//   3      _sh_p_cnt    DO loop whose count comes from a register (Pluck's R0 counts), post-modify loads
//   4      _sh_p_br     per-sample loop of a short body, counter in a register, non-delayed conditional branch
//   5      _sh_p_brd    the same with a delayed branch
//   6      _sh_p_simd   SIMD (PEYEN set): float compute and paired loads, two samples per instruction
//   7      _sh_p_abs    absolute (direct) DM loads and stores, to the module's own data page and to its bss buffers
//   8      _sh_p_mr     fixed-point multiply-accumulate into MRF and MRB with saturating reads
//   9      _sh_p_alu    shift by immediate, field extract, bit set and fixed-point ALU
//   10     _sh_p_call   calls and returns, a helper that calls another helper, per sample
//   11     _sh_p_ind    an indirect jump and an indirect call per iteration of a register-counted loop
//   12     _sh_p_den    float products and sums with underflowing results and denormal operands (flush to zero)
//   13     _sh_p_cond   conditional compute (IF cond) in a loop
//   14     _sh_p_abss   absolute short-word loads and stores (SW) of the module's bss, one word read back at the end
//   15     _sh_p_absw   absolute normal-word loads and stores of three symbols of the module's own data window (data page and two bss buffers)
//   16     _sh_p_c4a    conditional immediate-offset load and store with a compute (a hardware loop)
//   17     _sh_p_c4b    conditional immediate-offset load and store without a compute (a branch loop: the 32-bit form)
//   18     _sh_p_c7a    conditional index modify with a compute (a hardware loop)
//   19     _sh_p_c7b    conditional index modify without a compute (a branch loop: the 32-bit form)
//   20     _sh_p_cslot  a delayed jump, taken and not taken, whose second slot is a conditional store
//
// Output: every sample of the block is the probe's result times 2^-20 (so a probe never gets near the level bound and a device run is
// silent to the ear). The result depends on the work the probe does, so the output checks it (tests/shapes.rig.test.ts holds a model of
// each probe). Probes keep no state between calls: each starts from constants, so a block gives the same result every time.
//
// Not probed, with the reason: a double-precision operation (the SDK exposes none: the SHARC+ core of both devices has 32-bit floats and
// the register file has no double-word compute in module code), and absolute DM addresses outside the module's own memory (an address
// of the stock firmware's data differs per device and per image, and a store there would be a fault).
//
// Style: docs/sharc/style.md. Registers: sdk/dsp/REGISTERS.md. M5, M6 and M7 are never written. The dispatch uses R0-R3, R5, R15, I1-I3 and I5. I5 holds the output block pointer and R15 the voice-ended flag for the whole call; R4 (the state: a 4-word head, then 512 bytes of scratch) is read by the probes
// that use it before anything else changes it. Fixed-point ALU forms use three distinct registers (selas: a two-register form whose destination is a
// source assembles to the 16-bit encoding).

#include "dk_machine.inc"
#include "tables.inc"

#define ST_WORDS 128
#define _SH_STATE_HEAD 4                  // words of state before the probes' scratch: word 0 the sample count
#define _SH_LIFE 480000                   // 10 s: longer than a profile case holds a note (warm-up, capture window), shorter than a case

.SECTION/PM seg_pmco;
.GLOBAL _sh_render;
.GLOBAL _sh_note_on;

_sh_render:
    I1 = R8;
    R0 = DM(DK_IN_W_OUT, I1);
    I2 = R12;
    I5 = R0;                              // the output block, kept to the end
    I3 = R4;
    R5 = DM(0, I3);                       // state word 0: the samples played, cleared at note-on
    R0 = DK_BLOCK;
    R5 = R0 + R5;
    DM(0, I3) = R5;
    R0 = _SH_LIFE;
    COMP(R5, R0);
    R15 = 0;                              // 1 once the voice is old enough: _sh_emit returns DK_DONE (as the SDK template's render does)
    R3 = 1;
    IF GE R15 = PASS R3;
    R3 = _SH_STATE_HEAD;
    R4 = R4 + R3;                         // the probes' scratch starts past the counter
    R1 = DM(0, I2);                       // the parameter word: value * 256
    R2 = LSHIFT R1 BY -8;                 // the value = the probe number
    R3 = 1;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_mac;
    R3 = 2;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_imm;
    R3 = 3;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_cnt;
    R3 = 4;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_br;
    R3 = 5;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_brd;
    R3 = 6;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_simd;
    R3 = 7;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_abs;
    R3 = 8;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_mr;
    R3 = 9;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_alu;
    R3 = 10;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_call;
    R3 = 11;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_ind;
    R3 = 12;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_den;
    R3 = 13;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_cond;
    R3 = 14;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_abss;
    R3 = 15;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_absw;
    R3 = 16;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_c4a;
    R3 = 17;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_c4b;
    R3 = 18;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_c7a;
    R3 = 19;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_c7b;
    R3 = 20;
    COMP(R2, R3);
    IF EQ JUMP _sh_p_cslot;
    JUMP _sh_p_idle;                      // 0 and every value past the last probe

// The output of every probe: F0 is the result.
_sh_emit:
    R1 = 0x35800000;                      // 2^-20
    F2 = F0 * F1;
    I0 = I5;
    NOP;
    NOP;
    NOP;
    LCNTR = 8, DO _sh_emit_l UNTIL LCE;
        DM(I0, M6) = F2;
        DM(I0, M6) = F2;
        DM(I0, M6) = F2;
_sh_emit_l: DM(I0, M6) = F2;
    R0 = DK_OK;
    R2 = DK_DONE;
    R15 = PASS R15;
    IF NE R0 = PASS R2;
    JUMP (M13, I13);

// 0 idle.
_sh_p_idle:
    R0 = 0;
    JUMP _sh_emit;

// 1 mac: 128 x (2 post-modify loads, a multiply, an add, a post-modify store); then the first and last stored words are read back.
// Result: sum of x[i] c[i], plus the stored products 0 and 127.
_sh_p_mac:
    I1 = _sh_x;
    I2 = _sh_c;
    I3 = R4;
    R3 = 0;
    NOP;
    NOP;
    LCNTR = 128, DO _sh_mac_l UNTIL LCE;
        F0 = DM(I1, M6);
        F1 = DM(I2, M6);
        F2 = F0 * F1;
        F3 = F3 + F2;
_sh_mac_l: DM(I3, M6) = F2;
    I3 = R4;
    NOP;
    NOP;
    NOP;
    NOP;
    F4 = DM(0, I3);
    F5 = DM(127, I3);
    F6 = F3 + F4;
    F0 = F6 + F5;
    JUMP _sh_emit;

// 2 imm: 96 x a recurrence on two state words with immediate-offset loads and stores (the index register never moves):
//   s1' = 0.5 s1 + 0.25 s2 + 0.125,  s2' = 0.25 s1 + 0.5 s2;  s1 = 1, s2 = -1 at the start.  Result: s1 + s2.
_sh_p_imm:
    I1 = R4;
    R8 = 0x3f000000;                      // 0.5
    R9 = 0x3e800000;                      // 0.25
    R10 = 0x3e000000;                     // 0.125
    R1 = 0x3f800000;                      // 1.0
    R2 = 0xbf800000;                      // -1.0
    DM(0, I1) = R1;
    DM(1, I1) = R2;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_imm_l UNTIL LCE;
        F1 = DM(0, I1);
        F2 = DM(1, I1);
        F3 = F1 * F8;
        F4 = F2 * F9;
        F5 = F3 + F4;
        F5 = F5 + F10;
        F6 = F1 * F9;
        F7 = F2 * F8;
        F6 = F6 + F7;
        DM(0, I1) = F5;
_sh_imm_l: DM(1, I1) = F6;
    F1 = DM(0, I1);
    F2 = DM(1, I1);
    F0 = F1 + F2;
    JUMP _sh_emit;

// 3 cnt: the count is a variable (_sh_n = 128) loaded into LCNTR from a register.  Result: sum of x^2 minus sum of x.
_sh_p_cnt:
    R0 = DM(_sh_n);
    I1 = _sh_x;
    R3 = 0;
    R4 = 0;
    NOP;
    NOP;
    LCNTR = R0, DO _sh_cnt_l UNTIL LCE;
        F1 = DM(I1, M6);
        F2 = F1 * F1;
        F3 = F3 + F2;
_sh_cnt_l: F4 = F4 - F1;
    F0 = F3 + F4;
    JUMP _sh_emit;

// 4 br: 96 iterations of a body of three instructions, the count in R1, a conditional jump back (not delayed).
//   F3 = (F3 + 1/16) 0.75;  F4 += F3.  Result: F4.
_sh_p_br:
    R1 = 96;
    R6 = 1;
    R2 = 0x3d800000;                      // 1/16
    R5 = 0x3f400000;                      // 0.75
    R3 = 0;
    R4 = 0;
    NOP;
_sh_br_l:
    F7 = F3 + F2;
    F3 = F7 * F5;
    F4 = F4 + F3;
    R7 = R1 - R6;
    R1 = PASS R7;
    IF NE JUMP _sh_br_l;
    F0 = PASS F4;
    JUMP _sh_emit;

// 5 brd: as 4 with a delayed branch; the two instructions after the jump run every time.
_sh_p_brd:
    R1 = 96;
    R6 = 1;
    R2 = 0x3d800000;                      // 1/16
    R5 = 0x3f400000;                      // 0.75
    R3 = 0;
    R4 = 0;
    NOP;
_sh_brd_l:
    F7 = F3 + F2;
    F3 = F7 * F5;
    R7 = R1 - R6;
    R1 = PASS R7;
    IF NE JUMP _sh_brd_l (DB);
        F4 = F4 + F3;
        NOP;
    F0 = PASS F4;
    JUMP _sh_emit;

// 6 simd: PEYEN set, 64 x (a paired load of x[2k] and x[2k+1], a multiply by 0.5 (X) or 0.25 (Y), two accumulations).
//   Result: sum over X elements of 0.5 x + sum over Y elements of 0.25 x + sum of the pairs' X elements.
// SIMD: PRM, Processing Elements, SIMD Mode (set PEYEN, a gap, run, clear PEYEN, a gap).
// The Y elements are the S registers, which a module keeps (REGISTERS.md): S1-S4 and S8 are saved in the state and restored.
_sh_p_simd:
    I3 = R4;
    I1 = _sh_x;
    M2 = 2;
    R0 = S1;
    DM(0, I3) = R0;
    R0 = S2;
    DM(1, I3) = R0;
    R0 = S3;
    DM(2, I3) = R0;
    R0 = S4;
    DM(3, I3) = R0;
    R0 = S8;
    DM(4, I3) = R0;
    R8 = 0x3f000000;                      // 0.5 on X
    S8 = 0x3e800000;                      // 0.25 on Y
    R3 = 0;
    S3 = 0;
    R4 = 0;
    S4 = 0;
    BIT SET MODE1 0x200000;       // PEYEN
    NOP;
    NOP;
    NOP;
    LCNTR = 64, DO _sh_simd_l UNTIL LCE;
        F1 = DM(I1, M2);
        F2 = F1 * F8;
        F3 = F3 + F2;
_sh_simd_l: F4 = F4 + F1;
    BIT CLR MODE1 0x200000;       // PEYEN
    NOP;
    NOP;
    NOP;
    R5 = S3;
    F6 = F3 + F5;
    F0 = F6 + F4;
    R1 = DM(0, I3);
    S1 = R1;
    R1 = DM(1, I3);
    S2 = R1;
    R1 = DM(2, I3);
    S3 = R1;
    R1 = DM(3, I3);
    S4 = R1;
    R1 = DM(4, I3);
    S8 = R1;
    JUMP _sh_emit;

// 7 abs: 96 x Fibonacci step through absolute addresses: a (own data page, _sh_ga) and b (bss, _sh_fb), mod 2^32.
//   a' = b; b' = a + b; a = b = 1 at the start.  Result: the low 12 bits of b as a float.
.PKBSS _sh_fb, 16384;
.PKBSS _sh_fc, 16384;
_sh_p_abs:
    R1 = 1;
    DM(_sh_ga) = R1;
    DM(_sh_fb) = R1;
    DM(_sh_fc) = R1;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_abs_l UNTIL LCE;
        R0 = DM(_sh_ga);
        R1 = DM(_sh_fb);
        R2 = R0 + R1;
        DM(_sh_ga) = R1;
_sh_abs_l: DM(_sh_fb) = R2;
    R0 = DM(_sh_fb);
    R1 = DM(_sh_fc);
    R2 = 0xfff;
    R3 = R0 + R1;
    R4 = R3 AND R2;
    F0 = FLOAT R4;
    JUMP _sh_emit;

// 8 mr: 128 x (two loads, MRF += x x, MRB += x c), integer multiplies of the table words' bits. MRF overflows 32 bits, so the saturating
//   read (SI) gives 0x7fffffff; MRB is read both saturated (SAT MRB (SI)) and as its bits 63:32 (MR1B).
//   Result: low 12 bits of (SAT MRF) XOR (SAT MRB) XOR MR1B, as a float.
_sh_p_mr:
    I1 = _sh_x;
    I2 = _sh_c;
    MRF = 0;
    MRB = 0;
    NOP;
    NOP;
    LCNTR = 128, DO _sh_mr_l UNTIL LCE;
        R1 = DM(I1, M6);
        R2 = DM(I2, M6);
        MRF = MRF + R1 * R1 (SSI);
_sh_mr_l: MRB = MRB + R1 * R2 (SSI);
    NOP;
    NOP;
    R0 = SAT MRF (SI);
    R5 = SAT MRB (SI);
    R8 = MR1B;
    R6 = R0 XOR R5;
    R6 = R6 XOR R8;
    R7 = 0xfff;
    R3 = R6 AND R7;
    F0 = FLOAT R3;
    JUMP _sh_emit;

// 9 alu: 128 x shifts by an immediate (left and right), a field extract, a bit set, AND, OR, XOR, add, min and max on fixed words.
_sh_p_alu:
    I1 = _sh_x;
    R10 = 0;
    NOP;
    NOP;
    NOP;
    LCNTR = 128, DO _sh_alu_l UNTIL LCE;
        R1 = DM(I1, M6);
        R2 = LSHIFT R1 BY 5;
        R3 = R2 XOR R1;
        R5 = R3 + R1;
        R6 = R5 AND R3;
        R7 = LSHIFT R6 BY -3;
        R2 = FEXT R5 BY 4:8;
        R4 = BSET R7 BY 9;
        R3 = R4 OR R2;
        R8 = MAX(R1, R5);
        R9 = MIN(R3, R8);
        R11 = R10 XOR R9;
_sh_alu_l: R10 = PASS R11;
    R2 = 0xfff;
    R3 = R10 AND R2;
    F0 = FLOAT R3;
    JUMP _sh_emit;

// 10 call: 64 x (a call of _sh_h1, which calls _sh_h2): F1 = ((F1 0.5 + 1) - 0.125) 0.5 per round.
//   Result: sum of F1 over the rounds.
_sh_p_call:
    R8 = 0x3f000000;                      // 0.5
    R9 = 0x3f800000;                      // 1.0
    R10 = 0x3e000000;                     // 0.125
    R1 = 0;
    R3 = 0;
    R4 = 0;
    NOP;
    LCNTR = 64, DO _sh_call_l UNTIL LCE;
        CALL _sh_h1;
        F2 = F3 + F1;
        F3 = PASS F2;
_sh_call_l: F4 = F4 + F1;
    F0 = F3 + F4;
    JUMP _sh_emit;
_sh_h1:
    F1 = F1 * F8;
    F1 = F1 + F9;
    CALL _sh_h2;
    F1 = F1 * F8;
    RTS;
_sh_h2:
    F1 = F1 - F10;
    RTS;

// 11 ind: 64 x (an indirect jump to _sh_ind_t, an indirect call of _sh_h3), the count in R1.
//   F3 += F2; F2 = F2 0.5 + 1/16; (target) F4 += F3; (helper) F4 = F4 0.75.  Result: F4.
_sh_p_ind:
    R1 = 64;
    R6 = 1;
    R8 = 0x3f000000;                      // 0.5
    R5 = 0x3f400000;                      // 0.75
    R9 = 0x3d800000;                      // 1/16
    R2 = 0x3f800000;                      // 1.0
    R3 = 0;
    R4 = 0;
    NOP;
_sh_ind_l:
    I12 = _sh_ind_t;
    F7 = F2 * F8;
    F2 = F7 + F9;
    F3 = F3 + F2;
    NOP;
    JUMP (M13, I12);
_sh_ind_t:
    F4 = F4 + F3;
    I12 = _sh_h3;
    NOP;
    NOP;
    NOP;
    CALL (M13, I12);
    R7 = R1 - R6;
    R1 = PASS R7;
    IF NE JUMP _sh_ind_l;
    F0 = PASS F4;
    JUMP _sh_emit;
_sh_h3:
    F4 = F4 * F5;
    RTS;

// 12 den: 96 x (1e-30 * 1e-30 underflows to zero, a denormal operand times 0.5, a denormal operand plus 0.5, two accumulations).
//   Flush to zero: the products are 0 and the sum is 0.5 each round.  Result: 96 (0.5) + 0.
_sh_p_den:
    R4 = 0x0da24260;                      // 1e-30
    R5 = 0x0da24260;                      // 1e-30
    R6 = 0x3f000000;                      // 0.5
    R7 = 0x00400000;                      // a denormal, 2^-127
    R2 = 0;
    R3 = 0;
    NOP;
    LCNTR = 96, DO _sh_den_l UNTIL LCE;
        F8 = F4 * F5;
        F9 = F7 * F6;
        F10 = F7 + F6;
        F2 = F2 + F10;
        F11 = F3 + F8;
_sh_den_l: F3 = F11 + F9;
    F0 = F2 + F3;
    JUMP _sh_emit;

// 13 cond: 128 x compares against two thresholds and three conditional computes on the loaded x.
//   F3 += x if x > 1/8;  F4 -= x if x <= 1/8;  F5 += x if x < 0.  Result: F3 + F4 + F5.
_sh_p_cond:
    I1 = _sh_x;
    R8 = 0x3e000000;                      // 1/8
    R9 = 0;
    R3 = 0;
    R4 = 0;
    R5 = 0;
    R6 = 0;
    LCNTR = 128, DO _sh_cond_l UNTIL LCE;
        F1 = DM(I1, M6);
        COMP(F1, F8);
        IF GT F3 = F3 + F1;
        IF LE F4 = F4 - F1;
        COMP(F1, F9);
        IF LT F5 = F5 + F1;
_sh_cond_l: F6 = F6 + F9;
    F7 = F3 + F4;
    F0 = F7 + F5;
    JUMP _sh_emit;

// 14 abss: 96 x absolute short-word (SW) load and store of the low half of the bss word _sh_fd, adding 7; the word is cleared first and
//   read back as a normal word. Result: 96 x 7 = 672 (below 2^16: no wrap).
.PKBSS _sh_fd, 16384;
_sh_p_abss:
    R1 = 0;
    DM(_sh_fd) = R1;
    R3 = 7;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_abss_l UNTIL LCE;
        R0 = DM(_sh_fd) (SW);
        R2 = R0 + R3;
_sh_abss_l: DM(_sh_fd) = R2 (SW);
    R0 = DM(_sh_fd);
    F0 = FLOAT R0;
    JUMP _sh_emit;

// 15 absw: 96 x absolute normal-word loads and stores of the data page (_sh_ga) and two bss buffers (_sh_fe, _sh_ff): d += e, e ^= d, f += e
//   (mod 2^32), from d = 1, e = 3, f = 0. Result: the low 12 bits of f + 1.
.PKBSS _sh_fe, 16384;
.PKBSS _sh_ff, 16384;
_sh_p_absw:
    R1 = 1;
    DM(_sh_ga) = R1;
    R1 = 3;
    DM(_sh_fe) = R1;
    R1 = 0;
    DM(_sh_ff) = R1;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_absw_l UNTIL LCE;
        R0 = DM(_sh_ga);
        R1 = DM(_sh_fe);
        R2 = DM(_sh_ff);
        R0 = R0 + R1;
        R1 = R1 XOR R0;
        R2 = R2 + R1;
        DM(_sh_ga) = R0;
        DM(_sh_fe) = R1;
_sh_absw_l: DM(_sh_ff) = R2;
    R0 = DM(_sh_ff);
    R1 = 0xfff;
    R2 = R0 AND R1;
    R2 = R2 + 1;
    F0 = FLOAT R2;
    JUMP _sh_emit;

// 16 c4a: 96 iterations, R1 counts 1 to 96 and R2 = R1 AND 1 sets AZ. An odd count adds itself to R8 and stores itself (post-modify by 1),
//   an even one adds the previous load R3 to R7 and loads the word stored one step before it (post-modify by 1): each a compute with a
//   conditional transfer with an immediate offset. The 64 words of scratch are cleared first. Result: R7 + R8 + the store pointer's
//   advance in bytes (R7 = 1 + 3 + ... + 93 = 2209, R8 = 1 + 3 + ... + 95 = 2304, the pointer 48 words = 192 bytes).
_sh_p_c4a:
    I1 = R4;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = 32, DO _sh_c4a_z UNTIL LCE;
        DM(I1, M6) = R0;
_sh_c4a_z: DM(I1, M6) = R0;
    I1 = R4;
    I2 = R4;
    R1 = 0;
    R6 = 1;
    R7 = 0;
    R8 = 0;
    R3 = 0;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_c4a_l UNTIL LCE;
        R1 = R1 + R6;
        R2 = R1 AND R6;
        IF NE R8 = R8 + R1, DM(I1, 1) = R1;
_sh_c4a_l: IF EQ R7 = R7 + R3, R3 = DM(I2, 1);
    R2 = I1;
    R2 = R2 - R4;
    R7 = R7 + R8;
    R7 = R7 + R2;
    F0 = FLOAT R7;
    JUMP _sh_emit;

// 17 c4b: as 16 without the computes (the 32-bit conditional transfer, which the assembler keeps outside a hardware loop: a branch loop
//   counted in R9 here): the conditional store and load, then R7 = R7 + R3 in every iteration (also the odd ones, which add the load of the step before). Result: R7 + the store pointer's advance in bytes.
_sh_p_c4b:
    I1 = R4;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = 32, DO _sh_c4b_z UNTIL LCE;
        DM(I1, M6) = R0;
_sh_c4b_z: DM(I1, M6) = R0;
    I1 = R4;
    I2 = R4;
    R1 = 0;
    R6 = 1;
    R7 = 0;
    R3 = 0;
    R9 = 96;
    NOP;
_sh_c4b_l:
        R1 = R1 + R6;
        R2 = R1 AND R6;
        IF NE DM(I1, 1) = R1;
        IF EQ R3 = DM(I2, 1);
        R7 = R7 + R3;
        R10 = R9 - R6;
        R9 = PASS R10;
        IF NE JUMP _sh_c4b_l;
    R2 = I1;
    R2 = R2 - R4;
    R7 = R7 + R2;
    F0 = FLOAT R7;
    JUMP _sh_emit;

// 18 c7a: 96 iterations, R1 counts 1 to 96 and R2 = R1 AND 1 sets AZ. The store pointer I1 moves (MODIFY by M6) with a compute in odd
//   iterations (R8 += R1), the load pointer I2 in even ones (R7 += R3, R3 the running sum of R1): a conditional modify with a compute, each
//   way. Every iteration stores R1 at I1 (the scratch is cleared first). Result: R7 + R8 + the I1 and I2 advance in words + the word at I1.
_sh_p_c7a:
    I1 = R4;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = 32, DO _sh_c7a_z UNTIL LCE;
        DM(I1, M6) = R0;
_sh_c7a_z: DM(I1, M6) = R0;
    I1 = R4;
    I2 = R4;
    R1 = 0;
    R6 = 1;
    R7 = 0;
    R8 = 0;
    R3 = 0;
    NOP;
    NOP;
    LCNTR = 96, DO _sh_c7a_l UNTIL LCE;
        R1 = R1 + R6;
        DM(0, I1) = R1;
        R3 = R3 + R1;
        R2 = R1 AND R6;
        IF NE R8 = R8 + R1, MODIFY(I1, M6);
_sh_c7a_l: IF EQ R7 = R7 + R3, MODIFY(I2, M6);
    R2 = I1;
    R2 = R2 - R4;
    R5 = I2;
    R5 = R5 - R4;
    R7 = R7 + R8;
    R7 = R7 + R2;
    R7 = R7 + R5;
    R5 = DM(0, I1);
    R7 = R7 + R5;
    F0 = FLOAT R7;
    JUMP _sh_emit;

// 19 c7b: as 18 without the computes (R8 += R1 and R7 += R3 in every iteration), so the 32-bit conditional modify, in a branch loop counted in R9.
_sh_p_c7b:
    I1 = R4;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = 32, DO _sh_c7b_z UNTIL LCE;
        DM(I1, M6) = R0;
_sh_c7b_z: DM(I1, M6) = R0;
    I1 = R4;
    I2 = R4;
    R1 = 0;
    R6 = 1;
    R7 = 0;
    R8 = 0;
    R3 = 0;
    R9 = 96;
    NOP;
_sh_c7b_l:
        R1 = R1 + R6;
        DM(0, I1) = R1;
        R3 = R3 + R1;
        R8 = R8 + R1;
        R7 = R7 + R3;
        R2 = R1 AND R6;
        IF NE MODIFY(I1, M6);
        IF EQ MODIFY(I2, M6);
        R10 = R9 - R6;
        R9 = PASS R10;
        IF NE JUMP _sh_c7b_l;
    R2 = I1;
    R2 = R2 - R4;
    R5 = I2;
    R5 = R5 - R4;
    R7 = R7 + R8;
    R7 = R7 + R2;
    R7 = R7 + R5;
    R5 = DM(0, I1);
    R7 = R7 + R5;
    F0 = FLOAT R7;
    JUMP _sh_emit;

// 20 cslot: as 5 (a delayed jump back, taken 95 times, not taken once, F4 accumulated before the counter) with the slots NOP and
//   `IF NE DM(I1, 1) = R1`: the counter is stored in every iteration the jump is taken and not in the last one (the condition is the
//   jump's, set by the last write of R1; the first slot does not touch the flags). Result: F4 as in 5, plus the first and the last stored word (95 and 1: 96).
_sh_p_cslot:
    I1 = R4;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = 32, DO _sh_cslot_z UNTIL LCE;
        DM(I1, M6) = R0;
_sh_cslot_z: DM(I1, M6) = R0;
    I1 = R4;
    I3 = R4;
    R1 = 96;
    R6 = 1;
    R2 = 0x3d800000;                      // 1/16
    R5 = 0x3f400000;                      // 0.75
    R3 = 0;
    R4 = 0;
    NOP;
_sh_cslot_l:
    F7 = F3 + F2;
    F3 = F7 * F5;
    F4 = F4 + F3;
    R7 = R1 - R6;
    R1 = PASS R7;
    IF NE JUMP _sh_cslot_l (DB);
        NOP;
        IF NE DM(I1, 1) = R1;
    R0 = DM(0, I3);
    R2 = DM(94, I3);
    R0 = R0 + R2;
    F1 = FLOAT R0;
    F0 = F4 + F1;
    JUMP _sh_emit;

_sh_note_on:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.VAR _sh_n = 128;
.VAR _sh_ga = 0;
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _sh_desc;
.VAR _sh_desc = DK_MAGIC;
.VAR _sh_desc1 = DK_MACHINE_V1;
.VAR _sh_desc2 = 1;
.VAR _sh_desc3 = 1;
.VAR _sh_desc4 = 528;                   // the probes' 512 bytes and the 4-word head
.VAR _sh_desc5 = 16;                    // the head is cleared at note-on
.VAR _sh_desc6 = 3;
.VAR _sh_desc7 = 0;
// .
