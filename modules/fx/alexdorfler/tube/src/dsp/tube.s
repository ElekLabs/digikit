// alexdorfler/tube: a valve stage of the FX contract (<dk/gen/fx.h>), stereo, 32 frames of L R pairs per block.
// Per sample: s = d x + b, y = s / (1 + |s|) - b / (1 + |b|), then a DC blocker (about 10 Hz) and the output gain.
//   d = 1 + 15 GAIN^2 (the drive), b = 0.2 (the bias: the curve is asymmetric, which gives the even harmonics of a valve),
//   the output gain is LEVEL * 1.44 / sqrt(d): a quiet signal gets louder as GAIN rises, a loud one is held, as a valve compresses.
// State (4 words): the DC blocker's last input and output for L and R.

#include "dk_fx.inc"
#include "dsp/util/recip.inc"
#include "tube.h"

.SECTION/PM seg_pmco;
.GLOBAL _tube_process;

_tube_process:                        // R4 = state, R8 = dk_fx_in, R12 = the row's parameter words
    I4 = R4;
    I2 = R8;
    I3 = R12;
    NOP; NOP; NOP;
    I0 = DM(DK_FX_IN_W_IN, I2);
    I1 = DM(DK_FX_IN_W_OUT, I2);
    R2 = DM(TUBE_GAIN_WORD, I3);
    R1 = 0;
    F2 = MAX(F2, F1);
    R1 = 0x3fa28f5c;                      // 1.27
    F2 = MIN(F2, F1);
    F2 = F2 * F2;
    R1 = 0x41700000;                      // 15.0
    F2 = F2 * F1;
    R11 = 0x3f800000;                     // 1.0
    F8 = F2 + F11;                        // d
    R3 = DM(TUBE_LEVEL_WORD, I3);
    R1 = 0;
    F3 = MAX(F3, F1);
    R1 = 0x3fa28f5c;
    F3 = MIN(F3, F1);
    R5 = 0x3f000000;                      // 0.5
    R6 = 0x3fc00000;                      // 1.5
    DK_RSQRT(F9, F8, F5, F6, F0, F1);     // 1 / sqrt(d)
    F9 = F9 * F3;
    R1 = 0x3fb851ec;                      // 1.44 = (1 + b)^2, the small-signal gain of the curve at d = 1
    F9 = F9 * F1;                         // the output gain
    R10 = 0x3e4ccccd;                     // b = 0.2
    R7 = 0x3e2aaaab;                      // b / (1 + b) = 1/6
    R12 = 0x3f7fab9f;                     // 0.99871: the DC blocker's pole, about 10 Hz
    R14 = 0x40000000;                     // 2.0 for the reciprocal
    R4 = DM(0, I4);                       // L: last input, last output
    R5 = DM(1, I4);
    R6 = DM(2, I4);                       // R
    R13 = DM(3, I4);
    LCNTR = DK_BLOCK, DO _tube_loop UNTIL LCE;
        R0 = DM(I0, M6);                  // left
        F0 = F0 * F8;
        F0 = F0 + F10;
        F1 = ABS F0;
        F1 = F1 + F11;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;
        F0 = F0 - F7;                     // the valve curve, 0 at silence
        F1 = F0 - F4;
        F4 = PASS F0;
        F2 = F5 * F12;
        F5 = F1 + F2;                     // the DC blocker
        F0 = F5 * F9;
        DM(I1, M6) = R0;
        R0 = DM(I0, M6);                  // right
        F0 = F0 * F8;
        F0 = F0 + F10;
        F1 = ABS F0;
        F1 = F1 + F11;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;
        F0 = F0 - F7;
        F1 = F0 - F6;
        F6 = PASS F0;
        F2 = F13 * F12;
        F13 = F1 + F2;
        F0 = F13 * F9;
_tube_loop: DM(I1, M6) = R0;
    DM(0, I4) = R4;
    DM(1, I4) = R5;
    DM(2, I4) = R6;
    DM(3, I4) = R13;
    R0 = DK_FX_OK;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// dk_fx_desc: magic, contract, n_params, state_bytes, max_call_depth, stack_bytes.
.GLOBAL _tube_desc;
.VAR _tube_desc = DK_FX_MAGIC;
.VAR _tube_desc1 = DK_FX_V1;
.VAR _tube_desc2 = TUBE_KNOBS;
.VAR _tube_desc3 = 16;
.VAR _tube_desc4 = 0;
.VAR _tube_desc5 = 0;
