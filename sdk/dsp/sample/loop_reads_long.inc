// A long loop with a fade (sample/loop_reads.inc, a private part of it): each pass read straight, and the outputs in the
// fade read a second time and mixed.

#ifndef DK_SAMPLE_LOOP_READS_LONG_INC
#define DK_SAMPLE_LOOP_READS_LONG_INC

.SECTION/PM seg_pmco;
// The second reads and the mix of a pass wait for the next pass, whose first read can belong to the last output.
_dk_loop_reads_long:
    R0 = 0;
    DM(_dk_loop_reads_wait_n) = R0;
_dk_loop_reads_pass:
    R4 = DM(_dk_loop_reads_end);          // the frame where the pass ends
    R6 = DM(_dk_loop_reads_fade);
    R2 = R4 - R6;                         // and where its fade begins
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF GE JUMP _dk_loop_reads_pass_bounds;
    R4 = DM(_dk_loop_reads_first);
    R2 = R4 + R6;
_dk_loop_reads_pass_bounds:
    DM(_dk_loop_reads_fade_at) = R2;
    CALL _dk_loop_reads_count;
    DM(_dk_loop_reads_pass_n) = R0;
    R4 = DM(_dk_loop_reads_fade_at);
    CALL _dk_loop_reads_count;
    DM(_dk_loop_reads_before_n) = R0;
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    DM(_dk_loop_reads_pass_at) = R7;
    DM(_dk_loop_reads_pass_frac) = R9;
    R0 = DM(_dk_loop_reads_out);
    R1 = DM(_dk_loop_reads_out0);
    R0 = R0 - R1;
    R0 = LSHIFT R0 BY -3;                 // 8 bytes a read
    DM(_dk_loop_reads_pass_k) = R0;       // reads before this pass
    R8 = DM(_dk_loop_reads_pass_n);
    R8 = PASS R8;
    IF NE CALL _dk_loop_reads_straight;
    CALL _dk_loop_reads_second;
    // outputs m0 .. m1 - 1: their first read (2 m) lies in this pass's fade
    R3 = DM(_dk_loop_reads_pass_k);
    R0 = DM(_dk_loop_reads_before_n);
    R0 = R0 + R3;
    R0 = R0 + 1;
    R0 = LSHIFT R0 BY -1;                 // m0
    R1 = DM(_dk_loop_reads_pass_n);
    R1 = R1 + R3;
    R1 = R1 + 1;
    R1 = LSHIFT R1 BY -1;                 // m1
    R1 = R1 - R0;
    DM(_dk_loop_reads_wait_n) = R1;
    DM(_dk_loop_reads_wait_m) = R0;
    R1 = R0 + R0;
    R1 = R1 - R3;                         // steps from the pass's first read to read 2 m0
    R7 = DM(_dk_loop_reads_pass_at);
    R9 = DM(_dk_loop_reads_pass_frac);
    CALL _dk_loop_reads_on;
    DM(_dk_loop_reads_wait_at) = R7;
    DM(_dk_loop_reads_wait_frac) = R9;
    R0 = DM(_dk_loop_reads_left);
    R0 = PASS R0;
    IF EQ JUMP _dk_loop_reads_second;
    // round the loop
    R7 = DM(_dk_loop_reads_at);
    R3 = DM(_dk_loop_reads_len);
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF LT R3 = -R3;
    R7 = R7 - R3;
    DM(_dk_loop_reads_at) = R7;
    JUMP _dk_loop_reads_pass;

// The second reads of the outputs that wait, one loop length away, and their mix.
_dk_loop_reads_second:
    R8 = DM(_dk_loop_reads_wait_n);
    R8 = PASS R8;
    IF LE RTS;
    R8 = R8 + R8;
    CALL _dk_loop_reads_limits;
    R7 = DM(_dk_loop_reads_wait_at);
    R9 = DM(_dk_loop_reads_wait_frac);
    R0 = DM(_dk_loop_reads_len);
    R1 = DM(_dk_loop_reads_step);
    R1 = PASS R1;
    IF LT R0 = -R0;
    R7 = R7 - R0;
    I2 = _dk_loop_reads_in;
    CALL _dk_loop_reads_call;
    // t of the first output and its step, from the path of the reads
    R3 = DM(_dk_loop_reads_inv);
    R2 = DM(_dk_loop_reads_fade);
    R9 = DM(_dk_loop_reads_wait_frac);
    R9 = LSHIFT R9 BY -1;
    R9 = R9 * R3 (SSF);                   // the part of a frame
    R5 = DM(_dk_loop_reads_step_frac);
    R5 = LSHIFT R5 BY -1;
    R5 = R5 * R3 (SSF);
    R10 = DM(_dk_loop_reads_step);
    R1 = R10 * R3 (SSI);
    R1 = R1 + R5;
    R1 = R1 + R1;                         // two reads an output
    R0 = DM(_dk_loop_reads_wait_at);
    R10 = PASS R10;
    IF LT JUMP _dk_loop_reads_second_back;
    R4 = DM(_dk_loop_reads_end);
    R4 = R4 - R2;
    R0 = R0 - R4;
    R0 = R0 * R3 (SSI);
    R0 = R0 + R9;
    JUMP _dk_loop_reads_second_mix;
_dk_loop_reads_second_back:
    R4 = DM(_dk_loop_reads_first);
    R4 = R4 + R2;
    R0 = R4 - R0;
    R0 = R0 * R3 (SSI);
    R0 = R0 - R9;
    R1 = -R1;
_dk_loop_reads_second_mix:
    CALL _dk_loop_curve;
    R0 = DM(_dk_loop_reads_wait_m);
    R0 = LSHIFT R0 BY 4;                  // two reads an output
    R1 = DM(_dk_loop_reads_out0);
    R0 = R0 + R1;
    I0 = R0;
    I1 = _dk_loop_reads_in;
    R15 = DM(_dk_loop_reads_wait_n);
    R0 = 0;
    DM(_dk_loop_reads_wait_n) = R0;
    JUMP _dk_loop_mix_reads;

#endif
