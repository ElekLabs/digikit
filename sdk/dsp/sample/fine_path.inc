// The path of the reads of the fine reader (sample/pcm16_stereo_fine.inc, a private part of it): from the cursor, wrapped
// into its loop; the seam that the stream takes; and the history from nothing.

#ifndef DK_SAMPLE_FINE_PATH_INC
#define DK_SAMPLE_FINE_PATH_INC

.SECTION/PM seg_pmco;
// LOOPS = the loop's length, end - first, when the reads wrap, else 0: the loop bit, 2 frames or more, and neither the rate
// nor the last rate steps over the whole loop. Leaves I1, R12 = start, R6 = end.
_dk_fine_loops:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    R3 = 0;
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R0 = DM(DK_FINE_L_DONE, I5);
    R1 = 2;
    R0 = R0 AND R1;
    IF EQ JUMP _dk_fine_loops_set;
    R2 = DM(DK_FINE_L_FIRST, I5);
    R2 = R6 - R2;
    COMP(R2, R1);
    IF LT JUMP _dk_fine_loops_set;
    R0 = DM(DK_FINE_L_RATE, I5);
    R0 = ABS R0;
    R0 = LSHIFT R0 BY -16;
    COMP(R0, R2);
    IF GE JUMP _dk_fine_loops_set;
    R0 = DM(DK_FINE_L_LAST_RATE, I5);
    R0 = ABS R0;
    R0 = LSHIFT R0 BY -16;
    COMP(R0, R2);
    IF GE JUMP _dk_fine_loops_set;
    R3 = PASS R2;
_dk_fine_loops_set:
    DM(DK_FINE_L_LOOPS, I5) = R3;
    RTS;

// The path of reads for _dk_sinc6_stream: from the cursor + R0 x 2^-17 frames, R1 x 2^-23 frames per read.
// Also the planes' byte addresses (see "Sample reads" in pcm16_stereo.inc) and the piece.
_dk_fine_path:
    I1 = DM(DK_FINE_L_CURSOR, I5);
    I0 = DM(DK_FINE_L_SOURCES, I5);
    NOP; NOP;
    R12 = DM(0, I1);
    R6 = DM(1, I1);
    R7 = DM(2, I1);
    R9 = DM(3, I1);
    R9 = LSHIFT R9 BY 16;
    R3 = DM(DK_FINE_L_LOOPS, I5);
    R10 = ASHIFT R1 BY -23;
    R5 = LSHIFT R1 BY 9;
    R1 = ASHIFT R0 BY -17;
    R2 = LSHIFT R0 BY 15;
    R9 = R9 + R2;
    R7 = R7 + R1 + CI;
    R3 = PASS R3;
    IF EQ JUMP _dk_fine_placed;
    // Into the loop. What lies ahead always wraps; what lies behind only when the cursor has gone round.
    R0 = DM(DK_FINE_L_GONE, I5);
    DM(_dk_loop_reads_entered) = R0;
    R3 = PASS R3;
    IF EQ JUMP _dk_fine_placed;
    R2 = DM(DK_FINE_L_FIRST, I5);
    R1 = DM(DK_FINE_L_RATE, I5);
    R1 = PASS R1;
    IF LT JUMP _dk_fine_into_back;
    R0 = PASS R0;
    IF NE CALL _dk_loop_up;
    COMP(R7, R6);
    IF LT JUMP _dk_fine_placed;
    R0 = 1;                               // a run that starts round the loop is in it
    DM(_dk_loop_reads_entered) = R0;
    CALL _dk_loop_down;
    JUMP _dk_fine_placed;
_dk_fine_into_back:
    R0 = PASS R0;
    IF NE CALL _dk_loop_down;
    COMP(R7, R2);
    IF GE JUMP _dk_fine_placed;
    R0 = 1;
    DM(_dk_loop_reads_entered) = R0;
    CALL _dk_loop_up;
_dk_fine_placed:
    R13 = 0x40000000;                     // byte offset of the DDR alias
    R4 = 2;
    R14 = LSHIFT R12 BY -1;
    R0 = DM(0, I0);
    DK_PLANE_BYTE_ADDRESS(R0, R14, R4, R13, R1);
    I1 = R0;
    R0 = DM(1, I0);
    DK_PLANE_BYTE_ADDRESS(R0, R14, R4, R13, R1);
    I3 = R0;
    RTS;

// The stream's seam from the path: R13 = the loop length behind lo, R11 = what follows hi - 1.
_dk_fine_seam:
    R13 = PASS R3;
    R11 = R6 - 1;
    R3 = PASS R3;
    IF NE R11 = PASS R12;
    RTS;

// The history from nothing: the 22 reads before the first of the next block, at the rate R13.
_dk_fine_prime:
    DM(DK_FINE_L_LAST_RATE, I5) = R13;
    CALL _dk_fine_loops;
    R13 = DM(DK_FINE_L_LAST_RATE, I5);
    R1 = -11;
    R0 = R1 * R13 (SSI);
    R1 = LSHIFT R13 BY 6;
    CALL _dk_fine_path;
    I2 = _dk_fine_work;                   // sample/loop_reads.inc writes static buffers only
    R8 = 22;
    CALL _dk_fine_seam;
    CALL _dk_fine_reads;
    I5 = _dk_fine_local;
    I0 = _dk_fine_work;
    I4 = DM(DK_FINE_L_STATE, I5);
    NOP; NOP;
    R0 = I4;
    I8 = R0;
    DK_FINE_COPY(44, _dk_fine_primed_end);
    RTS;

#endif
