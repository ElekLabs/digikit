// A 2x decimator for two planes at once, on fixed point: the second stage of sample/pcm16_stereo_fine.inc.
//
// The same kind of filter as filter/halfband.inc (23 taps, half of them zero, Kaiser window) built for a caller that has
// both planes as interleaved int32 and wants two float outputs: one walk, two accumulators, only the outputs that are kept.
// halfband.inc stays as it is (float, one plane, its own history ring).
//
// _dk_halfband_pair (private entry: CALL, returns with RTS): 32 outputs for each plane.
//   I1 = the input: (22 history + 64 new) frames [left, right] int32 at normal-word addresses, at most 1.25 x 2^30 in size,
//        and one frame of room behind them (read, never used). Output m is centred on input frame 2 m + 11 of this buffer.
//   I2, I3 = the two outputs, float32 = int / 2^30.
// maths:   y = sat((x[c] x 2^30 + sum over the 12 odd distances j of k_j x[c + j]) / 2^31), truncated, in the units of x.
//          The weights are in the generated table (halfband_pair_table.inc), Q31.
// SIMD (PRM, Processing Elements, SIMD Mode): PEx does the left plane, PEy the right, so one instruction is one tap of
// both; the six weights (the sides are symmetric) are in R8 .. R13 and S8 .. S13 of both elements.
// Clobbers R0-R3, R8-R13, the same S registers (the caller keeps them), I0, I2, I3, I4, M1, M2, M4, MRF, MSF. SIMD off on
// return. L registers 0, M6 = 1.
// Instructions: 19 per pair of outputs, about 640 a call.

#include "dsp/filter/halfband_pair_table.inc"
#include "dsp/util/simd.inc"

// Word N of the table at I4, into both elements' register.
#define DK_HALFBAND_PAIR_WEIGHT(N, REG, PEY_REG) \
    REG = DM(N, I4); \
    PEY_REG = DM(N, I4)

// The products of one output of each plane, to the outputs' values in F2 and S2. I0 = the first tap's frame.
#define DK_HALFBAND_PAIR_OUTPUT \
    R1 = DM(I4, M1); \
    MRF = R1 * R0 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R8 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R9 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R10 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R11 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R12 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R13 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R13 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R12 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R11 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R10 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R9 (SSF), R1 = DM(I0, M1); \
    MRF = MRF + R1 * R8 (SSF), R1 = DM(I0, M1); \
    R2 = SAT MRF (SF); \
    F2 = FLOAT R2 BY R3

.SECTION/PM seg_pmco;
.GLOBAL _dk_halfband_pair;
_dk_halfband_pair:
    I4 = _dk_halfband_pair_table;         // through I4: the offsets count words in either address space
    DK_HALFBAND_PAIR_WEIGHT(0, R8, S8);
    DK_HALFBAND_PAIR_WEIGHT(1, R9, S9);
    DK_HALFBAND_PAIR_WEIGHT(2, R10, S10);
    DK_HALFBAND_PAIR_WEIGHT(3, R11, S11);
    DK_HALFBAND_PAIR_WEIGHT(4, R12, S12);
    DK_HALFBAND_PAIR_WEIGHT(5, R13, S13);
    M1 = 4;                               // two frames on
    M2 = -48;                             // from the end of a walk back to the frames of the next output
    M4 = 22;                              // the centre of output 0: frame 11
    I0 = I1;
    I4 = I1;
    DK_SIMD_ON;
    NOP;
    R0 = 0x40000000;                      // one half
    R3 = -30;
    MODIFY(I4, M4) (NW);
    // 31 outputs in SIMD. A store writes both elements' values, so the word behind each output is written too and then
    // written again by the next output; the last output is stored one element at a time, so nothing is written past the end.
    LCNTR = 31, DO _dk_halfband_pair_end UNTIL LCE;
        DK_HALFBAND_PAIR_OUTPUT;
        DM(I2, M6) = F2;                  // left, then right in the next word
        DM(I3, M6) = S2;                  // right, then left in the next word
_dk_halfband_pair_end: MODIFY(I0, M2) (NW);
    DK_HALFBAND_PAIR_OUTPUT;
    DK_SIMD_OFF;
    NOP;
    DM(I2, M6) = F2;
    DM(I3, M6) = S2;
    RTS;
