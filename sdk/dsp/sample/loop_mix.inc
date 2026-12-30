// The mixers of a loop's fade: what goes out mixed with what lies one loop length away and comes in. _frames mixes PCM16
// frames (for a window, sample/sinc6_window.inc), _reads mixes the fine reader's reads. They know samples and weights only:
// which are in a fade, and the curve, are the caller's. Not yet called by the reader.
//
// THE FADE'S DESIGN
//   piece   <dk/sample/loop_piece.h> turns START, END, LOOP, amount and direction into frames: first, end, fade.
//   reader  takes them beside its cursor (all zero: today) and owns the fade: a loop longer than its window is read twice
//           and mixed with one weight a read ahead of the half-band; a shorter one has its frames mixed by this file.
//   model   tests/support/loop_fade_ref.py: the positions, the second read, the weights and the frames each read may see.
//   start   the pass from START to the loop is played once; START cannot lie in the fade (fade <= half of the loop).
//   mixers  this file: samples and weights in, samples out, no state.
//   state   the fade in force: a new amount is taken up outside the old and the new fade, so no weight jumps under a sounding
//           frame. Turned during a fade, the fade ends as it began and the next one is new: at most one pass of the loop.
//   curve   equal power, as quadratics in the place in the fade; no table.
//
// _dk_loop_mix_frames (private entry: CALL, return with RTS), two frames of both planes a round, by SIMD:
//   I0, I2   byte addresses of the first frame that goes out, left and right
//   I1, I3   byte addresses of the frame that comes in with it
//   I4, I5   byte addresses of the mixed frames
//   R15      rounds (frame pairs, at least 1); an odd count of frames writes one more frame
//   R8 = weight out, R11 = weight in (Q31), R9, R12 their steps, R10, R13 the steps of the steps; R14, S14 = 32767.
//   PEy takes the second frame of a pair, so each of its registers (S) is one frame further on than PEx's and every step is
//   two frames.   mixed = out x R8 + in x R11, rounded and clipped to 16 bits
// Clobbers R1-R6, R8-R12, S1-S6, S8-S12, M4, MRF, MRB, MSF, MSB, I0-I5. M5 = 0, M6 = 1.
// _dk_loop_mix_reads: R15 outputs (2 reads each, int32 [left, right]), mixed in place; the two reads of an output share a weight.
//   I0, I1   the reads that go out and the reads that come in (normal-word addresses)
//   R8 = weight out, R11 = weight in (Q31), R9, R12 their steps per output
// Clobbers R1, R2, R4, R8, R11, S1, S2, S4, S8, S9, S11, S12, M4, MRF, MSF, I0, I1. M5 = 0.
// Instructions: 18 a frame pair (_frames), 14 an output (_reads), and about 10 a call.

#include "dsp/util/simd.inc"

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_mix_frames;
.GLOBAL _dk_loop_mix_reads;
_dk_loop_mix_frames:
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R15, DO _dk_loop_mix_frames_end UNTIL LCE;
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
_dk_loop_mix_frames_end: DM(I5, M4) = R6 (SW);
    DK_SIMD_OFF;
    RTS;

_dk_loop_mix_reads:
    S8 = R8;
    S9 = R9;
    S11 = R11;
    S12 = R12;
    M4 = 2;
    DK_SIMD_ON;
    NOP;
    LCNTR = R15, DO _dk_loop_mix_reads_end UNTIL LCE;
        R1 = DM(M5, I0);
        R2 = DM(I1, M4);
        MRF = R1 * R8 (SSF);
        MRF = MRF + R2 * R11 (SSFR);
        R4 = MR1F;
        DM(I0, M4) = R4;
        R1 = DM(M5, I0);
        R2 = DM(I1, M4);
        MRF = R1 * R8 (SSF);
        MRF = MRF + R2 * R11 (SSFR);
        R4 = MR1F;
        R8 = R8 + R9;
        R11 = R11 + R12;
_dk_loop_mix_reads_end: DM(I0, M4) = R4;
    DK_SIMD_OFF;
    RTS;
