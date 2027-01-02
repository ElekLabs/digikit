// What a turn of PLAY does under a note, on the SHARC voice: the assembly form of shot_turn (src/voice/peer/turn.h), whose
// words describe the rule. Both are tested against tests/turn_ending_cases.txt.
//
// _shot_turn (private entry: CALL, returns with RTS):
//   R3, R1   the asked mode and loop points (_shot_play_of);  R5, R6 the ones that play
//   R7       not 0: the note is done;  R8 the blocks left of a note that a marker ended;  R9 of the short fade
// Returns R3, R1 = the mode and loop points that play, R4 = 1: the reading of the last block is left, to fade out.

#ifndef SHOT_TURN_INC
#define SHOT_TURN_INC

.SECTION/PM seg_pmco;
.GLOBAL _shot_turn;
_shot_turn:
    R4 = R4 - R4;
    R8 = PASS R8;
    IF NE JUMP _shot_turn_keep;
    COMP(R3, R5);
    IF NE JUMP _shot_turn_changed;
    COMP(R1, R6);
    IF EQ RTS;
_shot_turn_changed:
    R7 = PASS R7;
    IF NE RTS;
    R9 = PASS R9;
    IF NE JUMP _shot_turn_keep;
    R4 = 1;
    RTS;
_shot_turn_keep:
    R3 = PASS R5;
    R1 = PASS R6;
    RTS;

#endif
