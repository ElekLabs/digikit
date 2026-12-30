// The mixer of a loop's fade: frames of two PCM16 planes that go out, mixed with the frames one loop length away that come in,
// into frames that the fine reader takes as it takes the planes (sample/sinc6_window.inc). It knows frames and weights only:
// which frames are in a fade, and the curve, are the caller's. Not yet called by the reader.
//
// THE FADE'S DESIGN
//   piece   <dk/sample/loop_piece.h> turns START, END, LOOP, amount and direction into frames: first, end, fade.
//   reader  takes them beside its cursor (all zero: today) and owns the fade: a loop longer than its window is read twice
//           and mixed with one weight a read ahead of the half-band; a shorter one has its frames mixed by this file.
//   model   tests/support/loop_fade_ref.py: the positions, the second read, the weights and the frames each read may see.
//   start   the pass from START to the loop is played once; START cannot lie in the fade (fade <= half of the loop).
//   mixer   this file: frames and weights in, frames out, no state.
//   state   the fade in force: a new amount is taken up outside the old and the new fade, so no weight jumps under a sounding
//           frame. Turned during a fade, the fade ends as it began and the next one is new: at most one pass of the loop.
//   curve   one pair of weights per frame, from the caller's quadratics; no table.
//
// _dk_loop_mix_gain, _dk_loop_mix_power (private entries: CALL, return with RTS), two frames of both planes a round, by SIMD:
//   I0, I2   byte addresses of the first frame that goes out, left and right
//   I1, I3   byte addresses of the frame that comes in with it
//   I4, I5   byte addresses of the mixed frames
//   R15      rounds (frame pairs, at least 1); an odd count of frames writes one more frame
//   PEy takes the second frame of a pair, so each of its registers (S) is one frame further on than PEx's and every step is
//   two frames.
//   _gain (weights add to 1): R8, S8 = the weight of the frame that comes in, Q31; R9 = its step.
//     mixed = out + (in - out) x weight, rounded
//   _power (any two quadratics, so an equal-power curve without a table): R8 = weight out, R11 = weight in (Q31), R9, R12 their
//     steps, R10, R13 the steps of the steps; R14, S14 = 32767.
//     mixed = out x R8 + in x R11, rounded and clipped to 16 bits
// Clobbers R1-R6, R8-R12, S1-S6, S8-S12, M4, MRF, MRB, MSF, MSB, I0-I5. M5 = 0, M6 = 1.
// Instructions: 13 a pair (_gain), 18 a pair (_power), and 6 a call. A short-word load or store takes no compute beside it.

#include "dsp/util/simd.inc"

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_mix_gain;
.GLOBAL _dk_loop_mix_power;
_dk_loop_mix_gain:
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R15, DO _dk_loop_mix_gain_end UNTIL LCE;
        R1 = DM(I0, M4) (SWSE);
        R2 = DM(I1, M4) (SWSE);
        R3 = DM(I2, M4) (SWSE);
        R5 = DM(I3, M4) (SWSE);
        R2 = R2 - R1;
        R4 = R2 * R8 (SSFR);
        R5 = R5 - R3;
        R6 = R5 * R8 (SSFR);
        R4 = R4 + R1;
        R8 = R8 + R9;
        DM(I4, M4) = R4 (SW);
        R6 = R6 + R3;
_dk_loop_mix_gain_end: DM(I5, M4) = R6 (SW);
    DK_SIMD_OFF;
    RTS;

_dk_loop_mix_power:
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R15, DO _dk_loop_mix_power_end UNTIL LCE;
        R1 = DM(I0, M4) (SWSE);
        R2 = DM(I1, M4) (SWSE);
        R3 = DM(I2, M4) (SWSE);
        R5 = DM(I3, M4) (SWSE);
        MRF = R1 * R8 (SSF);
        MRF = MRF + R2 * R11 (SSFR);
        R4 = MR1F;
        MRB = R3 * R8 (SSF);
        MRB = MRB + R5 * R11 (SSFR);
        R6 = MR1B;
        R4 = CLIP R4 BY R14;
        R6 = CLIP R6 BY R14;
        R8 = R8 + R9;
        R9 = R9 + R10;
        R11 = R11 + R12;
        R12 = R12 + R13;
        DM(I4, M4) = R4 (SW);
_dk_loop_mix_power_end: DM(I5, M4) = R6 (SW);
    DK_SIMD_OFF;
    RTS;
