// alexdorfler/smash: three effect slots in a row, one effect of the FX contract (<dk/gen/fx.h>), stereo, planar blocks (32 left, then 32 right).
// Knobs: FX1 AMT1 FX2 AMT2 FX3 AMT3 (a type of src/smash.h, 0 .. 1) and BAND (0 all, 1 low, 2 mid, 3 high). The amount a is smoothed once per block.
// The formulas are fitted to measurements of input and output; tests/rig/ref holds the model's blocks (tests/gen_ref.py).
//   GAIN    10^((48 a - 24) / 20)
//   SOFT    u / (1 + |u|), u = x / (1 - a / 2)
//   HARD    x within +-c, c = 0.5 - 0.4 sqrt(a)          FUZZ   x within -c / 2 .. c
//   HALF    the negative half times 1 - a                 FULL   the negative half times 1 - 2 a
//   PHASE   0.5 sin(2 pi (1 + 24 a^2) x)
//   FLANG   a line of 47 + (6.3 + 659.4 a) (0.5 - 0.5 cos) samples at 0.2 Hz, feedback -0.8; half wet, or FLANGW all wet
//   RING    a sine with a whole period of round(48000 / (111.4 + 1003 a^2)) samples; half wet, or RINGW all wet
//   filters a trapezoidal state-variable filter at 20 1000^a Hz with Q 0.5, 3 or 10
// BAND splits with a second-order Butterworth low pass at 264 Hz and high pass at 5 kHz; the mid is the rest. The bands that are not chosen pass.
// Last a DC blocker, y = 0.995 (y1 + x - x1), and a limit of +-7.9 (the level bound of the contract is 8).
// The formulas take 1.0 as full scale. On the master 0.5 is full scale (measured on the device at its USB output): the input is doubled, the output halved.

#include "dk_fx.inc"
#include "dsp/util/recip.inc"
#include "dsp/util/exp2.inc"
#include "dsp/util/tan.inc"
#include "smash.h"

// A slot's words (32 a slot, from the state's start).
#define S_TYPE 0
#define S_AMT 1
#define S_PHASE 2
#define S_W 3
#define S_Z 4
#define S_FB 8
#define S_DELAY 10
#define S_SLOT_WORDS 32
#define S_SLOT_B 128
// The common words.
#define C_DC 96
#define C_BAND 100
#define C_OUT 110
#define C_IN 111
#define C_PARAMS 112
#define C_ON 113
#define C_REST_B 512
#define C_READY 108
#define RING_PART_WORDS 3072
// A slot's two lines of 1024 words.
#define RING_SLOT_B 8192
#define RING_MASK 1023

.SECTION/PM seg_pmco;
.GLOBAL _smash_process;

// sin(pi u) for u in -1 .. 1: u (1 - u^2) P(u^2), at most 3e-7 off. OUT, A, B and CR/CF are temporaries; OUT must not be U. F15 = 1.0.
#define SM_SIN(OUT, U, A, B, CR, CF) \
    A = U * U; \
    CR = 0x3bc12d12; \
    OUT = CF * A; \
    CR = 0xbd984112; \
    OUT = OUT + CF; \
    OUT = OUT * A; \
    CR = 0x3f061377; \
    OUT = OUT + CF; \
    OUT = OUT * A; \
    CR = 0xc001ab53; \
    OUT = OUT + CF; \
    OUT = OUT * A; \
    CR = 0x40490fd7; \
    OUT = OUT + CF; \
    B = F15 - A; \
    OUT = OUT * B; \
    OUT = OUT * U

// One step of a state-variable filter: F5 = x, the states in F14 and F15, F10 .. F12 = a1 .. a3. F2 = the band, F3 = the low.
#define SM_SVF \
    F3 = F5 - F15; \
    F0 = F10 * F14; \
    F1 = F11 * F3; \
    F2 = F0 + F1; \
    F0 = F11 * F14; \
    F1 = F12 * F3; \
    F0 = F0 + F1; \
    F3 = F0 + F15; \
    F0 = F2 + F2; \
    F14 = F0 - F14; \
    F0 = F3 + F3; \
    F15 = F0 - F15

// Slot N with its parameter words: I2 = its words, R12 = its lines, R6 = the type, F8 = the amount as the knob has it.
#define SM_SLOT(N, TW, AW) \
    I3 = DM(C_PARAMS, I5); \
    R6 = DM(TW, I3); \
    R8 = DM(AW, I3); \
    R0 = I5; \
    R1 = N * S_SLOT_B; \
    R1 = R0 + R1; \
    I2 = R1; \
    R0 = _sm_rings; \
    R1 = N * RING_SLOT_B; \
    R12 = R0 + R1; \
    CALL _sm_slot

_smash_process:                           // R4 = state, R8 = dk_fx_in, R12 = the parameter words
    I5 = R4;
    I2 = R8;
    I3 = R12;
    DM(C_PARAMS, I5) = R12;
    R0 = DM(DK_FX_IN_W_IN, I2);
    I0 = R0;
    R0 = DM(DK_FX_IN_W_OUT, I2);
    I1 = R0;
    DM(C_OUT, I5) = R0;
    R7 = DM(C_READY, I5);
    R0 = 2;
    COMP(R7, R0);
    IF LT JUMP _sm_start;
    R0 = DM(SMASH_BAND_WORD, I3);
    R1 = 0;
    F0 = MAX(F0, F1);
    R1 = 0x40400000;
    F0 = MIN(F0, F1);
    R1 = 0x3c800000;                      // 1 / 64: a knob on a step's first value can come out just below it
    F0 = F0 + F1;
    R13 = TRUNC F0;                       // the band
    DM(C_ON, I5) = R13;
    R13 = PASS R13;
    IF NE JUMP _sm_split;
    LCNTR = DK_FX_BLOCK, DO _sm_copy UNTIL LCE;
        R0 = DM(I0, M6);
        F0 = F0 + F0;
_sm_copy: DM(I1, M6) = R0;
    JUMP _sm_slots;

// The first two blocks: clear the lines, 3072 words a block, dry meanwhile. They are not part of the state, which the adapter clears in one block:
// with them, that block would be the effect's highest load.
_sm_start:
    R0 = 1;
    R0 = R7 + R0;
    DM(C_READY, I5) = R0;
    R0 = _sm_rings;
    R1 = 12288;                           // RING_PART_WORDS
    R7 = PASS R7;
    IF NE R0 = R0 + R1;
    I4 = R0;
    R2 = 0;
    LCNTR = RING_PART_WORDS, DO _sm_start_ring UNTIL LCE;
_sm_start_ring: DM(I4, M6) = R2;
    LCNTR = DK_FX_BLOCK, DO _sm_start_copy UNTIL LCE;
        R0 = DM(I0, M6);
        NOP;
_sm_start_copy: DM(I1, M6) = R0;
    R0 = 0;
    JUMP (M13, I13);

// ---- The band to OUT, the rest of the signal to REST ----
_sm_split:
    R0 = I5;
    R1 = C_REST_B;
    R0 = R0 + R1;
    I4 = R0;
    R0 = I5;
    R1 = 400;                             // C_BAND words
    R0 = R0 + R1;
    I2 = R0;                              // low L, high L, low R, high R: two states each
    LCNTR = 2, DO _sm_split_side UNTIL LCE;
        LCNTR = DK_BLOCK, DO _sm_split_end UNTIL LCE;
            R5 = DM(I0, M6);
            F5 = F5 + F5;
            R10 = 0x3f79d1fa;             // 264 Hz
            R11 = 0x3c8a24f9;
            R12 = 0x3998c7ea;
            R14 = DM(0, I2);
            R15 = DM(1, I2);
            SM_SVF;
            DM(0, I2) = R14;
            DM(1, I2) = R15;
            F6 = PASS F3;                 // the low
            R10 = 0x3f2078ef;             // 5 kHz
            R11 = 0x3e59e464;
            R12 = 0x3d93edc8;
            R14 = DM(2, I2);
            R15 = DM(3, I2);
            SM_SVF;
            DM(2, I2) = R14;
            DM(3, I2) = R15;
            R1 = 0x3fb504f3;
            F0 = F2 * F1;
            F0 = F5 - F0;
            F7 = F0 - F3;                 // the high
            F0 = F5 - F6;
            F0 = F0 - F7;                 // the mid
            R1 = 1;
            COMP(R13, R1);
            IF EQ F0 = PASS F6;
            R1 = 3;
            COMP(R13, R1);
            IF EQ F0 = PASS F7;
            F1 = F5 - F0;
            DM(I4, M6) = R1;
            NOP;
_sm_split_end: DM(I1, M6) = R0;
        R0 = I2;
        R1 = 16;
        R0 = R0 + R1;
        I2 = R0;
        NOP;
_sm_split_side: NOP;

_sm_slots:
    SM_SLOT(0, SMASH_FX1_WORD, SMASH_AMT1_WORD);
    SM_SLOT(1, SMASH_FX2_WORD, SMASH_AMT2_WORD);
    SM_SLOT(2, SMASH_FX3_WORD, SMASH_AMT3_WORD);

// ---- The other bands, the DC blocker and the limit ----
    R0 = DM(C_OUT, I5);
    I0 = R0;
    I1 = R0;
    R0 = DM(C_ON, I5);
    R0 = PASS R0;
    IF EQ JUMP _sm_dc;
    R0 = I5;
    R1 = C_REST_B;
    R0 = R0 + R1;
    I4 = R0;
    LCNTR = DK_FX_BLOCK, DO _sm_rest UNTIL LCE;
        R0 = DM(0, I1);
        R1 = DM(I4, M6);
        F0 = F0 + F1;
        NOP;
_sm_rest: DM(I1, M6) = R0;
    I1 = I0;
_sm_dc:
    R0 = I5;
    R1 = 384;                             // C_DC words
    R0 = R0 + R1;
    I4 = R0;
    R8 = 0x3f7eb852;                      // 0.995
    R9 = 0x417ccccd;                      // 2 x 7.9
    R10 = 0x3f000000;
    LCNTR = 2, DO _sm_dc_side UNTIL LCE;
        R4 = DM(0, I4);                   // the side's last input and output
        R5 = DM(1, I4);
        LCNTR = DK_BLOCK, DO _sm_dc_end UNTIL LCE;
            R0 = DM(I0, M6);
            F1 = F0 - F4;
            F4 = PASS F0;
            F1 = F1 + F5;
            F5 = F1 * F8;
            F0 = CLIP F5 BY F9;
            F0 = F0 * F10;
_sm_dc_end: DM(I1, M6) = R0;
        DM(I4, M6) = R4;
        DM(I4, M6) = R5;
        NOP;
_sm_dc_side: NOP;
    R0 = DK_FX_OK;
    JUMP (M13, I13);

// ---- One slot, in place on OUT ----
_sm_slot:
    R1 = 0;
    F6 = MAX(F6, F1);
    F8 = MAX(F8, F1);
    R15 = 0x3f800000;                     // 1.0 from here on
    F8 = MIN(F8, F15);
    R1 = 0x41a40000;                      // 20.5
    F6 = MIN(F6, F1);
    R1 = 0x3c800000;                      // 1 / 64, as for the band
    F6 = F6 + F1;
    R6 = TRUNC F6;                        // the type
    R0 = 1;
    R5 = R6 + R0;                         // plus one: 0 is the state as the adapter zeroed it
    R0 = DM(S_TYPE, I2);
    COMP(R0, R5);
    IF NE JUMP _sm_change;
    R0 = DM(S_AMT, I2);
    R1 = 0x3e800000;
    F2 = F8 - F0;
    F2 = F2 * F1;
    F8 = F0 + F2;
_sm_go:
    DM(S_AMT, I2) = R8;
    R0 = DM(C_OUT, I5);
    I0 = R0;
    R6 = PASS R6;
    IF EQ JUMP _sm_ret;
    R0 = SMASH_T_GAIN;
    COMP(R6, R0);
    IF EQ JUMP _sm_gain;
    R0 = SMASH_T_SOFT;
    COMP(R6, R0);
    IF EQ JUMP _sm_soft;
    R0 = SMASH_T_HALF;
    COMP(R6, R0);
    IF LT JUMP _sm_clip;
    R0 = SMASH_T_PHASE;
    COMP(R6, R0);
    IF LT JUMP _sm_rect;
    IF EQ JUMP _sm_phase;
    R0 = SMASH_T_RING;
    COMP(R6, R0);
    IF LT JUMP _sm_flang;
    R0 = SMASH_T_FILTER;
    COMP(R6, R0);
    IF LT JUMP _sm_ring;
    JUMP _sm_filter;
_sm_ret:
    RTS;

// Another type: clear the slot's words. A flanger's sweep then starts at 47 samples and grows by less than a sample a sample, so of its lines only
// the last 64 words of each side are read before they are written: clear those.
_sm_change:
    R2 = 0;
    I4 = I2;
    LCNTR = S_SLOT_WORDS, DO _sm_clear UNTIL LCE;
        NOP;
        NOP;
_sm_clear: DM(I4, M6) = R2;
    DM(S_TYPE, I2) = R5;
    R0 = SMASH_T_FLANG;
    COMP(R6, R0);
    IF LT JUMP _sm_go;
    R0 = SMASH_T_FLANGW;
    COMP(R6, R0);
    IF GT JUMP _sm_go;
    R0 = 3840;                            // 1024 - 64 words
    R0 = R12 + R0;
    I4 = R0;
    LCNTR = 64, DO _sm_clear_ring UNTIL LCE;
        DM(1024, I4) = R2;
        NOP;
_sm_clear_ring: DM(I4, M6) = R2;
    JUMP _sm_go;

_sm_gain:
    R1 = 0x40ff1fc4;                      // log2 of 48 dB
    F2 = F8 * F1;
    R1 = 0xc07f1fc4;
    F2 = F2 + F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    F8 = PASS F0;
    LCNTR = DK_FX_BLOCK, DO _sm_gain_end UNTIL LCE;
        R0 = DM(0, I0);
        F0 = F0 * F8;
        NOP;
_sm_gain_end: DM(I0, M6) = R0;
    RTS;

_sm_soft:
    R1 = 0x3f000000;
    F0 = F8 * F1;
    F2 = F15 - F0;
    R14 = 0x40000000;
    DK_RECIP(F8, F2, F14, F3);            // 1 / (1 - a / 2)
    LCNTR = DK_FX_BLOCK, DO _sm_soft_end UNTIL LCE;
        R0 = DM(0, I0);
        F4 = F0 * F8;
        F2 = ABS F4;
        F2 = F2 + F15;
        DK_RECIP(F1, F2, F14, F3);
        F0 = F4 * F1;
        NOP;
_sm_soft_end: DM(I0, M6) = R0;
    RTS;

_sm_clip:                                 // HARD and FUZZ
    R1 = 0x2b8cbccc;                      // sqrt(a) = a / sqrt(a), a at least 1e-12
    F8 = MAX(F8, F1);
    R4 = 0x3f000000;
    R5 = 0x3fc00000;
    DK_RSQRT(F9, F8, F4, F5, F2, F3);
    F0 = F8 * F9;
    R1 = 0x3ecccccd;
    F0 = F0 * F1;
    F8 = F4 - F0;                         // c
    F9 = -F8;
    F1 = F9 * F4;
    R0 = SMASH_T_FUZZ;
    COMP(R6, R0);
    IF EQ F9 = PASS F1;
    LCNTR = DK_FX_BLOCK, DO _sm_clip_end UNTIL LCE;
        R0 = DM(0, I0);
        F0 = MIN(F0, F8);
        F0 = MAX(F0, F9);
        NOP;
_sm_clip_end: DM(I0, M6) = R0;
    RTS;

_sm_rect:                                 // HALF and FULL
    F9 = F15 - F8;
    F1 = F9 - F8;
    R0 = SMASH_T_FULL;
    COMP(R6, R0);
    IF EQ F9 = PASS F1;
    R4 = 0;
    LCNTR = DK_FX_BLOCK, DO _sm_rect_end UNTIL LCE;
        R0 = DM(0, I0);
        F1 = MIN(F0, F4);
        F0 = MAX(F0, F4);
        F1 = F1 * F9;
        F0 = F0 + F1;
        NOP;
_sm_rect_end: DM(I0, M6) = R0;
    RTS;

_sm_phase:
    F0 = F8 * F8;
    R1 = 0x41c00000;
    F0 = F0 * F1;
    F8 = F0 + F15;                        // turns of the sine per 1.0
    R9 = 0x3f000000;
    LCNTR = DK_FX_BLOCK, DO _sm_phase_end UNTIL LCE;
        R0 = DM(0, I0);
        F2 = F0 * F8;
        R3 = FIX F2;
        F3 = FLOAT R3;
        F2 = F2 - F3;
        F2 = F2 + F2;                     // half turns, -1 .. 1
        SM_SIN(F0, F2, F3, F4, R1, F1);
        F0 = F0 * F9;
        NOP;
_sm_phase_end: DM(I0, M6) = R0;
    RTS;

_sm_ring:
    F0 = F8 * F8;
    R1 = 0x447ac000;
    F0 = F0 * F1;
    R1 = 0x42decccd;
    F2 = F0 + F1;
    R14 = 0x40000000;
    DK_RECIP(F0, F2, F14, F3);
    R1 = 0x473b8000;                      // 48000
    F0 = F0 * F1;
    R1 = 0x3f000000;
    F0 = F0 + F1;
    R0 = TRUNC F0;
    F2 = FLOAT R0;
    DK_RECIP(F0, F2, F14, F3);
    F10 = F0 + F0;                        // half turns a sample
    R11 = DM(S_PHASE, I2);
    R12 = 0x3f800000;                     // wet
    R13 = 0;                              // dry
    R5 = 0x3f000000;
    R0 = SMASH_T_RING;
    COMP(R6, R0);
    IF EQ F12 = PASS F5;
    COMP(R6, R0);                         // PASS set the flags
    IF EQ F13 = PASS F5;
    LCNTR = DK_BLOCK, DO _sm_ring_end UNTIL LCE;
        F11 = F11 + F10;
        F0 = F11 - F14;
        COMP(F11, F15);
        IF GE F11 = PASS F0;
        SM_SIN(F0, F11, F3, F4, R1, F1);
        F0 = F0 * F12;
        F0 = F0 + F13;
        R1 = DM(32, I0);
        F1 = F1 * F0;
        DM(32, I0) = R1;
        R1 = DM(0, I0);
        F1 = F1 * F0;
        NOP;
_sm_ring_end: DM(I0, M6) = R1;
    DM(S_PHASE, I2) = R11;
    RTS;

_sm_flang:                                // the sweep: one target a block, the delay ramps to it
    R11 = DM(S_PHASE, I2);
    R1 = 0x398bcf65;                      // 0.2 Hz: half turns a block
    F11 = F11 + F1;
    R14 = 0x40000000;
    F0 = F11 - F14;
    COMP(F11, F15);
    IF GE F11 = PASS F0;
    DM(S_PHASE, I2) = R11;
    R1 = 0x3f000000;                      // 0.5 - 0.5 cos = sin^2 of half the angle
    F2 = F11 * F1;
    SM_SIN(F0, F2, F3, F4, R1, F1);
    F0 = F0 * F0;
    R1 = 0x4424d99a;
    F2 = F8 * F1;
    R1 = 0x40c9999a;
    F2 = F2 + F1;
    F0 = F0 * F2;
    R1 = 0x423c0000;
    F9 = F0 + F1;                         // the target
    R10 = DM(S_DELAY, I2);
    R10 = PASS R10;
    IF EQ R10 = PASS R9;                  // the first block
    DM(S_DELAY, I2) = R9;
    F0 = F9 - F10;
    R1 = 0x3d000000;
    F11 = F0 * F1;                        // the step
    R7 = 0x3f800000;                      // wet
    R8 = 0;                               // dry
    R5 = 0x3f000000;
    R0 = SMASH_T_FLANG;
    COMP(R6, R0);
    IF EQ F7 = PASS F5;
    COMP(R6, R0);                         // PASS set the flags
    IF EQ F8 = PASS F5;
    R13 = DM(S_W, I2);
    R14 = RING_MASK;
    LCNTR = DK_BLOCK, DO _sm_flang_end UNTIL LCE;
        F10 = F10 + F11;
        R4 = TRUNC F10;
        F5 = FLOAT R4;
        F5 = F10 - F5;                    // the fraction
        R0 = LSHIFT R13 BY 2;
        R0 = R0 + R12;
        I1 = R0;                          // where this sample goes
        R0 = R13 - R4;
        R1 = R0 AND R14;
        R1 = LSHIFT R1 BY 2;
        R1 = R1 + R12;
        I4 = R1;                          // the newer tap
        R1 = 1;
        R0 = R0 - R1;
        R0 = R0 AND R14;
        R0 = LSHIFT R0 BY 2;
        R0 = R0 + R12;
        I3 = R0;                          // the older tap
        R0 = DM(0, I0);
        R1 = DM(S_FB, I2);
        R2 = 0x3f4ccccd;
        F1 = F1 * F2;
        F1 = F0 - F1;
        DM(0, I1) = R1;
        R3 = DM(0, I4);
        R4 = DM(0, I3);
        F4 = F4 - F3;
        F4 = F4 * F5;
        F3 = F3 + F4;
        DM(S_FB, I2) = R3;
        F0 = F0 * F8;
        F3 = F3 * F7;
        F6 = F0 + F3;                     // the left, written last
        R0 = DM(32, I0);
        R1 = DM(9, I2);
        F1 = F1 * F2;
        F1 = F0 - F1;
        DM(1024, I1) = R1;
        R3 = DM(1024, I4);
        R4 = DM(1024, I3);
        F4 = F4 - F3;
        F4 = F4 * F5;
        F3 = F3 + F4;
        DM(9, I2) = R3;
        F0 = F0 * F8;
        F3 = F3 * F7;
        F0 = F0 + F3;
        DM(32, I0) = R0;
        R1 = 1;
        R13 = R13 + R1;
        R13 = R13 AND R14;
_sm_flang_end: DM(I0, M6) = R6;
    DM(S_W, I2) = R13;
    RTS;

_sm_filter:
    R0 = SMASH_T_FILTER;
    R6 = R6 - R0;                         // 0 .. 8: the mode times 3 plus the Q
    R13 = 0;
    R0 = 3;
    COMP(R6, R0);
    IF LT JUMP _sm_filter_q;
    R13 = 1;
    R6 = R6 - R0;
    COMP(R6, R0);
    IF LT JUMP _sm_filter_q;
    R13 = 2;
    R6 = R6 - R0;
_sm_filter_q:                             // R13 = 0 low, 1 band, 2 high; F9 = 1 / Q
    R9 = 0x40000000;
    R0 = 1;
    R1 = 0x3eaaaaab;
    COMP(R6, R0);
    IF EQ F9 = PASS F1;
    R1 = 0x3dcccccd;
    COMP(R6, R0);
    IF GT F9 = PASS F1;
    R1 = 0x411f73da;                      // log2 1000
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x39da740e;                      // 20 Hz / 48 kHz
    F2 = F0 * F1;
    DK_TAN(F7, F2, F3, F4, F5, R1, F1);   // g
    F0 = F7 + F9;
    F0 = F0 * F7;
    F2 = F0 + F15;
    R4 = 0x40000000;
    DK_RECIP(F10, F2, F4, F0);            // a1
    F11 = F10 * F7;
    F12 = F11 * F7;
    R0 = 1;
    R13 = R13 - R0;                       // below 0 low, 0 band, above 0 high
    I4 = I2;
    LCNTR = 2, DO _sm_filter_side UNTIL LCE;
        R14 = DM(S_Z, I4);
        R15 = DM(5, I4);
        LCNTR = DK_BLOCK, DO _sm_filter_end UNTIL LCE;
            R5 = DM(0, I0);
            SM_SVF;
            F0 = F9 * F2;
            F0 = F5 - F0;
            F0 = F0 - F3;
            R13 = PASS R13;
            IF LT F0 = PASS F3;
            R13 = PASS R13;
            IF EQ F0 = PASS F2;
            NOP;
_sm_filter_end: DM(I0, M6) = R0;
        DM(S_Z, I4) = R14;
        DM(5, I4) = R15;
        R0 = DM(I4, M6);
        R0 = DM(I4, M6);
        NOP;
_sm_filter_side: NOP;
    RTS;

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _smash_desc;
.VAR _smash_desc = DK_FX_MAGIC;
.VAR _smash_desc1 = DK_FX_V1;
.VAR _smash_desc2 = SMASH_KNOBS;
.VAR _smash_desc3 = 1024;
.VAR _smash_desc4 = 1;
.VAR _smash_desc5 = 0;

// The flangers' lines, two of 1024 words a slot: cleared by the effect itself.
.PKBSS _sm_rings, 24576;
