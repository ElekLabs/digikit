// Whether a marker ends a one-shot of the SHARC voice: the assembly form of shot_ends (src/voice/peer/ending.h), whose
// words describe the rule. Both are tested against tests/turn_ending_cases.txt.
//
// _shot_ends (private entry: CALL, returns with RTS):
//   R1       the mode, 0 REV or 3 FWD;  R4 the cursor's frame;  R2, R3 the range of this block
//   R5       the end of the last block's range;  R12 the frames the block can move, rounded up
// Returns R6 = 1: the note ends. Clobbers R5, R7.

#ifndef SHOT_ENDING_INC
#define SHOT_ENDING_INC

#include "dsp/sample/fine_frames.inc"

.SECTION/PM seg_pmco;
.GLOBAL _shot_ends;
_shot_ends:
    R6 = 1;
    COMP(R4, R2);
    IF LT RTS;
    COMP(R4, R3);
    IF GE RTS;
    R6 = 0;
    R1 = PASS R1;
    IF EQ RTS;                            // REV reads away from END
    COMP(R3, R5);
    IF GE RTS;
    R5 = R4 + R12;
    R7 = DK_SAMPLE_FINE_FRAMES_AHEAD;     // the reader's window runs ahead of the cursor
    R5 = R5 + R7;
    COMP(R5, R3);
    IF LT RTS;
    R6 = 1;
    RTS;

#endif
