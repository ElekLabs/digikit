// The cursor of the fine reader (sample/pcm16_stereo_fine.inc, a private part of it): whether it plays, where it is after a
// block, and the silence behind a voice's last frame.

#ifndef DK_SAMPLE_FINE_CURSOR_INC
#define DK_SAMPLE_FINE_CURSOR_INC

.SECTION/PM seg_pmco;
// The cursor's piece cut to the sample: 0 <= start, end <= frames, the third word of the sources. FRAMES = that word.
// Clobbers R0-R3, I4, I1; I0 stays the caller's state.
_dk_fine_bounds:
    I4 = DM(DK_FINE_L_SOURCES, I5);
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R0 = 0;
    NOP;
    R3 = DM(2, I4);
    R1 = DM(0, I1);
    R2 = DM(1, I1);
    R1 = MAX(R1, R0);
    R2 = MAX(R2, R0);
    R1 = MIN(R1, R3);
    R2 = MIN(R2, R3);
    DM(0, I1) = R1;
    DM(1, I1) = R2;
    DM(DK_FINE_L_FRAMES, I5) = R3;
    RTS;

// The cursor that _dk_fine_advance found, and silence behind the voice's last frame.
_dk_fine_store:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R0 = DM(DK_FINE_L_NEXT_INDEX, I5);
    R1 = DM(DK_FINE_L_NEXT_FRAC, I5);
    R2 = DM(DK_FINE_L_NEXT_DONE, I5);
    DM(2, I1) = R0;
    DM(3, I1) = R1;
    DM(5, I1) = R2;
    R7 = DM(DK_FINE_L_COUNT, I5);
    JUMP _dk_fine_silence;

// R0 = 1 when the cursor plays: not done, start < end, the index inside. Also I1 = the cursor, R12 = lo, R6 = hi.
_dk_fine_valid:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R0 = 0;
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R7 = DM(2, I1);
    R1 = DM(5, I1);
    R2 = 1;
    R1 = R1 AND R2;
    IF NE RTS;
    COMP(R12, R6);
    IF GE RTS;
    COMP(R7, R12);
    IF LT RTS;
    COMP(R7, R6);
    IF GE RTS;
    R0 = 1;
    RTS;

// The cursor over 32 outputs, as the linear reader moves it: into NEXT_INDEX, NEXT_FRAC and NEXT_DONE (the caller writes
// the cursor), and COUNT = how many of the outputs have a frame to read.
_dk_fine_advance:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R14 = DM(DK_FINE_L_RATE, I5);
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R2 = DM(2, I1);
    R9 = DM(3, I1);
    R15 = DM(5, I1);
    R11 = 0xffff;
    R7 = 32;
    // backwards in a loop the way out is below its first frame
    R1 = 2;
    R4 = R15 AND R1;
    IF EQ JUMP _dk_fine_advance_from;
    R14 = PASS R14;
    IF LT R12 = DM(DK_FINE_L_FIRST, I5);
_dk_fine_advance_from:
    // inside after all 32: the end point is enough, the path is one line
    R0 = LSHIFT R14 BY 5;
    R1 = ASHIFT R0 BY -16;
    R0 = R0 AND R11;
    R0 = R0 + R9;
    R3 = LSHIFT R0 BY -16;
    R3 = R3 + R2;
    R3 = R3 + R1;
    R0 = R0 AND R11;
    R13 = 0;
    COMP(R3, R12);
    IF LT JUMP _dk_fine_advance_left;
    COMP(R3, R6);
    IF LT JUMP _dk_fine_advance_store;
_dk_fine_advance_left:
    // A loop longer than one step never ends: the position is the end point taken back into the loop, whole lengths at a time.
    R1 = 2;
    R4 = R15 AND R1;
    IF EQ JUMP _dk_fine_search;
    R4 = DM(DK_FINE_L_FIRST, I5);
    R4 = R6 - R4;
    COMP(R4, R1);
    IF LT JUMP _dk_fine_walk;
    R1 = ABS R14;
    R1 = LSHIFT R1 BY -16;
    COMP(R1, R4);
    IF GE JUMP _dk_fine_walk;
_dk_fine_advance_down:
    COMP(R3, R6);
    IF LT JUMP _dk_fine_advance_up;
    R3 = R3 - R4;
    JUMP _dk_fine_advance_down;
_dk_fine_advance_up:
    COMP(R3, R12);
    IF GE JUMP _dk_fine_advance_store;
    R3 = R3 + R4;
    JUMP _dk_fine_advance_up;
// A voice that does not loop, ending in this block: the positions only go one way, so the last output inside is searched
// for by halves (five steps, whatever the output; the walk below takes each output in turn).
_dk_fine_search:
    R10 = ASHIFT R14 BY -16;
    R14 = R14 AND R11;
    R5 = R6 - 1;
    R7 = 0;                               // the last step known to be inside (0: the cursor itself)
    R13 = 16;
    LCNTR = 5, DO _dk_fine_search_end UNTIL LCE;
        R1 = R7 + R13;
        R3 = R1 * R10 (SSI);
        R3 = R3 + R2;
        R0 = R1 * R14 (UUI);
        R0 = R0 + R9;
        R4 = LSHIFT R0 BY -16;
        R3 = R3 + R4;
        R4 = MAX(R3, R12);
        R4 = MIN(R4, R5);
        COMP(R4, R3);
        IF EQ R7 = PASS R1;
_dk_fine_search_end: R13 = LSHIFT R13 BY -1;
    R7 = R7 + 1;                          // the step that leaves the piece, and the voice ends there
    R3 = R7 * R10 (SSI);
    R3 = R3 + R2;
    R0 = R7 * R14 (UUI);
    R0 = R0 + R9;
    R4 = LSHIFT R0 BY -16;
    R3 = R3 + R4;
    R0 = R0 AND R11;
    R13 = 1;
    JUMP _dk_fine_advance_store;
_dk_fine_walk:
    R10 = ASHIFT R14 BY -16;
    R14 = R14 AND R11;
    R3 = PASS R2;
    R0 = PASS R9;
    R7 = 0;
    R13 = 0;
_dk_fine_walk_step:
    R7 = R7 + 1;
    R0 = R0 + R14;
    R1 = LSHIFT R0 BY -16;
    R0 = R0 AND R11;
    R3 = R3 + R10;
    R3 = R3 + R1;
    COMP(R3, R12);
    IF LT JUMP _dk_fine_walk_out;
    COMP(R3, R6);
    IF LT JUMP _dk_fine_walk_next;
_dk_fine_walk_out:
    R2 = PASS R15;
    DK_CURSOR_WRAP(R3, R2, DK_FINE_LOAD_FIRST, R12, R6, R4, R1, _dk_fine_walk_wrap_up, _dk_fine_walk_wrapped, _dk_fine_walk_done);
_dk_fine_walk_next:
    R1 = 32;
    COMP(R7, R1);
    IF LT JUMP _dk_fine_walk_step;
    JUMP _dk_fine_advance_store;
_dk_fine_walk_done:
    R13 = 1;
_dk_fine_advance_store:
    DM(DK_FINE_L_NEXT_INDEX, I5) = R3;
    DM(DK_FINE_L_NEXT_FRAC, I5) = R0;
    DM(DK_FINE_L_NEXT_DONE, I5) = R13;
    DM(DK_FINE_L_COUNT, I5) = R7;
    RTS;

// Zero both outputs from frame R7 (0 to 32) on.
_dk_fine_silence:
    I0 = DM(DK_FINE_L_OUTPUTS, I5);
    R0 = 32;
    R0 = R0 - R7;
    IF LE RTS;
    M2 = R7;
    I1 = DM(0, I0);
    I2 = DM(1, I0);
    R1 = 0;
    NOP;
    MODIFY(I1, M2) (NW);
    MODIFY(I2, M2) (NW);
    LCNTR = R0, DO _dk_fine_silence_end UNTIL LCE;
        DM(I1, M6) = R1;
_dk_fine_silence_end: DM(I2, M6) = R1;
    RTS;

#endif
