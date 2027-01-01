// The mixers of a loop's fade: what goes out mixed with what lies one loop length away and comes in. _frames mixes PCM16
// frames (in a window, sample/sinc6_window.inc), _reads mixes the fine reader's reads. They know samples and weights only:
// which are in a fade, and the curve, are the caller's.
//
// THE FADE'S DESIGN
//   piece   <dk/sample/loop_piece.h> turns START, END, LOOP, amount and direction into frames: first, end, fade.
//   reader  takes first and fade beside its cursor (both zero: a loop from start with no fade).
//   force   sample/loop_fade.inc: which loop and fade a block plays.
//   reads   sample/loop_reads.inc: the reads of a loop with its own first frame or a fade.
//   mixers  this file: samples and weights in, samples out, no state.
//   curve   sample/loop_curve.inc: equal power.
//   judge   tests/support/loop_signal.py: the signal that a loop with its fade should be.
//
// _dk_loop_mix_frames (private entry: CALL, return with RTS), R15 frames of both planes, two a round by SIMD; no frame
// past the R15th is read or written, so the ends of a sample can be an end of the fade:
//   I0, I2   byte addresses of the first frame that goes out, left and right
//   I1, I3   byte addresses of the frame that comes in with it
//   I4, I5   byte addresses of the mixed frames
//            With M4 = -2 (down through the frames) these are the lower frame of the first pair.
//   M4       2: up through the frames; -2: down
//   R15      frames, at least 1
//   R8, R9, R10 = the weight out, its step and the step of the step (Q31), R11, R12, R13 = the same of the weight in.
//   PEy (S registers) takes the second frame of a pair, at the higher address.
//   mixed = (out x R8 + in x R11, rounded) / 2: two loud frames at equal power reach 1.41 of full scale, so the frames
//   are written at half scale and the caller doubles what it reads. Nothing clips.
// Clobbers R1-R6, R8-R12, R14, S1-S6, S8-S12, MRF, MRB, MSF, MSB, I0-I5. M5 = 0, M6 = 1.
// _dk_loop_mix_reads: R15 outputs (2 reads each, int32 [left, right]), mixed in place; the two reads of an output share a
// weight, and the weights move from output to output. R8-R13 as above.
//   I0, I1   the reads that go out and the reads that come in (normal-word addresses)
// Clobbers R1, R2, R4, R8, R9, R11, R12, S1, S2, S4, S8-S13, M4, MRF, MSF, I0, I1. M5 = 0.
// Instructions: 18 a frame pair (_frames), 16 an output (_reads), and about 10 a call.

#include "dsp/util/simd.inc"

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_mix_frames;
.GLOBAL _dk_loop_mix_reads;
_dk_loop_mix_frames:
    R14 = LSHIFT R15 BY -1;               // the pairs; LCNTR = 0 would not mean none
    R14 = PASS R14;
    IF EQ JUMP _dk_loop_mix_frames_odd;
    DK_SIMD_ON;
    NOP;
    LCNTR = R14, DO _dk_loop_mix_frames_end UNTIL LCE;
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
        R4 = ASHIFT R4 BY -1;
        R6 = ASHIFT R6 BY -1;
        R8 = R8 + R9;
        R9 = R9 + R10;
        R11 = R11 + R12;
        R12 = R12 + R13;
        DM(I4, M4) = R4 (SW);
_dk_loop_mix_frames_end: DM(I5, M4) = R6 (SW);
    DK_SIMD_OFF;
    NOP;
_dk_loop_mix_frames_odd:
    R14 = 1;
    R14 = R15 AND R14;
    IF EQ RTS;
    // The last frame of an odd count, alone. Up, it is the next pair's lower frame, at PEx's weights; down, its upper
    // frame, at PEy's.
    R1 = M4;
    R1 = PASS R1;
    IF GT JUMP _dk_loop_mix_frames_last;
    R8 = S8;
    R11 = S11;
    MODIFY(I0, M6) (SW);
    MODIFY(I1, M6) (SW);
    MODIFY(I2, M6) (SW);
    MODIFY(I3, M6) (SW);
    MODIFY(I4, M6) (SW);
    MODIFY(I5, M6) (SW);
_dk_loop_mix_frames_last:
    R1 = DM(M5, I0) (SWSE);
    R2 = DM(M5, I1) (SWSE);
    R3 = DM(M5, I2) (SWSE);
    R5 = DM(M5, I3) (SWSE);
    MRF = R1 * R8 (SSF);
    MRF = MRF + R2 * R11 (SSFR);
    R4 = MR1F;
    MRB = R3 * R8 (SSF);
    MRB = MRB + R5 * R11 (SSFR);
    R6 = MR1B;
    R4 = ASHIFT R4 BY -1;
    R6 = ASHIFT R6 BY -1;
    DM(M5, I4) = R4 (SW);
    DM(M5, I5) = R6 (SW);
    RTS;

_dk_loop_mix_reads:
    S8 = R8;
    S9 = R9;
    S10 = R10;
    S11 = R11;
    S12 = R12;
    S13 = R13;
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
        R9 = R9 + R10;
        R11 = R11 + R12;
        R12 = R12 + R13;
_dk_loop_mix_reads_end: DM(I0, M4) = R4;
    DK_SIMD_OFF;
    RTS;
