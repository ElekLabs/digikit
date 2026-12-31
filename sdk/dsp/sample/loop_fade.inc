// The loop and the fade in force of a voice of the fine reader. The caller writes what it asks for; a new loop (another
// first frame or end) holds at once, a new fade over the same loop only in a block whose reads stay outside both the old
// and the new fade, so that no weight jumps under a sounding frame. It holds at once where a block covers the whole loop,
// and where the old fade is longer than the sample has frames beside the loop on the new side (a change of direction).
//
// The rule is that of <dk/peer/loop_in_force.h>, the voice of a peer CPU; both are tested against
// sdk/tests/sample/loop_in_force_cases.txt.
//
// _dk_loop_fade_take (private entry: CALL, returns with RTS):
//   I4       six words of the voice: asked first frame, asked fade, then the first frame, end, fade and step in force
//   I1       the cursor
//   R12, R6  its start and end;  R14 its rate;  R2 its done word (bit 1: loop);  R15 0 in a note's first block
//   R9       the sample's frames; start and end lie in [0, R9]
//   R0, R1   the asked first frame of the loop and length of the fade, as <dk/sample/loop_piece.h> gives them (0, 0: the
//            loop begins at start, no fade). The first frame is cut to [start, end], the fade to the loop's length and to the
//            frames of the sample that lie beside the loop: before it forwards (first), behind it backwards (R9 - end).
// Returns R0 = the loop's first frame, R1 = the fade in frames, R2 = its step: q - q / 2^15 with q = (2^31 - 1) / fade, both
// rounded down.
// Clobbers R3, R4, R14.

#ifndef DK_SAMPLE_LOOP_FADE_INC
#define DK_SAMPLE_LOOP_FADE_INC

#define DK_LOOP_FADE_WORDS 6

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_fade_take;
_dk_loop_fade_take:
    R3 = 2;
    R3 = R2 AND R3;
    IF EQ R0 = PASS R12;
    IF EQ R1 = R1 - R1;
    R0 = MAX(R0, R12);
    R0 = MIN(R0, R6);
    // R4 = the widest fade this direction can read; the mixers write and read by it
    R4 = PASS R0;
    R14 = PASS R14;
    IF LT R4 = R9 - R6;
    R3 = R6 - R0;
    R4 = MIN(R4, R3);
    R1 = MIN(R1, R4);
    R3 = R1 - R1;
    R1 = MAX(R1, R3);
    R15 = PASS R15;
    IF EQ JUMP _dk_loop_fade_new;
    R2 = DM(2, I4);
    COMP(R0, R2);
    IF NE JUMP _dk_loop_fade_new;
    R2 = DM(3, I4);
    COMP(R6, R2);
    IF NE JUMP _dk_loop_fade_new;
    R2 = DM(4, I4);
    COMP(R2, R4);
    IF GT JUMP _dk_loop_fade_new;
    COMP(R1, R2);
    IF EQ JUMP _dk_loop_fade_held;
    R3 = ABS R14;                         // the frames a block goes over, and some room
    R3 = LSHIFT R3 BY -11;
    R4 = 8;
    R3 = R3 + R4;
    R4 = R6 - R0;
    COMP(R3, R4);
    IF GE JUMP _dk_loop_fade_new;
    R2 = MAX(R2, R1);
    R4 = DM(2, I1);
    R14 = PASS R14;
    IF LT JUMP _dk_loop_fade_back;
    R4 = R4 + R3;
    R2 = R6 - R2;
    COMP(R4, R2);
    IF LT JUMP _dk_loop_fade_new;
    JUMP _dk_loop_fade_held;
_dk_loop_fade_back:
    R4 = R4 - R3;
    R2 = R2 + R0;
    COMP(R4, R2);
    IF LT JUMP _dk_loop_fade_held;
_dk_loop_fade_new:
    DM(2, I4) = R0;
    DM(3, I4) = R6;
    DM(4, I4) = R1;
    R2 = 0;                               // the step, by long division of 2^31 - 1
    R3 = 0;
    LCNTR = 31, DO _dk_loop_fade_divide_end UNTIL LCE;
        R3 = R3 + R3;
        R3 = R3 + 1;
        R2 = R2 + R2;
        COMP(R3, R1);
        IF GE R3 = R3 - R1;
_dk_loop_fade_divide_end: IF GE R2 = R2 + 1;
    R3 = LSHIFT R2 BY -15;                // short of 1 at the far end, so that the rounding of the curve cannot reach it
    R2 = R2 - R3;
    DM(5, I4) = R2;
_dk_loop_fade_held:
    R1 = DM(4, I4);
    R2 = DM(5, I4);
    RTS;

#endif
