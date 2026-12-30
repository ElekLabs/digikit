// A 2x decimator for two planes at once, on fixed point: the second stage of sample/pcm16_stereo_fine.inc.
//
// The same kind of filter as filter/halfband.inc (23 taps, half of them zero, Kaiser window) built for a caller that has
// both planes as interleaved int32 and wants two float outputs: one walk, two accumulators, only the outputs that are kept.
// halfband.inc stays as it is (float, one plane, its own history ring).
//
// _dk_halfband_pair (private entry: CALL, returns with RTS): 32 outputs for each plane.
//   I1 = the input: (22 history + 64 new) frames [left, right] int32, at most 1.25 x 2^30 in size, and one frame of room
//        behind them (read, never used). Output m is centred on input frame 2 m + 11 of this buffer.
//   I2, I3 = the two outputs, float32 = int / 2^30.
// maths:   y = sat((x[c] x 2^30 + sum over the 12 odd distances j of k_j x[c + j]) / 2^31), truncated, in the units of x.
//          The weights are in the generated table (halfband_pair_table.inc), Q31.
// Clobbers R0-R4, I0, I2, I3, I4, I8, M1, M2, M4, MRF, MRB. L registers 0, M6 = M14 = 1.
// Instructions: 35 per pair of outputs, about 1,130 a call.

#include "dsp/filter/halfband_pair_table.inc"

#define DK_HALFBAND_PAIR_TAP \
    MRF = MRF + R1 * R4 (SSF), R1 = DM(I0, M6); \
    MRB = MRB + R2 * R4 (SSF), R2 = DM(I0, M1), R4 = PM(I8, M14)

.SECTION/PM seg_pmco;
.GLOBAL _dk_halfband_pair;
_dk_halfband_pair:
    R3 = -30;
    R0 = 0x40000000;                      // one half
    M1 = 3;                               // from a right word to the left word two frames on
    M2 = -48;                             // from the end of a walk back to the frames of the next output
    M4 = 22;                              // the centre of output 0: frame 11
    I0 = I1;
    I4 = I1;
    NOP; NOP; NOP;
    MODIFY(I4, M4) (NW);
    LCNTR = 32, DO _dk_halfband_pair_end UNTIL LCE;
        R1 = DM(I4, M6);
        MRF = R1 * R0 (SSF), R2 = DM(I4, M1);
        I8 = _dk_halfband_pair_table;
        MRB = R2 * R0 (SSF), R1 = DM(I0, M6), R4 = PM(I8, M14);
        R2 = DM(I0, M1);
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        DK_HALFBAND_PAIR_TAP;
        R1 = SAT MRF (SF);
        R2 = SAT MRB (SF);
        F1 = FLOAT R1 BY R3;
        F2 = FLOAT R2 BY R3, DM(I2, M6) = F1;
        DM(I3, M6) = F2;
_dk_halfband_pair_end: MODIFY(I0, M2) (NW);
    RTS;
