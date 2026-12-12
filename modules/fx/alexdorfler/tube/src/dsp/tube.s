// alexdorfler/tube: a valve stage of the FX contract (<dk/gen/fx.h>), stereo, 32 frames of L R pairs per block.
// Per sample: y = LEVEL * c tanh(k x), then a DC blocker (about 10 Hz). t = GAIN (0 .. 1 = 0 .. 100 %).
//   The curve is fitted to recordings of the 207 drum waves of a classic groovebox at 0, 50 and 100 % valve (the input and output levels
//   of the aligned samples): the small-signal gain is s = 1 + t - 0.24 t^2, the knee k = 3.64 t - 1.04 t^2, c = s / k (a least-squares fit, at
//   most 0.016 from the measured medians). At 100 % a peak of 0.75 comes out at 0.68, a quiet 0.15 at 0.25; the measured curve is symmetric. tanh(u) = u (27 + u^2) / (27 + 9 u^2), u clamped to +-3.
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
    R1 = 0x3f800000;
    F2 = MIN(F2, F1);                     // t = GAIN, 0 .. 1 (100 %)
    R1 = 0x4068f5c3;                      // k = 3.64 t - 1.04 t^2
    F8 = F2 * F1;
    F0 = F2 * F2;
    R1 = 0x3f851eb8;                      // 1.04
    F0 = F0 * F1;
    F8 = F8 - F0;
    R1 = 0x3c23d70a;                      // k at least 0.01 (t = 0 is a straight line)
    F8 = MAX(F8, F1);
    R11 = 0x3f800000;                     // 1.0
    F0 = F2 + F11;                        // s = 1 + t - 0.24 t^2, the measured small-signal gain
    F1 = F2 * F2;
    R3 = 0x3e75c28f;                      // 0.24
    F1 = F1 * F3;
    F0 = F0 - F1;
    R14 = 0x40000000;                     // 2.0 for the reciprocal
    DK_DIV(F9, F0, F8, F14, F1, F3);      // c = s / k
    R3 = DM(TUBE_LEVEL_WORD, I3);
    R1 = 0;
    F3 = MAX(F3, F1);
    R1 = 0x3fa28f5c;
    F3 = MIN(F3, F1);
    F9 = F9 * F3;                         // c * LEVEL
    R10 = 0x40400000;                     // 3.0: tanh is 1 from here on
    R7 = 0xc0400000;                      // -3.0
    R15 = 0x41d80000;                     // 27.0
    R6 = 0x41100000;                      // 9.0
    R12 = 0x3f7fab9f;                     // 0.99871: the DC blocker's pole, about 10 Hz
    R4 = DM(0, I4);                       // L: last input, last output
    R5 = DM(1, I4);
    R13 = DM(2, I4);                      // R
    R11 = DM(3, I4);
    LCNTR = DK_BLOCK, DO _tube_loop UNTIL LCE;
        R0 = DM(I0, M6);                  // left
        F0 = F0 * F8;                     // u = k x, clamped to +-3
        F0 = MIN(F0, F10);
        F0 = MAX(F0, F7);
        F1 = F0 * F0;
        F2 = F1 + F15;                    // 27 + u^2
        F0 = F0 * F2;
        F1 = F1 * F6;
        F1 = F1 + F15;                    // 27 + 9 u^2
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;                     // tanh(u)
        F0 = F0 * F9;                     // c tanh(k x) * LEVEL
        F1 = F0 - F4;
        F4 = PASS F0;
        F3 = F5 * F12;
        F5 = F1 + F3;                    // the DC blocker
        F0 = PASS F5;
        DM(I1, M6) = R0;
        R0 = DM(I0, M6);                  // right
        F0 = F0 * F8;                     // u = k x, clamped to +-3
        F0 = MIN(F0, F10);
        F0 = MAX(F0, F7);
        F1 = F0 * F0;
        F2 = F1 + F15;                    // 27 + u^2
        F0 = F0 * F2;
        F1 = F1 * F6;
        F1 = F1 + F15;                    // 27 + 9 u^2
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;                     // tanh(u)
        F0 = F0 * F9;                     // c tanh(k x) * LEVEL
        F1 = F0 - F13;
        F13 = PASS F0;
        F3 = F11 * F12;
        F11 = F1 + F3;                    // the DC blocker
        F0 = PASS F11;
_tube_loop: DM(I1, M6) = R0;
    DM(0, I4) = R4;
    DM(1, I4) = R5;
    DM(2, I4) = R13;
    DM(3, I4) = R11;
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
