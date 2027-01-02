// The SHARC form of <dk/sample/loop_piece.h>: the frames of a sample loop and of its fade, from the frames of START, END and LOOP.
// The rule and its words are in that header; its cases are sdk/tests/sample/loop_piece_cases.txt, which this routine is tested against.
//
// _dk_loop_piece (private entry: CALL, returns with RTS):
//   R0   the frames of the sample
//   R2   the first frame of the piece that plays;  R3 the frame after its last one
//   R4   the frame where the loop begins, as the user set it
//   R5   the amount of the fade (the raw knob word; DK_LOOP_FADE_MAX = half of the loop)
//   R8   the shortest loop, in frames
//   R6   not 0: the loop plays backwards
// Returns R4 = the loop's first frame and R5 = the fade in frames. The loop ends at R3.
// Clobbers R1, R7, R9 (and F5 is R5, F7 is R7). R0, R2, R3, R6, R8 stay.
// The pieces that come in and go out follow from these two (the header); a voice does not need them.

#ifndef DK_SAMPLE_LOOP_PIECE_INC
#define DK_SAMPLE_LOOP_PIECE_INC

#define DK_LOOP_PIECE_FADE_MAX 0x7f00

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_piece;
_dk_loop_piece:
    // LOOP at or before START, or at or after END: the loop begins at START
    COMP(R4, R2);
    IF LE R4 = PASS R2;
    COMP(R4, R3);
    IF GE R4 = PASS R2;
    R1 = R3 - R4;
    COMP(R1, R8);
    IF GE JUMP _dk_loop_piece_long;
    // too short: the shortest loop, never longer than the piece
    R4 = PASS R2;
    R1 = R3 - R2;
    COMP(R1, R8);
    IF GT R4 = R3 - R8;
_dk_loop_piece_long:
    R7 = DK_LOOP_PIECE_FADE_MAX;
    R5 = MIN(R5, R7);
    R1 = R3 - R4;
    R1 = LSHIFT R1 BY -1;                 // half of the loop
    // fade = floor(half * amount / 32512): a float estimate, then the exact remainder (in 32 bits, small) puts it right
    F9 = FLOAT R1;
    F7 = FLOAT R5;
    F9 = F9 * F7;
    R7 = 0x38010204;                      // 1 / 32512
    F9 = F9 * F7;
    R9 = FIX F9;                          // the estimate
    R1 = R1 * R5 (SSI);                   // half * amount, the low word
    R5 = DK_LOOP_PIECE_FADE_MAX;
    R5 = R9 * R5 (SSI);
    R1 = R1 - R5;                         // the remainder of the estimate
    F5 = FLOAT R1;
    F5 = F5 * F7;
    R5 = FIX F5;
    R9 = R9 + R5;
    R7 = DK_LOOP_PIECE_FADE_MAX;
    R5 = R5 * R7 (SSI);
    R1 = R1 - R5;                         // within one of the divisor
    R5 = ASHIFT R1 BY -31;                // -1 when the remainder is negative
    R9 = R9 + R5;
    R5 = R5 AND R7;
    R1 = R1 + R5;
    COMP(R1, R7);
    IF GE R9 = R9 + 1;
    // the sample beside the loop: behind it in reverse, before it forwards
    R1 = R0 - R3;
    R6 = PASS R6;
    IF EQ R1 = PASS R4;
    R5 = MIN(R9, R1);
    RTS;

#endif
