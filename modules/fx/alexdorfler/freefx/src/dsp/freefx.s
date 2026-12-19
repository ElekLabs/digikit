// alexdorfler/freefx: the effect processor of a classic groovebox, one effect of the FX contract (<dk/gen/fx.h>) with 48 types.
// Knobs: TYPE (p0, 0 .. 47.9: the type is its integer part), EDIT1 (p1) and EDIT2 (p2), 0 .. 1. The type numbers are in src/freefx.h. A change of TYPE clears the state and the delay lines and plays four blocks dry. EDIT1 and EDIT2 are smoothed
// once per block (a quarter of the way).
// Blocks are planar: 32 left, then 32 right. Every type reads left at (0, I0) and right at (32, I0) and writes the same places of I1; _ffx_done
// limits the output to +-7.9 (the level bound of the contract is 8).
//
// Types (e1 = EDIT1, e2 = EDIT2):
//   REVERB        mono in, two allpass diffusers, four lines (43 .. 74 ms) with a Hadamard mix, decay 0.3 2^(5 e1) s, level e2
//   TALKING MOD   three band passes (Q 8) at the formants of a-e-i-o-u (e1), moved by e2 an octave down .. up, mono
//   PITCH SHIFTER two fading taps in a 43 ms window, -2 .. 2 octaves (e1, dry in the middle), balance e2, the wet part mono
//   BPM DELAY     a note length from the song's tempo (e1, _ffx_notes), the sides feed each other: wet and feedback 0.7 e2
//   MOD DELAY     the same on the sum of both sides, the taps swept +-2 ms at 0.7 Hz in opposite phase
//   GRAIN SHIFTER the first slice of a quarter note repeats until the next one (e1, _ffx_slices), balance e2. The quarters run free of the pattern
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
#define S_M 24
#define S_COUNT 25
#define S_TICK 26
#define S_ACC_L 27
#define S_ACC_R 28
#define S_PREV_L 29
#define S_PREV_R 30
#define S_CUR_L 31
#define S_CUR_R 32
#define S_TAP_L 33
#define S_TAP_R 34
#define S_LP_L 35
#define S_LP_R 36
#define S_DRY 37
#define S_CLEAR 63
#define S_WORDS 64
#define RING_SIDE_B 32768
#define RING_PART_WORDS 4096
#define RING_MASK 8191

.SECTION/PM seg_pmco;
.GLOBAL _freefx_process;
.EXTERN _dv_frame_hw;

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

// One end of a note delay's line: the sample pair R1 frames back (an integer in R1), left in the high half. R15 = write index, R14 = mask, R12 = base.
#define FFX_PAIR(OUTR) \
    R0 = R15 - R1; \
    R0 = R0 AND R14; \
    R0 = LSHIFT R0 BY 2; \
    R0 = R0 + R12; \
    I4 = R0; \
    OUTR = DM(0, I4)

// The reverb's lines are segments of one ring of 16384 words (both delay rings together) whose origin R15 moves back one word a sample: a word
// written at AT is read LEN samples later at AT + LEN. R12 = the ring's byte address, R14 = its mask.
#define FFX_RV_AT(AT) \
    R0 = AT; \
    R0 = R15 + R0; \
    R0 = R0 AND R14; \
    R0 = LSHIFT R0 BY 2; \
    R0 = R0 + R12; \
    I4 = R0

// An allpass diffuser of the reverb, g = 0.6 (F13): v = x + g d, y = d - g v. F5 = x and y.
#define FFX_RV_AP(AT, LEN) \
    FFX_RV_AT(AT + LEN); \
    R1 = DM(0, I4); \
    F2 = F1 * F13; \
    F2 = F5 + F2; \
    FFX_RV_AT(AT); \
    DM(0, I4) = R2; \
    F2 = F2 * F13; \
    F5 = F1 - F2

// The end of a line through its damping (word W) and its decay (word G).
#define FFX_RV_LINE(OUT, END, W, G) \
    FFX_RV_AT(END); \
    R1 = DM(0, I4); \
    R0 = DM(W, I5); \
    F1 = F1 - F0; \
    F1 = F1 * F11; \
    F0 = F0 + F1; \
    DM(W, I5) = R0; \
    R1 = DM(G, I5); \
    OUT = F0 * F1

// A line's decay for one pass: 2^(-9.9658 LEN / (48000 T)), F10 = -9.9658 / (48000 T).
#define FFX_RV_GAIN(LENF, G) \
    R1 = LENF; \
    F2 = F10 * F1; \
    DK_EXP2(F0, F2, R3, F4, R1, F1); \
    DM(G, I5) = R0

_freefx_process:                          // R4 = state, R8 = dk_fx_in, R12 = the parameter words
    I5 = R4;
    I2 = R8;
    I3 = R12;
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    R0 = DM(FREEFX_TYPE_WORD, I3);
    R1 = 0;
    F0 = MAX(F0, F1);
    R1 = 0x423c0000;
    F0 = MIN(F0, F1);
    R1 = 0x3c800000;                      // 1 / 64: a knob on a type's first value can come out just below it
    F0 = F0 + F1;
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
    R7 = DM(S_CLEAR, I5);
    R7 = PASS R7;
    IF NE JUMP _ffx_clear_part;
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
    R0 = FREEFX_T_TAPE;
    COMP(R6, R0);
    IF GE JUMP _ffx_more;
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
    R0 = FREEFX_T_REVERB;
    COMP(R6, R0);
    IF EQ JUMP _ffx_reverb;
    R0 = FREEFX_T_TALK;
    COMP(R6, R0);
    IF EQ JUMP _ffx_talk;
    R0 = FREEFX_T_PITCH;
    COMP(R6, R0);
    IF EQ JUMP _ffx_pitch;
    R0 = FREEFX_T_BPM;
    COMP(R6, R0);
    IF EQ JUMP _ffx_note;
    R0 = FREEFX_T_MODDLY;
    COMP(R6, R0);
    IF EQ JUMP _ffx_note;
    JUMP _ffx_grain;

// Another type: clear the state, and the delay lines in four blocks of 4096 words, dry meanwhile. The lines are not part of the state, which the
// adapter clears in one block: with them, that block would be the effect's highest load by far.
_ffx_change:
    R2 = 0;
    R7 = 4;                               // the parts to clear
    I4 = I5;
    LCNTR = S_WORDS, DO _ffx_clear UNTIL LCE;
        NOP;
        NOP;
_ffx_clear: DM(I4, M6) = R2;
_ffx_clear_part:
    R0 = 1;
    R7 = R7 - R0;
    DM(S_CLEAR, I5) = R7;
    R7 = LSHIFT R7 BY 14;                 // 4096 words
    R0 = _ffx_rings;
    R0 = R0 + R7;
    I4 = R0;
    R2 = 0;
    LCNTR = RING_PART_WORDS, DO _ffx_clear_ring UNTIL LCE;
_ffx_clear_ring: DM(I4, M6) = R2;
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
    R12 = _ffx_rings;
    R1 = RING_SIDE_B;
    R13 = R12 + R1;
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
    R1 = FREEFX_T_XYPHA;
    COMP(R6, R1);
    IF EQ R0 = R8;                        // XY PHASER: EDIT1 is the place itself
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
    DM(S_H, I5) = R6;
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
    R6 = DM(S_H, I5);
    R0 = FREEFX_T_TUBEEQ;
    COMP(R6, R0);
    IF EQ JUMP _ffx_tube;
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

// ---- REVERB: mono in, two diffusers, four lines with a Hadamard mix ----
_ffx_reverb:
    R7 = 0x3f800000;                         // the dry part
    R1 = 0xc0a00000;                        // 1 / T = 2^(-5 e1) / 0.3 s
    R10 = 0xba356bff;
    R11 = 0x3f19999a;                        // damping, about 7 kHz
    R0 = FREEFX_T_REVERB;
    COMP(R6, R0);
    IF EQ JUMP _ffx_rv_go;
    R1 = 0xc0400000;                        // HALL 1 .. 8 s
    R10 = 0xb959b4cb;
    R11 = 0x3eb33333;
    R0 = FREEFX_T_HALL;
    COMP(R6, R0);
    IF EQ JUMP _ffx_rv_go;
    R10 = 0xbab56bff;         // ROOM 0.15 .. 1.2 s
    R11 = 0x3f4ccccd;
    R0 = FREEFX_T_ROOM;
    COMP(R6, R0);
    IF EQ JUMP _ffx_rv_go;
    R10 = 0xb9b56bff;          // WET 0.6 .. 4.8 s, the dry part goes as EDIT2 rises
    R11 = 0x3f000000;
    F7 = F7 - F9;
_ffx_rv_go:
    DM(S_DRY, I5) = R7;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    F10 = F0 * F10;
    FFX_RV_GAIN(0x45005000, 20);
    FFX_RV_GAIN(0x45261000, 21);
    FFX_RV_GAIN(0x45483000, 22);
    FFX_RV_GAIN(0x455f3000, 23);
    R12 = _ffx_rings;
    R14 = 16383;
    R15 = DM(S_W, I5);
    R13 = 0x3f19999a;
    LCNTR = DK_BLOCK, DO _ffx_reverb_end UNTIL LCE;
        R5 = DM(0, I0);
        R0 = DM(32, I0);
        F5 = F5 + F0;
        R0 = 0x3e800000;
        F5 = F5 * F0;
        FFX_RV_AP(11700, 241);
        FFX_RV_AP(12000, 683);
        FFX_RV_LINE(F6, 2053, 16, 20);
        FFX_RV_LINE(F7, 4757, 17, 21);    // 2100 + 2657
        FFX_RV_LINE(F8, 8003, 18, 22);    // 4800 + 3203
        FFX_RV_LINE(F10, 11621, 19, 23);  // 8050 + 3571
        F0 = F6 - F8;                     // the two sides
        F0 = F0 * F9;
        R1 = DM(0, I0);
        R2 = DM(S_DRY, I5);
        F1 = F1 * F2;
        F1 = F0 + F1;
        DM(0, I1) = R1;
        F0 = F7 - F10;
        F0 = F0 * F9;
        R1 = DM(32, I0);
        F1 = F1 * F2;
        F1 = F0 + F1;
        DM(32, I1) = R1;
        F1 = F6 + F7;                     // the Hadamard mix, halved
        F2 = F6 - F7;
        F3 = F8 + F10;
        F4 = F8 - F10;
        F6 = F1 + F3;
        F7 = F2 + F4;
        F8 = F1 - F3;
        F10 = F2 - F4;
        R1 = 0x3f000000;
        F6 = F6 * F1;
        F7 = F7 * F1;
        F8 = F8 * F1;
        F10 = F10 * F1;
        F6 = F6 + F5;
        F7 = F7 + F5;
        F8 = F8 + F5;
        F10 = F10 + F5;
        FFX_RV_AT(0);
        DM(0, I4) = R6;
        FFX_RV_AT(2100);
        DM(0, I4) = R7;
        FFX_RV_AT(4800);
        DM(0, I4) = R8;
        FFX_RV_AT(8050);
        DM(0, I4) = R10;
        R1 = 1;
        R0 = R15 - R1;
        R15 = R0 AND R14;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_reverb_end: NOP;
    JUMP _ffx_delay_fix;

// ---- TALKING MOD: the sum of both sides through three formants. EDIT1 walks a-e-i-o-u, EDIT2 moves them an octave down or up ----
_ffx_talk:
    R1 = 0x40800000;
    F0 = F8 * F1;
    R1 = 0x407fef9e;
    F0 = MIN(F0, F1);
    R2 = TRUNC F0;                        // the vowel
    F1 = FLOAT R2;
    F10 = F0 - F1;                        // the way to the next
    R0 = R2 + R2;
    R0 = R0 + R2;
    R0 = LSHIFT R0 BY 2;
    R1 = _ffx_vowels;
    R0 = R0 + R1;
    I2 = R0;
    R1 = 0x40010410;
    F2 = F9 * F1;
    R1 = 0x3f820820;
    F2 = F2 - F1;
    DK_EXP2(F11, F2, R3, F4, R1, F1);
    R1 = 0x37aec33e;
    F11 = F11 * F1;                       // the offset over 48 kHz
    I4 = I1;                              // the sum starts at 0
    R0 = 0;
    LCNTR = DK_BLOCK, DO _ffx_talk_zero UNTIL LCE;
        NOP;
_ffx_talk_zero: DM(I4, M6) = R0;
    R15 = 0x3f000000;                     // the formants' levels 1, 0.6, 0.36, halved for the sum of both sides
    I3 = I5;
    R0 = DM(16, I3);
    LCNTR = 3, DO _ffx_talk_band UNTIL LCE;
        R0 = DM(0, I2);
        R1 = DM(3, I2);
        R2 = DM(I2, M6);
        F1 = F1 - F0;
        F1 = F1 * F10;
        F0 = F0 + F1;
        F2 = F0 * F11;
        DK_TAN(F7, F2, F3, F4, F5, R1, F1); // g
        R8 = 0x3e000000;                     // k = 1 / Q, Q = 8
        F0 = F7 + F8;
        F0 = F0 * F7;
        R1 = 0x3f800000;
        F2 = F0 + F1;
        R4 = 0x40000000;
        DK_RECIP(F12, F2, F4, F0);        // a1
        F13 = F12 * F7;                   // a2
        F14 = F13 * F7;                   // a3
        F8 = F8 * F15;                    // the band's output gain: unity at its peak times the level
        R5 = DM(16, I3);
        R6 = DM(17, I3);
        I4 = I0;
        LCNTR = DK_BLOCK, DO _ffx_talk_loop UNTIL LCE;
            R0 = DM(0, I4);
            R1 = DM(32, I4);
            F0 = F0 + F1;
            F3 = F0 - F6;                 // v3
            F0 = F12 * F5;
            F1 = F13 * F3;
            F2 = F0 + F1;                 // v1
            F0 = F13 * F5;
            F1 = F14 * F3;
            F0 = F0 + F1;
            F4 = F0 + F6;                 // v2
            F0 = F2 + F2;
            F5 = F0 - F5;
            F0 = F4 + F4;
            F6 = F0 - F6;
            F0 = F2 * F8;
            R1 = DM(0, I1);
            F0 = F0 + F1;
            DM(I1, M6) = R0;
            R0 = DM(I4, M6);
_ffx_talk_loop: NOP;
        DM(16, I3) = R5;
        DM(17, I3) = R6;
        R0 = DM(I3, M6);
        R0 = DM(I3, M6);
        R0 = I1;                          // back to the start of the block
        R1 = 128;
        R0 = R0 - R1;
        I1 = R0;
        R1 = 0x3f19999a;
        F15 = F15 * F1;
        NOP;
_ffx_talk_band: NOP;
    LCNTR = DK_BLOCK, DO _ffx_talk_right UNTIL LCE;
        R0 = DM(0, I1);
        DM(32, I1) = R0;
        R0 = DM(I1, M6);
_ffx_talk_right: NOP;
    JUMP _ffx_limit;

// ---- PITCH SHIFTER: the sum of both sides, two taps half a window apart that fade into each other ----
_ffx_pitch:
    R1 = 0x40810410;
    F2 = F8 * F1;
    R1 = 0x40020820;
    F2 = F2 - F1;                         // -2 .. 2 octaves
    F0 = ABS F2;
    R1 = 0x3c23d70a;
    COMP(F0, F1);
    IF LT JUMP _ffx_dry;                  // the middle: no shift, no delay
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3f800000;
    F0 = F1 - F0;
    R1 = 0x3a000000;                 // the window, 2048 samples
    F10 = F0 * F1;                        // the step of the tap's phase
    R11 = DM(S_PHASE, I5);
    R15 = DM(S_W, I5);
    R14 = RING_MASK;
    R12 = _ffx_rings;
    LCNTR = DK_BLOCK, DO _ffx_pitch_end UNTIL LCE;
        R5 = DM(0, I0);
        R0 = DM(32, I0);
        F5 = F5 + F0;
        R0 = 0x3f000000;
        F5 = F5 * F0;
        R0 = LSHIFT R15 BY 2;
        R0 = R0 + R12;
        I4 = R0;
        DM(0, I4) = R5;
        F11 = F11 + F10;                  // the phase, 0 .. 1
        R4 = 0x3f800000;
        F0 = F11 - F4;
        COMP(F11, F4);
        IF GE R11 = R0;
        F0 = F11 + F4;
        R1 = 0;
        COMP(F11, F1);
        IF LT R11 = R0;
        F13 = F11 + F11;                  // the first tap's weight 1 - |2 p - 1|
        F13 = F13 - F4;
        F13 = ABS F13;
        F13 = F4 - F13;
        R0 = 0x45000000;
        F6 = F11 * F0;
        R0 = 0x40000000;
        F6 = F6 + F0;
        FFX_TAP(R7, F7, F6, R12);
        F7 = F7 * F13;
        R0 = 0x3f000000;
        F6 = F11 + F0;                    // the second tap, half a window on
        F0 = F6 - F4;
        COMP(F6, F4);
        IF GE R6 = R0;
        R0 = 0x45000000;
        F6 = F6 * F0;
        R0 = 0x40000000;
        F6 = F6 + F0;
        FFX_TAP(R8, F8, F6, R12);
        F13 = F4 - F13;
        F8 = F8 * F13;
        F7 = F7 + F8;
        F7 = F7 * F9;                     // balance
        F4 = F4 - F9;
        R0 = DM(0, I0);
        F0 = F0 * F4;
        F0 = F0 + F7;
        DM(0, I1) = R0;
        R0 = DM(32, I0);
        F0 = F0 * F4;
        F0 = F0 + F7;
        DM(32, I1) = R0;
        R1 = 1;
        R0 = R15 + R1;
        R15 = R0 AND R14;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_pitch_end: NOP;
    DM(S_PHASE, I5) = R11;
    JUMP _ffx_delay_fix;

// ---- The tempo: F10 = the samples of a quarter note. The frame copy of the ColdFire holds tempo times 120 in halfword 108 (finding 195). ----
_ffx_quarter:
    R0 = FREEFX_TEMPO_HW;
    CALL _dv_frame_hw;
    F0 = FLOAT R0;
    R2 = 0x46610000;                       // outside 30 .. 300 BPM: 120
    R1 = 0x45610000;
    COMP(F0, F1);
    IF LT R0 = R2;
    R1 = 0x470ca000;
    COMP(F0, F1);
    IF GT R0 = R2;
    R3 = 0x4da4cb80;
    R4 = 0x40000000;
    DK_DIV(F10, F3, F0, F4, F1, F2);
    RTS;

// ---- BPM SYNC DELAY and MOD DELAY (R6 = the type) ----
// One ring of 16384 words, a word holds a left and a right 16-bit sample. A time that does not fit is recorded at a half, a quarter or an eighth of
// the rate (M samples make one, averaged going in and interpolated coming out); one that still does not fit plays at half its length.
_ffx_note:
    DM(S_H, I5) = R6;
    CALL _ffx_quarter;
    R0 = DM(FREEFX_EDIT1_WORD, I3);
    R1 = _ffx_notes;
    CALL _ffx_pick;
    F10 = F10 * F0;                       // the time in samples
    R1 = 0x467a0000;
    R2 = 0x3f000000;
    R11 = 1;                              // M
    LCNTR = 3, DO _ffx_note_rate UNTIL LCE;
        F3 = F10 * F2;
        R4 = R11 + R11;
        COMP(F10, F1);
        IF GT R10 = R3;
        IF GT R11 = R4;
_ffx_note_rate: NOP;
    LCNTR = 3, DO _ffx_note_fold UNTIL LCE;
        F3 = F10 * F2;
        COMP(F10, F1);
        IF GT R10 = R3;
        NOP;
_ffx_note_fold: NOP;
    R0 = DM(S_M, I5);                     // another rate: what the ring holds is void
    COMP(R0, R11);
    IF EQ JUMP _ffx_note_same;
    DM(S_M, I5) = R11;
    R0 = 0;
    DM(S_COUNT, I5) = R0;
    DM(S_TICK, I5) = R0;
    DM(S_ACC_L, I5) = R0;
    DM(S_ACC_R, I5) = R0;
    DM(S_PREV_L, I5) = R0;
    DM(S_PREV_R, I5) = R0;
    DM(S_CUR_L, I5) = R0;
    DM(S_CUR_R, I5) = R0;
_ffx_note_same:
    F0 = FLOAT R11;
    R4 = 0x40000000;
    DK_RECIP(F13, F0, F4, F1);            // 1 / M
    R0 = DM(S_H, I5);
    R1 = FREEFX_T_BPM;
    COMP(R0, R1);
    R7 = 0;                               // the sweep of MOD DELAY in samples of the line, +-2 ms
    IF EQ JUMP _ffx_note_still;
    R2 = DM(S_PHASE, I5);                 // 0.7 Hz
    R0 = 0x39f4aaf1;
    F2 = F2 + F0;
    R1 = 0x3f800000;
    F0 = F2 - F1;
    COMP(F2, F1);
    IF GE R2 = R0;
    DM(S_PHASE, I5) = R2;
    F0 = F2 + F2;
    F0 = F0 - F1;
    F0 = ABS F0;
    F0 = F0 + F0;
    F0 = F0 - F1;
    R1 = 0x42c00000;
    F0 = F0 * F1;
    F7 = F0 * F13;
_ffx_note_still:
    R1 = 0x40800000;                           // the shortest tap, with room for the interpolation
    F0 = F10 + F7;
    F0 = MAX(F0, F1);
    DM(S_TAP_L, I5) = R0;
    F0 = F10 - F7;
    F0 = MAX(F0, F1);
    DM(S_TAP_R, I5) = R0;
    R1 = 0x3f333333;
    F9 = F9 * F1;                         // wet and feedback
    R15 = DM(S_W, I5);
    R14 = 16383;
    R12 = _ffx_rings;
    LCNTR = DK_BLOCK, DO _ffx_note_end UNTIL LCE;
        R5 = DM(0, I0);
        R6 = DM(32, I0);
        R0 = DM(S_TICK, I5);
        R1 = 1;
        R8 = R0 + R1;
        DM(S_TICK, I5) = R8;
        F4 = FLOAT R8;
        F4 = F4 * F13;                    // the way from the last tap to this one
        R0 = DM(S_PREV_L, I5);
        R1 = DM(S_CUR_L, I5);
        F1 = F1 - F0;
        F1 = F1 * F4;
        F0 = F0 + F1;
        F0 = F0 * F9;
        F0 = F0 + F5;
        DM(0, I1) = R0;
        R0 = DM(S_PREV_R, I5);
        R1 = DM(S_CUR_R, I5);
        F1 = F1 - F0;
        F1 = F1 * F4;
        F0 = F0 + F1;
        F0 = F0 * F9;
        F0 = F0 + F6;
        DM(32, I1) = R0;
        R0 = DM(S_H, I5);                 // MOD DELAY records the sum
        R1 = FREEFX_T_BPM;
        F2 = F5 + F6;
        R3 = 0x3f000000;
        F2 = F2 * F3;
        COMP(R0, R1);
        IF NE R5 = R2;
        IF NE R6 = R2;
        R0 = DM(S_ACC_L, I5);
        F0 = F0 + F5;
        DM(S_ACC_L, I5) = R0;
        R0 = DM(S_ACC_R, I5);
        F0 = F0 + F6;
        DM(S_ACC_R, I5) = R0;
        COMP(R8, R11);
        IF LT JUMP _ffx_note_next;
        R0 = 0;
        R5 = DM(S_ACC_L, I5);
        R6 = DM(S_ACC_R, I5);
        DM(S_ACC_L, I5) = R0;
        DM(S_ACC_R, I5) = R0;
        DM(S_TICK, I5) = R0;
        F5 = F5 * F13;
        F6 = F6 * F13;
        R0 = DM(S_CUR_L, I5);
        DM(S_PREV_L, I5) = R0;
        R0 = DM(S_CUR_R, I5);
        DM(S_PREV_R, I5) = R0;
        R10 = 0x38800000;         // a sample of the line is 1 / 16384
        R3 = DM(S_TAP_L, I5);             // the left tap
        R1 = TRUNC F3;
        F2 = FLOAT R1;
        F7 = F3 - F2;
        FFX_PAIR(R2);
        R2 = ASHIFT R2 BY -16;
        F8 = FLOAT R2;
        R0 = 1;
        R1 = R1 + R0;
        FFX_PAIR(R2);
        R2 = ASHIFT R2 BY -16;
        F2 = FLOAT R2;
        F2 = F2 - F8;
        F2 = F2 * F7;
        F8 = F8 + F2;
        F8 = F8 * F10;
        R3 = DM(S_TAP_R, I5);             // the right tap
        R1 = TRUNC F3;
        F2 = FLOAT R1;
        F7 = F3 - F2;
        FFX_PAIR(R2);
        R2 = LSHIFT R2 BY 16;
        R2 = ASHIFT R2 BY -16;
        F4 = FLOAT R2;
        R0 = 1;
        R1 = R1 + R0;
        FFX_PAIR(R2);
        R2 = LSHIFT R2 BY 16;
        R2 = ASHIFT R2 BY -16;
        F2 = FLOAT R2;
        F2 = F2 - F4;
        F2 = F2 * F7;
        F4 = F4 + F2;
        F4 = F4 * F10;
        R2 = DM(S_COUNT, I5);             // the ring is silent until it holds the time
        COMP(R2, R1);
        R0 = 0;
        IF LE R8 = R0;
        IF LE R4 = R0;
        R0 = 1;
        R2 = R2 + R0;
        R2 = MIN(R2, R14);
        DM(S_COUNT, I5) = R2;
        DM(S_CUR_L, I5) = R8;
        DM(S_CUR_R, I5) = R4;
        F0 = F4 * F9;                     // the sides feed each other
        F5 = F5 + F0;
        F0 = F8 * F9;
        F6 = F6 + F0;
        CALL _ffx_note_tone;
        R0 = 0x46800000;
        F5 = F5 * F0;
        F6 = F6 * F0;
        R0 = 0x46fffe00;
        F5 = CLIP F5 BY F0;
        F6 = CLIP F6 BY F0;
        R5 = TRUNC F5;
        R6 = TRUNC F6;
        R5 = LSHIFT R5 BY 16;
        R0 = 0xffff;
        R6 = R6 AND R0;
        R5 = R5 OR R6;
        R0 = LSHIFT R15 BY 2;
        R0 = R0 + R12;
        I4 = R0;
        DM(0, I4) = R5;
        R1 = 1;
        R0 = R15 + R1;
        R15 = R0 AND R14;
_ffx_note_next:
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
        NOP;
_ffx_note_end: NOP;
    JUMP _ffx_delay_fix;

// ---- GRAIN SHIFTER: of every quarter note the first slice is recorded and repeated until the next quarter. EDIT1 makes the slice shorter. ----
_ffx_grain:
    CALL _ffx_quarter;
    R0 = DM(FREEFX_EDIT1_WORD, I3);
    R1 = _ffx_slices;
    CALL _ffx_pick;
    F8 = F10 * F0;                        // the slice in samples
    R1 = 0x467a0000;
    R2 = 0x3f000000;
    F3 = F8 * F2;
    COMP(F8, F1);
    IF GT R8 = R3;
    F3 = F8 * F2;
    COMP(F8, F1);
    IF GT R8 = R3;
    R8 = TRUNC F8;
    R10 = TRUNC F10;
    R11 = DM(S_A, I5);                    // the place in the quarter
    R13 = DM(S_B, I5);                    // the place in the slice
    R7 = DM(S_C, I5);                     // the running slice and quarter (0: start now)
    R15 = DM(S_D, I5);
    R12 = _ffx_rings;
    R14 = 0x3f800000;
    LCNTR = DK_BLOCK, DO _ffx_grain_end UNTIL LCE;
        R0 = 0;
        COMP(R11, R15);                   // a new quarter takes the knob and the tempo
        IF GE R11 = R0;
        IF GE R13 = R0;
        IF GE R7 = R8;
        IF GE R15 = R10;
        R5 = DM(0, I0);
        R6 = DM(32, I0);
        F2 = F5 + F6;
        R3 = 0x3f000000;
        F2 = F2 * F3;
        R0 = LSHIFT R13 BY 2;
        R0 = R0 + R12;
        I4 = R0;
        R3 = DM(0, I4);
        COMP(R11, R7);                    // the first slice: record and play the input
        IF LT R3 = R2;
        DM(0, I4) = R3;
        R0 = R7 - R13;                    // 48 samples of fade at both ends of a slice
        R0 = MIN(R0, R13);
        F0 = FLOAT R0;
        R1 = 0x3caaaaab;
        F0 = F0 * F1;
        F0 = MIN(F0, F14);
        F3 = F3 * F0;
        F3 = F3 * F9;                     // balance
        F4 = F14 - F9;
        F0 = F5 * F4;
        F0 = F0 + F3;
        DM(0, I1) = R0;
        F0 = F6 * F4;
        F0 = F0 + F3;
        DM(32, I1) = R0;
        R1 = 1;
        R11 = R11 + R1;
        R0 = R13 + R1;
        R13 = R0;
        R1 = 0;
        COMP(R13, R7);
        IF GE R13 = R1;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
        NOP;
_ffx_grain_end: NOP;
    DM(S_A, I5) = R11;
    DM(S_B, I5) = R13;
    DM(S_C, I5) = R7;
    DM(S_D, I5) = R15;
    JUMP _ffx_limit;

// ==== The second set: the master effects of the later groovebox that the first set lacks, and its filter models ====
// R6 = the type, 16 .. 47. Types 34 .. 47 are the filter models.
#define FFX_IS(N, LABEL) \
    R0 = N; \
    COMP(R6, R0); \
    IF EQ JUMP LABEL

_ffx_more:
    R0 = FREEFX_T_MODELS;
    COMP(R6, R0);
    IF GE JUMP _ffx_model;
    FFX_IS(FREEFX_T_TAPE, _ffx_note);
    FFX_IS(FREEFX_T_HPDLY, _ffx_note);
    FFX_IS(FREEFX_T_HALL, _ffx_reverb);
    FFX_IS(FREEFX_T_ROOM, _ffx_reverb);
    FFX_IS(FREEFX_T_WET, _ffx_reverb);
    FFX_IS(FREEFX_T_LOOP, _ffx_tape);
    FFX_IS(FREEFX_T_PITCHLOOP, _ffx_tape);
    FFX_IS(FREEFX_T_STEP, _ffx_tape);
    FFX_IS(FREEFX_T_VINYL, _ffx_tape);
    FFX_IS(FREEFX_T_SLICER, _ffx_gate);
    FFX_IS(FREEFX_T_PAN, _ffx_gate);
    FFX_IS(FREEFX_T_JAG, _ffx_jag);
    FFX_IS(FREEFX_T_WAH, _ffx_wah);
    FFX_IS(FREEFX_T_BANDPLUS, _ffx_model);
    FFX_IS(FREEFX_T_TUBEEQ, _ffx_eq);
    FFX_IS(FREEFX_T_LIMIT, _ffx_limiter);
    FFX_IS(FREEFX_T_XYPHA, _ffx_phaser);
// XY FLANGER: EDIT1 is the delay itself, 600 2^(-6 e1) samples, feedback 0.85 e2
    R1 = 0xc0c00000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x44160000;
    F10 = F0 * F1;
    R11 = R10;
    R1 = 0x3f59999a;
    F7 = F9 * F1;
    R5 = 0x3f333333;
    R0 = 0;
    DM(S_E, I5) = R0;
    JUMP _ffx_delay;

// What TAPE DELAY and HIGH PASS DELAY do to a sample pair F5, F6 before the line takes it. F13 = 1 / M. Keeps R5, R6, R8, R9, R11 - R15.
_ffx_note_tone:
    R0 = DM(S_H, I5);
    R1 = FREEFX_T_TAPE;
    COMP(R0, R1);
    IF LT JUMP _ffx_note_plain;
    R2 = 0x3e99999a;                        // the one-pole, its step grown by M so that the cutoff stays
    R3 = 0x3d4ccccd;
    IF GT R2 = R3;
    F3 = FLOAT R11;
    F2 = F2 * F3;
    R3 = 0x3f666666;
    F2 = MIN(F2, F3);
    R3 = DM(S_LP_L, I5);
    F4 = F5 - F3;
    F4 = F4 * F2;
    F3 = F3 + F4;
    DM(S_LP_L, I5) = R3;
    R4 = DM(S_LP_R, I5);
    F7 = F6 - F4;
    F7 = F7 * F2;
    F4 = F4 + F7;
    DM(S_LP_R, I5) = R4;
    F2 = F5 - F3;
    F7 = F6 - F4;
    COMP(R0, R1);
    IF GT R3 = R2;                        // HIGH PASS DELAY takes the rest
    IF GT R4 = R7;
    R5 = R3;
    R6 = R4;
_ffx_note_plain:
    RTS;

// ---- LOOPER, PITCH LOOPER, STEP SHIFTER, VINYL BREAK: a stereo tape of 16384 pairs at half the rate (0.68 s), one pair of 16-bit samples a word ----
// R7 = what the read head does: 0 follows the input (dry), 1 loops the last N pairs at speed F13 (the tape stands), 2 falls behind (VINYL), 3 steps.
_ffx_tape:
    DM(S_H, I5) = R6;
    CALL _ffx_quarter;
    R0 = 0x3f000000;
    F10 = F10 * F0;                       // a quarter note in pairs
    R0 = DM(S_H, I5);
    R6 = R0;
    FFX_IS(FREEFX_T_VINYL, _ffx_t_vinyl);
    FFX_IS(FREEFX_T_STEP, _ffx_t_step);
    R0 = DM(FREEFX_EDIT1_WORD, I3);       // the loopers: EDIT1 the length
    R1 = _ffx_loops;
    CALL _ffx_pick;
    F10 = F10 * F0;
    R1 = 0x467a0000;
    R2 = 0x3f000000;
    LCNTR = 2, DO _ffx_t_fold UNTIL LCE;
        F3 = F10 * F2;
        COMP(F10, F1);
        IF GT R10 = R3;
        NOP;
_ffx_t_fold: NOP;
    R13 = 0x3f800000;
    R7 = 1;
    FFX_IS(FREEFX_T_PITCHLOOP, _ffx_t_pitch);
    R1 = 0x3f000000;                         // LOOPER: EDIT2 from the middle up holds the loop
    R2 = 0;
    COMP(F9, F1);
    IF LT R7 = R2;
    JUMP _ffx_t_go;
_ffx_t_pitch:                             // PITCH LOOPER: EDIT2 0 is dry, then 2^(-1 + 2 e2) of the speed
    F2 = F9 + F9;
    F2 = F2 - F13;
    DK_EXP2(F13, F2, R3, F4, R1, F1);
    R1 = 0x3d23d70a;
    R2 = 0;
    COMP(F9, F1);
    IF LT R7 = R2;
    JUMP _ffx_t_go;
_ffx_t_vinyl:                             // the platter brakes to 1 - e1; EDIT2 makes it heavier
    R1 = 0xc0e00000;
    F2 = F9 * F1;
    R1 = 0xc0400000;
    F2 = F2 + F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3f800000;
    F2 = F1 - F8;                         // the speed to reach
    R3 = DM(S_E, I5);                     // how much it has lost
    F3 = F1 - F3;
    F2 = F2 - F3;
    F2 = F2 * F0;
    F13 = F3 + F2;
    F3 = F1 - F13;
    DM(S_E, I5) = R3;
    R7 = 2;
    R0 = 0x3ca3d70a;
    R1 = 0;
    COMP(F8, F0);
    IF LT R7 = R1;                        // released: the input again, at once
    IF LT R13 = R1;
    IF LT JUMP _ffx_t_release;
    JUMP _ffx_t_go;
_ffx_t_release:
    DM(S_E, I5) = R1;
    DM(S_D, I5) = R1;
    JUMP _ffx_t_go;
_ffx_t_step:                              // the sixteenths of the last beat in one of eight orders (EDIT1), balance EDIT2
    R0 = 0x3e800000;
    F13 = F10 * F0;                       // a sixteenth in pairs
    R1 = 0x457a0000;
    F13 = MIN(F13, F1);
    R1 = 0x40fff7cf;
    F0 = F8 * F1;
    R0 = TRUNC F0;
    R0 = LSHIFT R0 BY 4;
    R1 = _ffx_steps;
    R0 = R0 + R1;
    DM(S_F, I5) = R0;
    R7 = 3;
_ffx_t_go:
    R0 = 1;
    COMP(R7, R0);
    IF NE JUMP _ffx_t_full;
    R0 = DM(S_COUNT, I5);                 // a loop the tape does not hold yet: record on, dry meanwhile
    F0 = FLOAT R0;
    R1 = 0;
    COMP(F0, F10);
    IF LT R7 = R1;
_ffx_t_full:
    R0 = DM(S_G, I5);                     // the head's last job: a new one starts at the input
    DM(S_G, I5) = R7;
    COMP(R0, R7);
    IF EQ JUMP _ffx_t_kept;
    R0 = 0;
    DM(S_D, I5) = R0;
    DM(S_A, I5) = R0;
    DM(S_B, I5) = R0;
_ffx_t_kept:
    R15 = DM(S_W, I5);
    R14 = 16383;
    R12 = _ffx_rings;
    R8 = DM(S_D, I5);                     // the place in the loop, the lag or the place in the step
    LCNTR = DK_BLOCK, DO _ffx_tape_end UNTIL LCE;
        R5 = DM(0, I0);
        R6 = DM(32, I0);
        R0 = DM(S_TICK, I5);              // 0, 1: the first or the second sample of a pair
        R1 = 1;
        R0 = R0 XOR R1;
        DM(S_TICK, I5) = R0;
        IF EQ JUMP _ffx_t_second;
        DM(S_ACC_L, I5) = R5;
        DM(S_ACC_R, I5) = R6;
        R0 = DM(S_CUR_L, I5);             // half way between the last pair and this one
        R1 = DM(S_PREV_L, I5);
        F2 = F0 + F1;
        R0 = DM(S_CUR_R, I5);
        R1 = DM(S_PREV_R, I5);
        F3 = F0 + F1;
        R0 = 0x3f000000;
        F2 = F2 * F0;
        F3 = F3 * F0;
        JUMP _ffx_t_out;
_ffx_t_second:
        R0 = 1;
        COMP(R7, R0);
        IF EQ JUMP _ffx_t_read;           // a held loop does not record
        R0 = DM(S_ACC_L, I5);
        F0 = F0 + F5;
        R1 = 0x46000000;                  // half the sum, 16384 a unit
        F0 = F0 * F1;
        R2 = 0x46fffe00;
        F0 = CLIP F0 BY F2;
        R3 = TRUNC F0;
        R3 = LSHIFT R3 BY 16;
        R0 = DM(S_ACC_R, I5);
        F0 = F0 + F6;
        F0 = F0 * F1;
        F0 = CLIP F0 BY F2;
        R0 = TRUNC F0;
        R1 = 0xffff;
        R0 = R0 AND R1;
        R3 = R3 OR R0;
        R0 = LSHIFT R15 BY 2;
        R0 = R0 + R12;
        I4 = R0;
        DM(0, I4) = R3;
        R1 = 1;
        R0 = R15 + R1;
        R15 = R0 AND R14;
        R0 = DM(S_COUNT, I5);
        R0 = R0 + R1;
        R0 = MIN(R0, R14);
        DM(S_COUNT, I5) = R0;
_ffx_t_read:
        R9 = 0x3f800000;                     // the gain
        R4 = 0x40000000;                     // the lag behind the last pair written, in pairs
        R0 = 2;
        COMP(R7, R0);
        IF EQ JUMP _ffx_t_lag;
        IF GT JUMP _ffx_t_stepping;
        R0 = 0;
        COMP(R7, R0);
        IF EQ JUMP _ffx_t_head;
        F4 = F10 - F8;                    // the loop: from N pairs back up to the last
        F4 = F4 + F9;
        F1 = F10 - F8;                    // 32 pairs of fade at both ends
        F1 = MIN(F1, F8);
        R0 = 0x3d000000;
        F1 = F1 * F0;
        F9 = MIN(F1, F9);
        F8 = F8 + F13;
        F0 = F8 - F10;
        COMP(F8, F10);
        IF GE R8 = R0;
        JUMP _ffx_t_head;
_ffx_t_lag:                               // VINYL: the lag grows by what the speed lacks; under a quarter of the speed it fades
        F0 = F9 - F13;
        F8 = F8 + F0;
        R0 = 0x467a0000;
        F8 = MIN(F8, F0);
        R0 = 0x40000000;
        F4 = F8 + F0;
        F1 = F13 * F0;
        F1 = F1 + F1;
        F9 = MIN(F1, F9);
        JUMP _ffx_t_head;
_ffx_t_stepping:                          // STEP: F8 = the place in the sixteenth, S_A = which one
        F8 = F8 + F9;
        R0 = DM(S_A, I5);
        R1 = 1;
        R1 = R0 + R1;
        R2 = 3;
        R1 = R1 AND R2;
        F2 = F8 - F13;
        COMP(F8, F13);
        IF GE R8 = R2;
        IF GE R0 = R1;
        DM(S_A, I5) = R0;
        R1 = DM(S_F, I5);
        R0 = LSHIFT R0 BY 2;
        R0 = R0 + R1;
        I4 = R0;
        R0 = DM(0, I4);
        F4 = F0 * F13;
        R1 = 0x40000000;
        F4 = F4 + F1;
        F1 = F13 - F8;
        F1 = MIN(F1, F8);
        R0 = 0x3d000000;
        F1 = F1 * F0;
        F1 = MAX(F1, F0);
        F9 = MIN(F1, F9);
_ffx_t_head:                              // the pair F4 back, interpolated
        R0 = DM(S_CUR_L, I5);
        DM(S_PREV_L, I5) = R0;
        R0 = DM(S_CUR_R, I5);
        DM(S_PREV_R, I5) = R0;
        R1 = TRUNC F4;
        F0 = FLOAT R1;
        F4 = F4 - F0;
        R0 = DM(S_COUNT, I5);             // nothing there yet: silence
        COMP(R0, R1);
        R0 = 0;
        IF LE R9 = R0;
        R0 = 0x38800000;
        F9 = F9 * F0;
        FFX_PAIR(R2);
        R3 = LSHIFT R2 BY 16;
        R3 = ASHIFT R3 BY -16;
        R2 = ASHIFT R2 BY -16;
        F2 = FLOAT R2;
        F3 = FLOAT R3;
        R0 = 1;
        R1 = R1 + R0;
        R0 = R15 - R1;
        R0 = R0 AND R14;
        R0 = LSHIFT R0 BY 2;
        R0 = R0 + R12;
        I4 = R0;
        R0 = DM(0, I4);
        R1 = LSHIFT R0 BY 16;
        R1 = ASHIFT R1 BY -16;
        R0 = ASHIFT R0 BY -16;
        F0 = FLOAT R0;
        F1 = FLOAT R1;
        F0 = F0 - F2;
        F0 = F0 * F4;
        F2 = F2 + F0;
        F2 = F2 * F9;
        F1 = F1 - F3;
        F1 = F1 * F4;
        F3 = F3 + F1;
        F3 = F3 * F9;
        DM(S_CUR_L, I5) = R2;
        DM(S_CUR_R, I5) = R3;
        R2 = DM(S_PREV_L, I5);            // this sample is the last pair: the line between them runs to the next one
        R3 = DM(S_PREV_R, I5);
_ffx_t_out:
        R0 = 0;
        COMP(R7, R0);
        IF EQ R2 = R5;                    // the head follows the input
        IF EQ R3 = R6;
        R0 = 3;
        COMP(R7, R0);
        IF NE JUMP _ffx_t_store;
        R0 = DM(S_E2, I5);                // STEP SHIFTER: balance
        F2 = F2 - F5;
        F2 = F2 * F0;
        F2 = F2 + F5;
        F3 = F3 - F6;
        F3 = F3 * F0;
        F3 = F3 + F6;
_ffx_t_store:
        DM(0, I1) = R2;
        DM(32, I1) = R3;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
        NOP;
_ffx_tape_end: NOP;
    DM(S_D, I5) = R8;
    JUMP _ffx_delay_fix;

// ---- SLICER: a gate on the tempo (EDIT1, _ffx_notes), half open, depth EDIT2. AUTO PAN: EDIT1 the rate as CHO/FLG, EDIT2 the depth ----
_ffx_gate:
    R7 = 0x3f800000;
    R0 = FREEFX_T_PAN;
    COMP(R6, R0);
    IF EQ JUMP _ffx_g_pan;
    CALL _ffx_quarter;
    R0 = DM(FREEFX_EDIT1_WORD, I3);
    R1 = _ffx_notes;
    CALL _ffx_pick;
    F1 = F10 * F0;                        // the step's length in samples
    R3 = 0x42000000;
    R4 = 0x40000000;
    DK_DIV(F2, F3, F1, F4, F5, F6);
    R0 = DM(S_PHASE, I5);
    F2 = F2 + F0;
    F3 = F2 - F7;
    COMP(F2, F7);
    IF GE R2 = R3;
    F3 = F2 - F7;                         // a step shorter than a block would need two
    COMP(F2, F7);
    IF GE R2 = R3;
    DM(S_PHASE, I5) = R2;
    F13 = F7 - F9;
    R1 = 0x3f000000;
    COMP(F0, F1);
    IF LT R13 = R7;                       // the open half
    R14 = R13;
    JUMP _ffx_g_go;
_ffx_g_pan:
    CALL _ffx_lfo;
    R7 = 0x3f800000;
    R1 = 0;
    F2 = MAX(F0, F1);
    F2 = F2 * F9;
    F13 = F7 - F2;
    F2 = -F0;
    F2 = MAX(F2, F1);
    F2 = F2 * F9;
    F14 = F7 - F2;
_ffx_g_go:                                // the gains F13 and F14, reached over the block
    R10 = DM(S_A, I5);                    // kept as 1 - gain: the cleared state is open
    R11 = DM(S_B, I5);
    F0 = F7 - F13;
    F1 = F7 - F14;
    DM(S_A, I5) = R0;
    DM(S_B, I5) = R1;
    F10 = F7 - F10;
    F11 = F7 - F11;
    R2 = 0x3d000000;
    F13 = F13 - F10;
    F13 = F13 * F2;
    F14 = F14 - F11;
    F14 = F14 * F2;
    LCNTR = DK_BLOCK, DO _ffx_gate_end UNTIL LCE;
        F10 = F10 + F13;
        F11 = F11 + F14;
        R0 = DM(0, I0);
        F0 = F0 * F10;
        DM(0, I1) = R0;
        R0 = DM(32, I0);
        F0 = F0 * F11;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_gate_end: NOP;
    JUMP _ffx_limit;

// F0 = the peak of both sides of this block, or what is left of the last ones (S_C, falling by F11 a block)
_ffx_peak:
    R3 = 0;
    I4 = I0;
    LCNTR = DK_FX_BLOCK, DO _ffx_peak_end UNTIL LCE;
        R0 = DM(I4, M6);
        F0 = ABS F0;
        F3 = MAX(F3, F0);
        NOP;
        NOP;
_ffx_peak_end: NOP;
    R0 = DM(S_C, I5);
    F0 = F0 * F11;
    F0 = MAX(F0, F3);
    DM(S_C, I5) = R0;
    RTS;

// ---- LIMITER: 2^(4 e1) times the input, held under 2^(-3 (1 - e2)) ----
_ffx_limiter:
    R1 = 0x40800000;
    F2 = F8 * F1;
    DK_EXP2(F12, F2, R3, F4, R1, F1);
    R1 = 0x40400000;
    F2 = F9 * F1;
    F2 = F2 - F1;
    DK_EXP2(F13, F2, R3, F4, R1, F1);
    R11 = 0x3f7eb852;
    CALL _ffx_peak;
    R1 = 0x38d1b717;
    F2 = F0 + F1;
    R4 = 0x40000000;
    DK_DIV(F5, F13, F2, F4, F0, F1);
    F5 = MIN(F5, F12);
    R10 = DM(S_A, I5);                    // down at once, up over the block
    F10 = MIN(F10, F5);
    R0 = DM(S_B, I5);
    R0 = PASS R0;
    IF EQ R10 = R5;
    R0 = 1;
    DM(S_B, I5) = R0;
    DM(S_A, I5) = R5;
    F13 = F5 - F10;
    R2 = 0x3d000000;
    F13 = F13 * F2;
    R11 = R10;
    R14 = R13;
    LCNTR = DK_BLOCK, DO _ffx_limiter_end UNTIL LCE;
        F10 = F10 + F13;
        NOP;
        R0 = DM(0, I0);
        F0 = F0 * F10;
        DM(0, I1) = R0;
        R0 = DM(32, I0);
        F0 = F0 * F10;
        DM(32, I1) = R0;
        R0 = DM(I0, M6);
        R0 = DM(I1, M6);
_ffx_limiter_end: NOP;
    JUMP _ffx_limit;

// ---- JAG FILTER: a low pass that jumps to another place on every sixteenth, within e2 around e1 ----
_ffx_jag:
    CALL _ffx_quarter;
    R0 = 0x3e800000;
    F1 = F10 * F0;
    R3 = 0x42000000;
    R4 = 0x40000000;
    DK_DIV(F2, F3, F1, F4, F5, F6);
    R0 = DM(S_PHASE, I5);
    F2 = F2 + F0;
    R1 = 0x3f800000;
    F3 = F2 - F1;
    COMP(F2, F1);
    IF LT JUMP _ffx_jag_held;
    R2 = R3;
    R0 = DM(S_D, I5);                     // the next number of a 32-bit sequence
    R4 = 0x41a7;
    R0 = R0 * R4 (SSI);
    R4 = 0x3039;
    R0 = R0 + R4;
    DM(S_D, I5) = R0;
    R0 = LSHIFT R0 BY -1;
    R4 = 0x3fffffff;
    R0 = R0 AND R4;
    F0 = FLOAT R0;
    R4 = 0x30800000;
    F0 = F0 * F4;
    R4 = 0x3f000000;
    F0 = F0 - F4;
    DM(S_C, I5) = R0;
_ffx_jag_held:
    DM(S_PHASE, I5) = R2;
    R0 = DM(S_C, I5);
    F0 = F0 * F9;
    F8 = F8 + F0;
    R1 = 0;
    F8 = MAX(F8, F1);
    R1 = 0x3f800000;
    F8 = MIN(F8, F1);
    R9 = 0x3f333333;
    R6 = FREEFX_T_LPF;
    JUMP _ffx_filter;

// ---- TOUCH WAH: a resonant band that the level opens: e1 its rest, e2 how far ----
_ffx_wah:
    R11 = 0x3f7c28f6;
    CALL _ffx_peak;
    F0 = F0 + F0;
    R1 = 0x3f800000;
    F0 = MIN(F0, F1);
    F0 = F0 * F9;
    R2 = DM(S_D, I5);                     // an eighth of the way a block
    F0 = F0 - F2;
    R3 = 0x3e000000;
    F0 = F0 * F3;
    F0 = F2 + F0;
    DM(S_D, I5) = R0;
    R1 = 0x3f19999a;
    F0 = F0 * F1;
    R1 = 0x3f19999a;
    F8 = F8 * F1;
    R1 = 0x3e4ccccd;
    F8 = F8 + F1;
    F8 = F8 + F0;
    R1 = 0x3f800000;
    F8 = MIN(F8, F1);
    R9 = 0x3f400000;

// ---- BAND PLUS and the filter models, from the rows of _ffx_models: the tap (0 low, 1 high, 2 band), the second stage (0 none, 1 one pole, 2 two
// poles), 1 / Q without resonance, what resonance takes from it, the drive, the dry part ----
_ffx_model:
    FFX_IS(FREEFX_T_WAH, _ffx_m_wah);
    FFX_IS(FREEFX_T_BANDPLUS, _ffx_m_plus);
    R0 = FREEFX_T_MODELS;
    R0 = R6 - R0;
    JUMP _ffx_m_row;
_ffx_m_wah:
    R0 = 14;
    JUMP _ffx_m_row;
_ffx_m_plus:
    R0 = 15;
_ffx_m_row:
    R1 = R0 + R0;
    R0 = R0 + R1;
    R0 = LSHIFT R0 BY 3;                  // 24 bytes a row
    R1 = _ffx_models;
    R0 = R0 + R1;
    I2 = R0;
    R1 = 0x41100000;
    F2 = F8 * F1;
    DK_EXP2(F0, F2, R3, F4, R1, F1);
    R1 = 0x3a23d70a;
    F2 = F0 * F1;
    DK_TAN(F7, F2, F3, F4, F5, R1, F1);   // g
    R0 = DM(2, I2);
    R1 = DM(3, I2);
    F1 = F1 * F9;
    F8 = F0 - F1;                         // k
    F0 = F7 + F8;
    F0 = F0 * F7;
    R1 = 0x3f800000;
    F2 = F0 + F1;
    R4 = 0x40000000;
    DK_RECIP(F10, F2, F4, F0);            // a1, a2, a3 of the first stage
    F11 = F10 * F7;
    F12 = F11 * F7;
    R9 = 0x3fb50481;                      // the second stage, Butterworth
    F0 = F7 + F9;
    F0 = F0 * F7;
    R1 = 0x3f800000;
    F2 = F0 + F1;
    DK_RECIP(F13, F2, F4, F0);
    F14 = F13 * F7;
    F15 = F14 * F7;
    R0 = 0x3f800000;                         // the one pole: g / (1 + g)
    F1 = F0 + F7;
    DK_DIV(F2, F7, F1, F4, F3, F5);
    DM(S_A, I5) = R2;
    DM(S_B, I5) = R8;                     // k
    R0 = DM(4, I2);
    R1 = R0;
    R2 = 0x3f800000;
    DK_DIV(F3, F2, F1, F4, F5, F6);
    DM(S_C, I5) = R3;                     // 1 / drive
    I3 = I5;
    R0 = DM(0, I3);
    LCNTR = 2, DO _ffx_model_side UNTIL LCE;
        LCNTR = DK_BLOCK, DO _ffx_model_end UNTIL LCE;
            R5 = DM(0, I0);
            DM(S_D, I5) = R5;
            R0 = DM(4, I2);               // the drive: x - 4 / 27 x^3 of the driven input, clipped at 1.5: steep 1, peak 1
            F5 = F5 * F0;
            R1 = 0x3fc00000;
            F5 = CLIP F5 BY F1;
            F1 = F5 * F5;
            F1 = F1 * F5;
            R2 = 0x3e17b426;
            F1 = F1 * F2;
            F5 = F5 - F1;
            R1 = DM(S_C, I5);
            F5 = F5 * F1;
            R6 = DM(40, I3);              // ic1, ic2
            R7 = DM(41, I3);
            F3 = F5 - F7;
            F0 = F10 * F6;
            F1 = F11 * F3;
            F2 = F0 + F1;                 // the band
            F0 = F11 * F6;
            F1 = F12 * F3;
            F0 = F0 + F1;
            F3 = F0 + F7;                 // the low
            F0 = F2 + F2;
            F6 = F0 - F6;
            R1 = 0x40800000;                 // the resonance stays within the part
            F6 = CLIP F6 BY F1;
            F0 = F3 + F3;
            F7 = F0 - F7;
            F7 = CLIP F7 BY F1;
            DM(40, I3) = R6;
            DM(41, I3) = R7;
            R0 = DM(S_B, I5);
            F4 = F2 * F0;                 // the band, 1 at its peak
            F1 = F5 - F4;
            F1 = F1 - F3;                 // the high
            R0 = DM(0, I2);
            R2 = 1;
            COMP(R0, R2);
            IF EQ R3 = R1;
            IF GT R3 = R4;                // F3 = the first stage's output
            R0 = DM(1, I2);
            R0 = PASS R0;
            IF EQ JUMP _ffx_model_out;
            R2 = 1;
            COMP(R0, R2);
            IF GT JUMP _ffx_model_two;
            R6 = DM(42, I3);              // one pole (trapezoidal): v = (x - s) g / (1 + g), low = v + s
            R0 = DM(S_A, I5);
            F1 = F3 - F6;
            F1 = F1 * F0;
            F2 = F1 + F6;
            F6 = F2 + F1;
            DM(42, I3) = R6;
            F1 = F3 - F2;
            R0 = DM(0, I2);
            R3 = R2;
            R2 = 1;
            COMP(R0, R2);
            IF EQ R3 = R1;
            JUMP _ffx_model_out;
_ffx_model_two:
            R6 = DM(42, I3);
            R7 = DM(43, I3);
            R5 = R3;
            F3 = F5 - F7;
            F0 = F13 * F6;
            F1 = F14 * F3;
            F2 = F0 + F1;
            F0 = F14 * F6;
            F1 = F15 * F3;
            F0 = F0 + F1;
            F3 = F0 + F7;
            F0 = F2 + F2;
            F6 = F0 - F6;
            F0 = F3 + F3;
            F7 = F0 - F7;
            DM(42, I3) = R6;
            DM(43, I3) = R7;
            F4 = F2 * F9;
            F1 = F5 - F4;
            F1 = F1 - F3;
            R0 = DM(0, I2);
            R2 = 1;
            COMP(R0, R2);
            IF EQ R3 = R1;
            IF GT R3 = R4;
_ffx_model_out:
            R0 = DM(5, I2);
            R1 = DM(S_D, I5);
            F1 = F1 * F0;
            F3 = F3 + F1;
            DM(I1, M6) = R3;
            R0 = DM(I0, M6);
            NOP;
            NOP;
_ffx_model_end: NOP;
        R0 = I3;                          // the right side's states
        R1 = 16;
        R0 = R0 + R1;
        I3 = R0;
        NOP;
        NOP;
_ffx_model_side: NOP;
    JUMP _ffx_done;

// ---- TUBE EQ: the EQ's output (I1 is one side in) through 4 / 3 tanh(x + 0.15) without its offset ----
_ffx_tube:
    R0 = I1;
    R1 = 128;
    R0 = R0 - R1;
    I4 = R0;
    R10 = 0x40400000;
    R12 = 0x41d80000;
    R13 = 0x41100000;
    R14 = 0x40000000;
    R15 = 0x3e19999a;
    R9 = 0x3faaa993;
    R8 = 0x3e4b7093;
    LCNTR = DK_FX_BLOCK, DO _ffx_tube_end UNTIL LCE;
        R0 = DM(0, I4);
        F0 = F0 + F15;
        F0 = CLIP F0 BY F10;
        F1 = F0 * F0;
        F2 = F1 + F12;
        F0 = F0 * F2;
        F1 = F1 * F13;
        F1 = F1 + F12;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;
        F0 = F0 * F9;
        F0 = F0 - F8;
        NOP;
_ffx_tube_end: DM(I4, M6) = R0;
    JUMP _ffx_limit;

// F0 = the entry of the 16-word table at R1 that the knob value F0 (0 .. 1) picks, eight knob steps an entry.
_ffx_pick:
    R2 = 0x417e0000;
    F0 = F0 * F2;
    R2 = 0;
    F0 = MAX(F0, F2);
    R2 = 0x41700000;
    F0 = MIN(F0, F2);
    R0 = TRUNC F0;
    R0 = LSHIFT R0 BY 2;
    R0 = R0 + R1;
    I4 = R0;
    R0 = DM(0, I4);
    RTS;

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
// BPM SYNC DELAY, MOD DELAY: the times in quarter notes, 1/64 1/32 1/16T 1/16 1/8T 1/16. 1/8 1/4T 1/8. 1/4 1/2T 1/4. 1/2 1/1T 1/2. 1/1.
.VAR _ffx_notes[16] = 0x3d800000, 0x3e000000, 0x3e2aaaab, 0x3e800000, 0x3eaaaaab, 0x3ec00000, 0x3f000000, 0x3f2aaaab,
    0x3f400000, 0x3f800000, 0x3faaaaab, 0x3fc00000, 0x40000000, 0x402aaaab, 0x40400000, 0x40800000;
// GRAIN SHIFTER: the slices in quarter notes.
.VAR _ffx_slices[16] = 0x3f000000, 0x3eaaaaab, 0x3e800000, 0x3e4ccccd, 0x3e2aaaab, 0x3e000000, 0x3dcccccd, 0x3daaaaab,
    0x3d800000, 0x3d4ccccd, 0x3d2aaaab, 0x3d000000, 0x3ccccccd, 0x3caaaaaa, 0x3c800000, 0x3c2aaaab;
// The three formants of a, e, i, o, u in Hz (published averages of a male voice).
.VAR _ffx_vowels[15] = 0x44368000, 0x44884000, 0x45188000,
    0x44048000, 0x44e60000, 0x451b0000,
    0x43870000, 0x450f2000, 0x453c2000,
    0x440e8000, 0x44520000, 0x4516a000,
    0x43960000, 0x44598000, 0x450c0000;
// The loopers: the length in quarter notes, 1/1 .. 1/64 (one that does not fit plays at half its length).
.VAR _ffx_loops[16] = 0x40800000, 0x40400000, 0x40000000, 0x3fc00000, 0x3faaaaab, 0x3f800000, 0x3f400000, 0x3f2aaaab, 0x3f000000, 0x3ec00000, 0x3eaaaaab, 0x3e800000, 0x3e2aaaab, 0x3e000000, 0x3daaaaab, 0x3d800000;
// STEP SHIFTER: how many sixteenths back each of the four plays, eight orders.
.VAR _ffx_steps[32] = 0x00000000, 0x3f800000, 0x40000000, 0x40400000, 0x00000000, 0x3f800000, 0x00000000, 0x3f800000, 0x00000000, 0x00000000, 0x3f800000, 0x40000000, 0x00000000, 0x3f800000, 0x3f800000, 0x40400000, 0x40000000, 0x00000000, 0x40000000, 0x00000000, 0x00000000, 0x40000000, 0x3f800000, 0x40400000, 0x40400000, 0x40000000, 0x3f800000, 0x00000000, 0x3f800000, 0x40400000, 0x00000000, 0x40000000;
// The filter models: LPF MS MG P5 OB ACID, HPF MS P5 OB ACID, BPF and BPF MS P5 OB ACID, then TOUCH WAH and BAND PLUS (tap, stage 2, k, its fall, drive, dry).
.VAR _ffx_models[96] = 0, 0, 0x40000000, 0x3ff70a3d, 0x40400000, 0x00000000, 0, 2, 0x3fe66666, 0x3fd47ae1, 0x3f800000, 0x00000000, 0, 2, 0x3fcccccd, 0x3fc28f5c, 0x3fa66666, 0x00000000, 0, 0, 0x3fcccccd, 0x3fb33333, 0x3f800000, 0x00000000, 0, 1, 0x3ff33333, 0x3fee147b, 0x40000000, 0x00000000, 1, 0, 0x40000000, 0x3ff70a3d, 0x40400000, 0x00000000, 1, 2, 0x3fcccccd, 0x3fc28f5c, 0x3fa66666, 0x00000000, 1, 0, 0x3fcccccd, 0x3fb33333, 0x3f800000, 0x00000000, 1, 1, 0x3ff33333, 0x3fee147b, 0x40000000, 0x00000000, 2, 0, 0x40000000, 0x3fe66666, 0x3f800000, 0x00000000, 2, 0, 0x40000000, 0x3ff70a3d, 0x40400000, 0x00000000, 2, 2, 0x3fcccccd, 0x3fc28f5c, 0x3fa66666, 0x00000000, 2, 0, 0x3fb33333, 0x3f99999a, 0x3f800000, 0x00000000, 2, 1, 0x3ff33333, 0x3fee147b, 0x40000000, 0x00000000, 2, 0, 0x3f800000, 0x3f8ccccd, 0x3f800000, 0x3e19999a, 2, 0, 0x3fcccccd, 0x3fb33333, 0x3f800000, 0x3f800000;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _freefx_desc;
.VAR _freefx_desc = DK_FX_MAGIC;
.VAR _freefx_desc1 = DK_FX_V1;
.VAR _freefx_desc2 = FREEFX_KNOBS;
.VAR _freefx_desc3 = 256;
.VAR _freefx_desc4 = 2;
.VAR _freefx_desc5 = 0;

// The delay lines, left and right: cleared by the effect itself.
.PKBSS _ffx_rings, 65536;
