// The markers of the loop that a voice of the fine reader plays, when they are moved under a note: the SHARC form of
// <dk/peer/loop_markers_in_force.h>, whose words describe the rule. Both are tested against
// sdk/tests/sample/loop_markers_in_force_cases.txt. The voice calls this before it sets the range of its cursor; the fade
// over the loop that comes out is then sample/loop_fade.inc's to take.
//
// _dk_loop_markers_take (private entry: CALL, returns with RTS):
//   I0       three words of the voice: first frame, end (0: nothing in force), the cursor's frame at the last block
//   R0, R1, R2   the asked first frame, end and fade of the loop (<dk/sample/loop_piece.h>)
//   R3       the fade that the last block played;  R9 the sample's frames
//   R6       the cursor's frame;  R14 the magnitude of its rate, Q16.16;  R15 not 0: the loop plays backwards
// Returns R0, R1, R2 = the first frame, end and fade to play;  R4 = 1: the cursor must go to where the loop begins.
// Clobbers R3, R5, R7, R8, R10-R12, R14.

#ifndef DK_SAMPLE_LOOP_MARKERS_INC
#define DK_SAMPLE_LOOP_MARKERS_INC

#define DK_LOOP_MARKERS_WORDS 3

.SECTION/PM seg_pmco;
.GLOBAL _dk_loop_markers_take;
_dk_loop_markers_take:
    R4 = R4 - R4;
    R10 = DM(0, I0);                      // first in force
    R11 = DM(1, I0);                      // end in force
    R12 = DM(2, I0);                      // the cursor at the last block
    DM(2, I0) = R6;
    R14 = LSHIFT R14 BY -11;              // the frames a block goes over
    R14 = R14 + 1;
    R11 = PASS R11;
    IF EQ JUMP _dk_loop_markers_all;
    R5 = 8;
    R5 = R14 + R5;
    R7 = R11 - R10;
    COMP(R5, R7);
    IF GE JUMP _dk_loop_markers_all;      // a loop that a block covers whole
    R5 = LSHIFT R14 BY -2;
    R14 = R14 + R5;
    R5 = 8;
    R14 = R14 + R5;                       // the reach of the reads
    R3 = MAX(R3, R2);                     // the zone of the fade
    R15 = PASS R15;
    IF NE JUMP _dk_loop_markers_back;
    COMP(R6, R12);
    IF GE JUMP _dk_loop_markers_near;
    // gone round: a loop that moved out of the pass begins now; else the end is taken
    R5 = R0 + 1;
    COMP(R5, R11);
    IF GE JUMP _dk_loop_markers_jump;
    R5 = R10 + 1;
    COMP(R1, R5);
    IF LE JUMP _dk_loop_markers_jump;
    R11 = PASS R1;
    JUMP _dk_loop_markers_take_first;     // at the round both are taken
_dk_loop_markers_near:
    R5 = R6 + R14;
    R7 = R11 - R3;
    COMP(R5, R7);
    IF GE JUMP _dk_loop_markers_made;
_dk_loop_markers_take_first:
    R5 = R0 + 1;
    COMP(R5, R11);
    IF LT R10 = PASS R0;
    JUMP _dk_loop_markers_made;
_dk_loop_markers_back:
    COMP(R6, R12);
    IF LE JUMP _dk_loop_markers_near_back;
    R5 = R0 + 1;
    COMP(R5, R11);
    IF GE JUMP _dk_loop_markers_jump;
    R5 = R10 + 1;
    COMP(R1, R5);
    IF LE JUMP _dk_loop_markers_jump;
    R10 = PASS R0;
    JUMP _dk_loop_markers_take_end;
_dk_loop_markers_near_back:
    R5 = R6 - R14;
    R7 = R10 + R3;
    COMP(R5, R7);
    IF LE JUMP _dk_loop_markers_made;
_dk_loop_markers_take_end:
    R5 = R10 + 1;
    COMP(R1, R5);
    IF GT R11 = PASS R1;
_dk_loop_markers_made:
    R5 = R10 + 1;
    COMP(R11, R5);
    IF LE JUMP _dk_loop_markers_all;
    // the fade over these markers: at most half of the loop and the sample beside it
    R5 = R11 - R10;
    R5 = LSHIFT R5 BY -1;
    R2 = MIN(R2, R5);
    R5 = PASS R10;
    R15 = PASS R15;
    IF NE R5 = R9 - R11;
    R2 = MIN(R2, R5);
    R0 = PASS R10;
    R1 = PASS R11;
    JUMP _dk_loop_markers_all;
_dk_loop_markers_jump:
    R4 = 1;
_dk_loop_markers_all:
    DM(0, I0) = R0;
    DM(1, I0) = R1;
    RTS;

#endif
