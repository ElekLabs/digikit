// Which loop a block of the fine reader (sample/pcm16_stereo_fine.inc, a private part of it) plays, whether the note has
// gone round it, and which of the two streams serves a run of reads.

#ifndef DK_SAMPLE_FINE_LOOP_INC
#define DK_SAMPLE_FINE_LOOP_INC

.SECTION/PM seg_pmco;
// The loop of this block: FIRST, OWN and GONE, and what sample/loop_reads.inc is told. I1 = the cursor on return.
// A loop from start with no fade, asked and in force, is one test.
_dk_fine_take_loop:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    I4 = DM(DK_FINE_L_STATE, I5);
    M4 = DK_FINE_S_LOOP;
    NOP; NOP;
    MODIFY(I4, M4) (NW);
    R0 = 0;
    DM(DK_FINE_L_OWN, I5) = R0;
    R12 = DM(0, I1);
    DM(DK_FINE_L_FIRST, I5) = R12;
    DM(_dk_loop_reads_first) = R12;
    DM(_dk_loop_reads_fade) = R0;
    R1 = DM(DK_FINE_L_FRAMES, I5);
    DM(_dk_loop_reads_frames) = R1;
    R0 = DM(0, I4);                       // asked
    R1 = DM(1, I4);
    R2 = DM(4, I4);                       // the fade in force
    R3 = R0 OR R1;
    R3 = R3 OR R2;
    IF EQ JUMP _dk_fine_round;
    R6 = DM(1, I1);
    R14 = DM(DK_FINE_L_RATE, I5);
    R15 = DM(DK_FINE_L_MODE, I5);
    R2 = DM(DK_FINE_L_DONE, I5);
    R9 = DM(DK_FINE_L_FRAMES, I5);
    CALL _dk_loop_fade_take;
    DM(DK_FINE_L_FIRST, I5) = R0;
    DM(_dk_loop_reads_first) = R0;
    DM(_dk_loop_reads_fade) = R1;
    DM(_dk_loop_reads_inv) = R2;
    R3 = R0 - R12;
    R3 = R3 OR R1;
    IF EQ JUMP _dk_fine_round;
    R3 = 1;
    DM(DK_FINE_L_OWN, I5) = R3;
    // on into _dk_fine_round

// GONE for this block, and the state's word for the next: the cursor has been round [FIRST, end). A loop moved past the
// cursor (first above it, backwards end below it) has not been gone round. I1 = the cursor, kept.
_dk_fine_round:
    I4 = DM(DK_FINE_L_STATE, I5);
    M4 = DK_FINE_S_GONE;
    R3 = 0;
    NOP;
    MODIFY(I4, M4) (NW);
    DM(DK_FINE_L_GONE, I5) = R3;
    R0 = DM(DK_FINE_L_DONE, I5);
    R1 = 2;
    R0 = R0 AND R1;
    IF EQ RTS;
    R3 = DM(M5, I4);
    R12 = DM(DK_FINE_L_FIRST, I5);
    R6 = DM(1, I1);
    R2 = DM(2, I1);
    R4 = DM(3, I1);
    R14 = DM(DK_FINE_L_RATE, I5);
    R0 = LSHIFT R14 BY 5;                 // the block's way, with the fraction
    R0 = R0 + R4;
    R0 = ASHIFT R0 BY -16;
    R0 = R0 + R2;                         // the frame the block ends on, before any wrap
    R14 = PASS R14;
    IF LT JUMP _dk_fine_round_back;
    COMP(R2, R12);
    IF LT R3 = R3 - R3;
    DM(DK_FINE_L_GONE, I5) = R3;
    R1 = 1;
    COMP(R0, R6);
    IF GE R3 = PASS R1;
    DM(M5, I4) = R3;
    RTS;
_dk_fine_round_back:
    COMP(R2, R6);
    IF GE R3 = R3 - R3;
    DM(DK_FINE_L_GONE, I5) = R3;
    R1 = 1;
    COMP(R0, R12);
    IF LT R3 = PASS R1;
    DM(M5, I4) = R3;
    RTS;

// The reads of a path: R8 of them into I2. A loop from start with no fade goes through sample/loop_reads.inc only while a
// read can still see behind the frame the note came from.
_dk_fine_reads:
    R0 = DM(DK_FINE_L_OWN, I5);
    R0 = PASS R0;
    IF NE JUMP _dk_loop_reads;
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_stream;
    R0 = DM(_dk_loop_reads_entered);
    R0 = PASS R0;
    IF NE JUMP _dk_sinc6_stream;
    R10 = PASS R10;
    IF LT JUMP _dk_fine_reads_back;
    R0 = R12 + 1;
    R0 = R0 + 1;
    COMP(R7, R0);
    IF LT JUMP _dk_loop_reads;
    JUMP _dk_sinc6_stream;
_dk_fine_reads_back:
    R0 = 3;
    R0 = R6 - R0;
    COMP(R7, R0);
    IF GE JUMP _dk_loop_reads;
    JUMP _dk_sinc6_stream;

#endif
