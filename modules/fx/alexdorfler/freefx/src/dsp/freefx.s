// alexdorfler/freefx: the effect processor of a classic groovebox, one effect of the FX contract (<dk/gen/fx.h>) with sixteen types.
// Knobs: TYPE (p0, 0 .. 15.9: the type is its integer part), EDIT1 (p1) and EDIT2 (p2), 0 .. 1. The type numbers are in src/freefx.h; a type that is
// not written yet passes the input. A change of TYPE clears the state and the delay lines and plays that block dry. EDIT1 and EDIT2 are smoothed
// once per block (a quarter of the way).
// Blocks are planar: 32 left, then 32 right. Every type reads left at (0, I0) and right at (32, I0) and writes the same places of I1; _ffx_done
// limits the output to +-7.9 (the level bound of the contract is 8).
//
// Types (e1 = EDIT1, e2 = EDIT2):
//   SHORT DELAY   d = 48 + 8000 e1^2 samples (1 .. 168 ms), each side repeats into the other: wet and feedback 0.7 e2
//   CHO/FLG       rate 0.05 2^(7 e1) Hz (0 at e1 = 0), centre 96 + 576 (1 - e2) samples, sweep 0.6 of it, feedback 0.7 e2, the sides in opposite phase
//   PHASER        four first-order allpasses, 200 Hz .. 6.4 kHz, rate as CHO/FLG, feedback 0.6 e2, half wet at e2 = 1
//   RING MOD      a sine of 20 2^(8 e1) Hz, balance e2
//   COMPRESSOR    the louder side's envelope v (attack 2^-(2 + 9 e2) a sample, release 2^-13): gain (1 + s) / (1 + s v), s = 8 e1
//   DISTORTION    the sum of both sides, tanh of 2^(8 e1) times it, a 7.6 kHz one-pole, level e2
//   DECIMATOR     hold at 48 kHz 2^(-6 e1), truncation to steps of 2^(-15 + 13.5 e2)
//   EQ            shelves at 200 Hz (e1) and 5 kHz (e2), +-15 dB, flat at the knob's middle
//   LPF, HPF      a state-variable filter (trapezoidal), 30 2^(9 e1) Hz, 1 / Q = 2 - 1.88 e2

#include "dk_fx.inc"
#include "dsp/util/recip.inc"
#include "dsp/util/exp2.inc"
#include "dsp/util/tan.inc"
#include "freefx.h"

// State words. 0 .. 4 belong to the frame, the rest to the running type.
#define S_TYPE 0
#define S_E1 1
#define S_E2 2
#define S_W 3
#define S_PHASE 4
#define S_A 5
#define S_B 6
#define S_C 7
#define S_D 8
#define S_E 9
#define S_F 10
#define S_G 11
#define S_H 12
#define S_Z 16
#define S_WORDS 64
#define S_RING_L_B 256
#define S_RING_R_B 33024
#define RING_WORDS 8192
#define RING_MASK 8191

.SECTION/PM seg_pmco;
.GLOBAL _freefx_process;

// The sample D (a float, 1 .. 8190) frames back in the ring at byte address BASE, linearly interpolated. R15 = write index, R14 = mask.
#define FFX_TAP(OUTR, OUTF, D, BASE) \
    R0 = TRUNC D; \
    F1 = FLOAT R0; \
    F1 = D - F1; \
    R0 = R15 - R0; \
    R0 = R0 AND R14; \
    R2 = LSHIFT R0 BY 2; \
    R2 = R2 + BASE; \
    I4 = R2; \
    OUTR = DM(0, I4); \
    R2 = 1; \
    R0 = R0 - R2; \
    R0 = R0 AND R14; \
    R2 = LSHIFT R0 BY 2; \
    R2 = R2 + BASE; \
    I4 = R2; \
    R2 = DM(0, I4); \
    F2 = F2 - OUTF; \
    F2 = F2 * F1; \
    OUTF = OUTF + F2

// One sample of a first-order allpass: y = s - a x, s = x + a y. X and Y are R/F pairs, the state is word W, F7 = a.
#define FFX_AP(W, FX, FY) \
    R0 = DM(W, I5); \
    F1 = F7 * FX; \
    FY = F0 - F1; \
    F1 = F7 * FY; \
    F0 = FX + F1; \
    DM(W, I5) = R0

_freefx_process:                          // R4 = state, R8 = dk_fx_in, R12 = the parameter words
    I5 = R4;
    I2 = R8;
    I3 = R12;
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    R0 = DM(FREEFX_TYPE_WORD, I3);
    R1 = 0;
    F0 = MAX(F0, F1);
    R1 = 0x41700000;
    F0 = MIN(F0, F1);
    R6 = TRUNC F0;                        // the type
    R0 = DM(FREEFX_EDIT1_WORD, I3);
    R1 = 0;
    F0 = MAX(F0, F1);
    R2 = 0x3f800000;
    F8 = MIN(F0, F2);                     // e1
    R0 = DM(FREEFX_EDIT2_WORD, I3);
    F0 = MAX(F0, F1);
    F9 = MIN(F0, F2);                     // e2
    R0 = 1;
    R5 = R6 + R0;                         // the type plus one: 0 is the state as the adapter zeroed it
    R0 = DM(S_TYPE, I5);
    COMP(R0, R5);
    IF NE JUMP _ffx_change;
    R1 = 0x3e800000;                          // smooth the knobs
    R0 = DM(S_E1, I5);
    F2 = F8 - F0;
    F2 = F2 * F1;
    F8 = F0 + F2;
    R0 = DM(S_E2, I5);
    F2 = F9 - F0;
    F2 = F2 * F1;
    F9 = F0 + F2;
    DM(S_E1, I5) = R8;
    DM(S_E2, I5) = R9;
    R0 = FREEFX_T_SHORT;
    COMP(R6, R0);
    IF EQ JUMP _ffx_short;
    R0 = FREEFX_T_CHORUS;
    COMP(R6, R0);
    IF EQ JUMP _ffx_chorus;
    R0 = FREEFX_T_PHASER;
    COMP(R6, R0);
    IF EQ JUMP _ffx_phaser;
    R0 = FREEFX_T_RING;
    COMP(R6, R0);
    IF EQ JUMP _ffx_ring;
    R0 = FREEFX_T_COMP;
    COMP(R6, R0);
    IF EQ JUMP _ffx_comp;
    R0 = FREEFX_T_DIST;
    COMP(R6, R0);
    IF EQ JUMP _ffx_dist;
    R0 = FREEFX_T_DECI;
    COMP(R6, R0);
    IF EQ JUMP _ffx_deci;
    R0 = FREEFX_T_EQ;
    COMP(R6, R0);
    IF EQ JUMP _ffx_eq;
    R0 = FREEFX_T_LPF;
    COMP(R6, R0);
    IF EQ JUMP _ffx_filter;
    R0 = FREEFX_T_HPF;
    COMP(R6, R0);
    IF EQ JUMP _ffx_filter;
    JUMP _ffx_dry;

// Another type: clear the state, and the delay lines unless the adapter just did.
_ffx_change:
    R2 = 0;
    R0 = PASS R0;
    I4 = I5;
    LCNTR = S_WORDS, DO _ffx_clear UNTIL LCE;
        NOP;
        NOP;
_ffx_clear: DM(I4, M6) = R2;
    IF EQ JUMP _ffx_fresh;
    LCNTR = RING_WORDS, DO _ffx_clear_ring UNTIL LCE;
_ffx_clear_ring: DM(I4, M6) = R2;
    LCNTR = RING_WORDS, DO _ffx_clear_ring2 UNTIL LCE;
_ffx_clear_ring2: DM(I4, M6) = R2;
_ffx_fresh:
    DM(S_TYPE, I5) = R5;
    DM(S_E1, I5) = R8;
    DM(S_E2, I5) = R9;
_ffx_dry:
    LCNTR = DK_FX_BLOCK, DO _ffx_copy UNTIL LCE;
        R0 = DM(I0, M6);
        NOP;
_ffx_copy: DM(I1, M6) = R0;
    JUMP _ffx_done;

// ---- SHORT DELAY and CHO/FLG: set the delay targets F10 (left) and F11 (right), feedback F7, wet F5, then the shared loop ----
_ffx_short:
    F0 = F8 * F8;
    R1 = 0x45fa0000;
    F0 = F0 * F1;
    R1 = 0x42400000;
    F10 = F0 + F1;
    F11 = PASS F10;
    R1 = 0x3f333333;
    F7 = F9 * F1;
    F5 = PASS F7;
    R0 = 1;
    DM(S_E, I5) = R0;                     // cross
    JUMP _ffx_delay;
_ffx_chorus:
    CALL _ffx_lfo;                        // F0 = the triangle, -1 .. 1
    R1 = 0x3f800000;
    F2 = F1 - F9;
    R1 = 0x44100000;
    F2 = F2 * F1;
    R1 = 0x42c00000;
    F2 = F2 + F1;                         // the centre
    R1 = 0x3f19999a;
    F3 = F2 * F1;
    F3 = F3 * F0;
    F10 = F2 + F3;
    F11 = F2 - F3;
    R1 = 0x3f333333;
    F7 = F9 * F1;
    F5 = PASS F1;
    R0 = 0;
    DM(S_E, I5) = R0;
_ffx_delay:
    DM(S_F, I5) = R5;                     // wet
    DM(S_G, I5) = R7;                     // feedback
    R0 = DM(S_A, I5);                     // the delays of the last block; 0: the first block
    R1 = DM(S_B, I5);
    R0 = PASS R0;
    IF EQ R0 = R10;
    R2 = DM(S_A, I5);
    R2 = PASS R2;
    IF EQ R1 = R11;
    DM(S_A, I5) = R10;
    DM(S_B, I5) = R11;
    F2 = F10 - F0;
    F3 = F11 - F1;
    R4 = 0x3d000000;
    F2 = F2 * F4;
    F3 = F3 * F4;
    DM(S_C, I5) = R2;                     // the steps
    DM(S_D, I5) = R3;
    R10 = R0;
    R11 = R1;
    R15 = DM(S_W, I5);
    R14 = RING_MASK;
    R0 = I5;
    R1 = S_RING_L_B;
    R12 = R0 + R1;
    R1 = S_RING_R_B;
    R13 = R0 + R1;
    LCNTR = DK_BLOCK, DO _ffx_delay_end UNTIL LCE;
        R0 = DM(S_C, I5);
        F10 = F10 + F0;
        R0 = DM(S_D, I5);
        F11 = F11 + F0;
        FFX_TAP(R8, F8, F10, R12);        // the left line
        FFX_TAP(R9, F9, F11, R13);        // the right line
        R5 = DM(0, I0);
        R6 = DM(32, I0);
        R0 = DM(S_F, I5);
        F1 = F8 * F0;
        F1 = F5 + F1;
        DM(0, I1) = R1;
        F1 = F9 * F0;
        F1 = F6 + F1;
        DM(32, I1) = R1;
        R0 = DM(S_E, I5);                 // cross: the lines feed each other
        R1 = R8;
        R2 = R9;
        R0 = PASS R0;
        IF NE R1 = R9;
        IF NE R2 = R8;
        R0 = DM(S_G, I5);
        F1 = F1 * F0;
        F2 = F2 * F0;
        F5 = F5 + F1;
        F6 = F6 + F2;
        R1 = 0x40800000;                       // a line never grows past +-4
        F5 = CLIP F5 BY F1;
        F6 = CLIP F6 BY F1;
        R0 = LSHIFT R15 BY 2;
        R1 = R0 + R12;
        I4 = R1;
        DM(0, I4) = R5;
        R1 = R0 + R13;
        I4 = R1;
        DM(0, I4) = R6;
        R1 = 1;
        R0 = R15 + R1;
        R15 = R0 AND R14;
        R0 = DM(I0, M6);
        NOP;
        R0 = DM(I1, M6);
_ffx_delay_end: NOP;
    JUMP _ffx_delay_fix;

// ---- PHASER ----
_ffx_phaser:
    CALL _ffx_lfo;
    R1 = 0x3f000000;
    F0 = F0 * F1;
    F0 = F0 + F1;                         // 0 .. 1
    R1 = 0x40a00000;
    F2 = F0 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3b888889;                // 200 Hz / 48 kHz
    F2 = F0 * F1;
    DK_TAN(F0, F2, F3, F4, F5, R1, F1);
    R1 = 0x3f800000;
    F2 = F1 + F0;
    F3 = F1 - F0;
    R4 = 0x40000000;
    DK_DIV(F5, F3, F2, F4, F0, F1);       // a = (1 - t) / (1 + t)
    R0 = DM(S_A, I5);                     // a ramp from the last block's
    R0 = PASS R0;
    IF EQ R0 = R5;
    DM(S_A, I5) = R5;
    F1 = F5 - F0;
    R2 = 0x3d000000;
    F10 = F1 * F2;                        // the step
    F7 = PASS F0;
    R1 = 0x3f19999a;
    F11 = F9 * F1;                        // feedback
    R1 = 0x3f000000;
    F12 = F9 * F1;                        // wet
    R1 = 0x3f800000;
    F13 = F1 - F12;                       // dry
    LCNTR = DK_BLOCK, DO _ffx_phaser_end UNTIL LCE;
        F7 = F7 + F10;
        R5 = DM(0, I0);
        R0 = DM(24, I5);
        F1 = F0 * F11;
        F2 = F5 + F1;
        FFX_AP(16, F2, F3);
        FFX_AP(17, F3, F2);
        FFX_AP(18, F2, F3);
        FFX_AP(19, F3, F2);
        DM(24, I5) = R2;
        F0 = F5 * F13;
        F1 = F2 * F12;
        F0 = F0 + F1;
        DM(0, I1) = R0;
        R5 = DM(32, I0);
        R0 = DM(25, I5);
        F1 = F0 * F11;
        F2 = F5 + F1;
        FFX_AP(20, F2, F3);
        FFX_AP(21, F3, F2);
        FFX_AP(22, F2, F3);
        FFX_AP(23, F3, F2);
        DM(25, I5) = R2;
        F0 = F5 * F13;
        F1 = F2 * F12;
        F0 = F0 + F1;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_phaser_end: NOP;
    JUMP _ffx_limit;

// ---- RING MOD: a parabola sine of the phase -1 .. 1 ----
_ffx_ring:
    R1 = 0x41000000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3a5a740e;               // 20 Hz: 2 f / 48 kHz a sample
    F10 = F0 * F1;
    R11 = DM(S_PHASE, I5);
    R12 = 0x3f800000;
    R13 = 0x40000000;
    R14 = 0x40800000;
    R15 = 0x3e666666;
    F7 = F12 - F9;                        // dry
    LCNTR = DK_BLOCK, DO _ffx_ring_end UNTIL LCE;
        F11 = F11 + F10;
        F0 = F11 - F13;
        COMP(F11, F12);
        IF GE F11 = PASS F0;
        F0 = ABS F11;
        F0 = F12 - F0;
        F0 = F0 * F11;
        F0 = F0 * F14;                    // 4 p (1 - |p|)
        F1 = ABS F0;
        F1 = F1 * F0;
        F1 = F1 - F0;
        F1 = F1 * F15;
        F0 = F0 + F1;                     // the sine, within 0.1 %
        F0 = F0 * F9;
        F0 = F0 + F7;                     // dry + wet sine
        R1 = DM(0, I0);
        F1 = F1 * F0;
        DM(0, I1) = R1;
        R1 = DM(32, I0);
        F1 = F1 * F0;
        DM(32, I1) = R1;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_ring_end: NOP;
    DM(S_PHASE, I5) = R11;
    JUMP _ffx_limit;

// ---- COMPRESSOR: the gain is computed once per block and ramped ----
_ffx_comp:
    R1 = 0xc1100000;
    F2 = F9 * F1;
    R1 = 0xc0000000;
    F2 = F2 + F1;
    DK_EXP2(F10, F2, R3, F4, R1, F1);     // attack
    R11 = 0x39000000;              // release
    R12 = DM(S_A, I5);                    // the envelope
    R1 = 0x41000000;
    F7 = F8 * F1;                         // s
    R1 = 0x3f800000;
    F2 = F7 * F12;
    F2 = F2 + F1;
    F3 = F7 + F1;
    R4 = 0x40000000;
    DK_DIV(F13, F3, F2, F4, F0, F1);      // the gain at the end of this block
    R0 = DM(S_B, I5);
    R0 = PASS R0;
    IF EQ R0 = R13;
    DM(S_B, I5) = R13;
    F1 = F13 - F0;
    R2 = 0x3d000000;
    F14 = F1 * F2;
    F13 = PASS F0;
    LCNTR = DK_BLOCK, DO _ffx_comp_end UNTIL LCE;
        F13 = F13 + F14;
        R5 = DM(0, I0);
        R6 = DM(32, I0);
        F0 = ABS F5;
        F1 = ABS F6;
        F0 = MAX(F0, F1);
        F1 = F0 - F12;
        F2 = PASS F11;
        COMP(F0, F12);
        IF GT F2 = PASS F10;
        F1 = F1 * F2;
        F12 = F12 + F1;
        F0 = F5 * F13;
        DM(0, I1) = R0;
        F0 = F6 * F13;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_comp_end: NOP;
    DM(S_A, I5) = R12;
    JUMP _ffx_limit;

// ---- DISTORTION ----
_ffx_dist:
    R1 = 0x41000000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3f000000;
    F8 = F0 * F1;                         // the drive of the sum of both sides
    R10 = 0x40400000;
    R12 = 0x41d80000;
    R13 = 0x41100000;
    R14 = 0x40000000;
    R15 = 0x3f2147ae;                         // the one-pole, about 7.6 kHz
    R11 = DM(S_A, I5);
    LCNTR = DK_BLOCK, DO _ffx_dist_end UNTIL LCE;
        R0 = DM(0, I0);
        R1 = DM(32, I0);
        F0 = F0 + F1;
        F0 = F0 * F8;
        F0 = CLIP F0 BY F10;
        F1 = F0 * F0;
        F2 = F1 + F12;
        F0 = F0 * F2;
        F1 = F1 * F13;
        F1 = F1 + F12;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;                     // tanh
        F0 = F0 - F11;
        F0 = F0 * F15;
        F11 = F11 + F0;
        F0 = F11 * F9;
        DM(0, I1) = R0;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_dist_end: NOP;
    DM(S_A, I5) = R11;
    JUMP _ffx_limit;

// ---- DECIMATOR ----
_ffx_deci:
    R1 = 0xc0c00000;
    F2 = F8 * F1;
    DK_EXP2(F10, F2, R3, F4, R1, F1);     // held samples a frame
    R1 = 0x41580000;
    F2 = F9 * F1;
    R1 = 0xc1700000;
    F2 = F2 + F1;
    DK_EXP2(F12, F2, R3, F4, R1, F1);     // the step
    F2 = -F2;
    DK_EXP2(F13, F2, R3, F4, R1, F1);     // 1 / step
    R11 = DM(S_PHASE, I5);
    R14 = 0x3f800000;
    R8 = DM(S_A, I5);
    R9 = DM(S_B, I5);
    LCNTR = DK_BLOCK, DO _ffx_deci_end UNTIL LCE;
        F11 = F11 + F10;
        F7 = F11 - F14;
        R0 = DM(0, I0);
        F0 = F0 * F13;
        R0 = TRUNC F0;
        F0 = FLOAT R0;
        F5 = F0 * F12;
        R0 = DM(32, I0);
        F0 = F0 * F13;
        R0 = TRUNC F0;
        F0 = FLOAT R0;
        F6 = F0 * F12;
        COMP(F11, F14);
        IF GE R8 = R5;                    // register moves: a compute here would change the flags
        IF GE R9 = R6;
        IF GE R11 = R7;
        DM(0, I1) = R8;
        DM(32, I1) = R9;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_deci_end: NOP;
    DM(S_PHASE, I5) = R11;
    DM(S_A, I5) = R8;
    DM(S_B, I5) = R9;
    JUMP _ffx_limit;

// ---- EQ ----
_ffx_eq:
    R5 = 0x40a14514;                    // (127 e - 64) / 63 * 2.5
    R6 = 0x40228a29;
    F2 = F8 * F5;
    F2 = F2 - F6;
    DK_EXP2(F10, F2, R3, F4, R1, F1);
    F2 = F9 * F5;
    F2 = F2 - F6;
    DK_EXP2(F11, F2, R3, F4, R1, F1);
    R1 = 0x3f800000;
    F10 = F10 - F1;                       // what the low shelf adds
    F11 = F11 - F1;
    R12 = 0x3cd3ae68;                      // 200 Hz
    R13 = 0x3ef5e9e2;                       // 5 kHz
    LCNTR = DK_BLOCK, DO _ffx_eq_end UNTIL LCE;
        R5 = DM(0, I0);
        R0 = DM(16, I5);
        F1 = F5 - F0;
        F1 = F1 * F12;
        F0 = F0 + F1;
        DM(16, I5) = R0;
        F6 = F0 * F10;
        R0 = DM(17, I5);
        F1 = F5 - F0;
        F2 = F1 * F13;
        F0 = F0 + F2;
        DM(17, I5) = R0;
        F0 = F5 - F0;                     // above 5 kHz
        F0 = F0 * F11;
        F0 = F0 + F6;
        F0 = F0 + F5;
        DM(0, I1) = R0;
        R5 = DM(32, I0);
        R0 = DM(18, I5);
        F1 = F5 - F0;
        F1 = F1 * F12;
        F0 = F0 + F1;
        DM(18, I5) = R0;
        F6 = F0 * F10;
        R0 = DM(19, I5);
        F1 = F5 - F0;
        F2 = F1 * F13;
        F0 = F0 + F2;
        DM(19, I5) = R0;
        F0 = F5 - F0;
        F0 = F0 * F11;
        F0 = F0 + F6;
        F0 = F0 + F5;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_eq_end: NOP;
    JUMP _ffx_limit;

// ---- LPF and HPF (R6 = the type) ----
_ffx_filter:
    R1 = 0x41100000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3a23d70a;                      // 30 Hz / 48 kHz
    F2 = F0 * F1;
    DK_TAN(F7, F2, F3, F4, F5, R1, F1);   // g
    R1 = 0x3ff0a3d7;
    F0 = F9 * F1;
    R1 = 0x40000000;
    F8 = F1 - F0;                         // k
    F0 = F7 + F8;
    F0 = F0 * F7;
    R1 = 0x3f800000;
    F2 = F0 + F1;
    R4 = 0x40000000;
    DK_RECIP(F10, F2, F4, F0);            // a1
    F11 = F10 * F7;                       // a2
    F12 = F11 * F7;                       // a3
    R13 = FREEFX_T_LPF;
    R13 = R6 - R13;                       // 0: low pass
    LCNTR = 2, DO _ffx_filter_side UNTIL LCE;
        R14 = DM(16, I5);                 // ic1, ic2
        R15 = DM(17, I5);
        LCNTR = DK_BLOCK, DO _ffx_filter_end UNTIL LCE;
            R5 = DM(I0, M6);
            F3 = F5 - F15;                // v3
            F0 = F10 * F14;
            F1 = F11 * F3;
            F2 = F0 + F1;                 // v1, the band
            F0 = F11 * F14;
            F1 = F12 * F3;
            F0 = F0 + F1;
            F3 = F0 + F15;                // v2, the low
            F0 = F2 + F2;
            F14 = F0 - F14;
            F0 = F3 + F3;
            F15 = F0 - F15;
            F0 = F8 * F2;
            F0 = F5 - F0;
            F0 = F0 - F3;                 // the high
            R13 = PASS R13;
            IF EQ F0 = PASS F3;
            NOP;
_ffx_filter_end: DM(I1, M6) = R0;
        DM(16, I5) = R14;
        DM(17, I5) = R15;
        R0 = DM(18, I5);                  // swap the sides' states: left, right, and back
        R1 = DM(19, I5);
        DM(18, I5) = R14;
        DM(19, I5) = R15;
        DM(16, I5) = R0;
        DM(17, I5) = R1;
        NOP;
_ffx_filter_side: NOP;
    JUMP _ffx_done;

_ffx_delay_fix:
    DM(S_W, I5) = R15;
// The types that step I1 by one a frame end 32 words in: the limiter starts at the block again.
_ffx_limit:
    R0 = 128;
    R1 = I1;
    R1 = R1 + R0;
    I1 = R1;
// I1 is one block past the start of the output.
_ffx_done:
    R0 = 256;
    R1 = I1;
    R1 = R1 - R0;
    I1 = R1;
    I2 = R1;
    R2 = 0x40fccccd;
    LCNTR = DK_FX_BLOCK, DO _ffx_bound UNTIL LCE;
        R0 = DM(I2, M6);
        F0 = CLIP F0 BY F2;
        NOP;
_ffx_bound: DM(I1, M6) = R0;
    R0 = DK_FX_OK;
    JUMP (M13, I13);

// The LFO of CHO/FLG and PHASER, one step a block: F0 = a triangle -1 .. 1. EDIT1 = 0 stops it. F8 and F9 stay.
_ffx_lfo:
    R1 = 0x40e00000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x380bcf65;               // 0.05 Hz a block
    F0 = F0 * F1;
    R1 = 0x3b449ba6;
    COMP(F8, F1);
    R1 = 0;
    IF LT F0 = PASS F1;
    R2 = DM(S_PHASE, I5);
    F2 = F2 + F0;
    R1 = 0x3f800000;
    F0 = F2 - F1;
    COMP(F2, F1);
    IF GE F2 = PASS F0;
    DM(S_PHASE, I5) = R2;
    F0 = F2 + F2;
    F0 = F0 - F1;
    F0 = ABS F0;
    F0 = F0 + F0;
    F0 = F0 - F1;
    RTS;

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _freefx_desc;
.VAR _freefx_desc = DK_FX_MAGIC;
.VAR _freefx_desc1 = DK_FX_V1;
.VAR _freefx_desc2 = FREEFX_KNOBS;
.VAR _freefx_desc3 = 65792;
.VAR _freefx_desc4 = 1;
.VAR _freefx_desc5 = 0;
