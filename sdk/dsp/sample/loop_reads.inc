// The reads of a loop that has its own first frame or a fade, for the fine reader (sample/pcm16_stereo_fine.inc). A loop
// from start with no fade does not come here.
//
// The positions of the reads are the path of the reader, wrapped into the loop [first, end). What a read sees:
//   limits   the frames that may be read: forward [min(start, first - fade), end), backwards [start, end + fade). A frame
//            outside is read as the nearest one inside. A read that is tested against the limits alone is "straight".
//   lead-in  the reads before the loop is entered are straight: forward those below first + 2 (when first is not start, or
//            in a note's first block), backwards in a note's first block those at or above end - 3.
//   no fade  behind the lead-in the loop is read as a loop (sample/sinc6_stream.inc).
//   short    a loop that fits the window, with a fade: its frames are copied out once, the fade mixed into them, and the
//            reads go round the copy.
//   long     a longer loop with a fade: each pass of the loop is read straight, so that the reads behind a wrap see the real
//            frames before the loop. The outputs whose first read lies in the fade are read a second time, one loop length
//            back (forward) or on (backwards), on a straight line, and mixed. The fade is the last `fade` frames of the loop
//            forward and the first backwards.
//
// _dk_loop_reads (private entry: CALL, returns with RTS): the registers of _dk_sinc6_stream for R8 reads (an even count):
// R7, R9 position; R10, R5 step; R12, R6 start and end; R3 the loop's length, or 0 when the reads do not wrap; I1, I3 the
// planes; I2 the output, with a word of room behind it. The caller sets _dk_loop_reads_first, _fade, _inv (the step of the
// fade, sample/loop_fade.inc) and _opening (1 in a note's first block).
// Clobbers what _dk_sinc6_stream does, and R6, R8, R12, I2. M5 = 0, M6 = 1.
//
// Needs "dsp/sample/sinc6_stream.inc" before it.

#ifndef DK_SAMPLE_LOOP_READS_INC
#define DK_SAMPLE_LOOP_READS_INC

#include "dsp/sample/loop_curve.inc"
#include "dsp/sample/loop_mix.inc"

.SECTION/PM seg_pmco;
_dk_loop_reads:
    DM(_dk_loop_reads_at) = R7;
    DM(_dk_loop_reads_frac) = R9;
    DM(_dk_loop_reads_step) = R10;
    DM(_dk_loop_reads_step_frac) = R5;
    DM(_dk_loop_reads_len) = R3;
    DM(_dk_loop_reads_start) = R12;
    DM(_dk_loop_reads_end) = R6;
    DM(_dk_loop_reads_left) = R8;
    R0 = I2;
    DM(_dk_loop_reads_out) = R0;
    DM(_dk_loop_reads_out0) = R0;
    R0 = I1;
    DM(_dk_loop_reads_pl) = R0;
    R0 = I3;
    DM(_dk_loop_reads_pr) = R0;
    R3 = PASS R3;
    IF EQ JUMP _dk_loop_reads_rest_straight;
    R0 = DM(_dk_loop_reads_fade);
    R0 = PASS R0;
    IF EQ JUMP _dk_loop_reads_lead;
    R0 = DK_SINC6_WINDOW_FRAMES - 5;
    COMP(R3, R0);
    IF GT JUMP _dk_loop_reads_long;
_dk_loop_reads_lead:
    R0 = DM(_dk_loop_reads_opening);
    R10 = PASS R10;
    IF LT JUMP _dk_loop_reads_lead_back;
    R4 = DM(_dk_loop_reads_first);
    R1 = R4 - R12;
    R1 = R1 OR R0;
    IF EQ JUMP _dk_loop_reads_entered;
    R4 = R4 + 1;
    R4 = R4 + 1;
    JUMP _dk_loop_reads_lead_run;
_dk_loop_reads_lead_back:
    R0 = PASS R0;
    IF EQ JUMP _dk_loop_reads_entered;
    R4 = 3;
    R4 = R6 - R4;
_dk_loop_reads_lead_run:
    CALL _dk_loop_reads_count;
    R8 = PASS R0;
    IF EQ JUMP _dk_loop_reads_entered;
    CALL _dk_loop_reads_straight;
_dk_loop_reads_entered:
    R0 = DM(_dk_loop_reads_left);
    R0 = PASS R0;
    IF EQ RTS;
    // a step longer than what is left of the lead-in's way can have left the loop: back into it, whole lengths at a time
    R7 = DM(_dk_loop_reads_at);
    R3 = DM(_dk_loop_reads_len);
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
_dk_loop_reads_up:
    COMP(R7, R12);
    IF GE JUMP _dk_loop_reads_down;
    R7 = R7 + R3;
    JUMP _dk_loop_reads_up;
_dk_loop_reads_down:
    COMP(R7, R6);
    IF LT JUMP _dk_loop_reads_inside;
    R7 = R7 - R3;
    JUMP _dk_loop_reads_down;
_dk_loop_reads_inside:
    DM(_dk_loop_reads_at) = R7;
    R0 = DM(_dk_loop_reads_fade);
    R0 = PASS R0;
    IF NE JUMP _dk_loop_reads_short;
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    R3 = DM(_dk_loop_reads_len);
    R13 = PASS R3;
    R11 = PASS R12;
    JUMP _dk_loop_reads_rest;
_dk_loop_reads_rest_straight:
    CALL _dk_loop_reads_limits;
_dk_loop_reads_rest:
    R8 = DM(_dk_loop_reads_left);
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    I2 = DM(_dk_loop_reads_out);
    JUMP _dk_loop_reads_call;

// R8 straight reads from where the path is, and the path goes on behind them.
_dk_loop_reads_straight:
    DM(_dk_loop_reads_n) = R8;
    CALL _dk_loop_reads_limits;
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    I2 = DM(_dk_loop_reads_out);
    CALL _dk_loop_reads_call;
    R1 = DM(_dk_loop_reads_n);
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    CALL _dk_loop_reads_on;
    DM(_dk_loop_reads_at) = R7;
    DM(_dk_loop_reads_frac) = R9;
    R0 = DM(_dk_loop_reads_out);
    R2 = LSHIFT R1 BY 3;                  // two words a read, in bytes
    R0 = R0 + R2;
    DM(_dk_loop_reads_out) = R0;
    R0 = DM(_dk_loop_reads_left);
    R0 = R0 - R1;
    DM(_dk_loop_reads_left) = R0;
    RTS;

// R7, R9 = the position R1 steps further on. Clobbers R0, R2, R4, R10, R5.
_dk_loop_reads_on:
    R10 = DM(_dk_loop_reads_step);
    R5 = DM(_dk_loop_reads_step_frac);
    R0 = R1 * R10 (SSI);
    R2 = R1 * R5 (UUI);
    R4 = R1 * R5 (UUF);
    R9 = R9 + R2;
    R7 = R7 + R0 + CI;
    R7 = R7 + R4;
    RTS;

// R12, R6, R3, R11, R13 = the limits, as _dk_sinc6_stream takes a piece that does not loop.
_dk_loop_reads_limits:
    R12 = DM(_dk_loop_reads_start);
    R6 = DM(_dk_loop_reads_end);
    R0 = DM(_dk_loop_reads_fade);
    R1 = DM(_dk_loop_reads_step);
    R1 = PASS R1;
    IF LT JUMP _dk_loop_reads_limits_back;
    R1 = DM(_dk_loop_reads_first);
    R1 = R1 - R0;
    R12 = MIN(R12, R1);
    JUMP _dk_loop_reads_limits_set;
_dk_loop_reads_limits_back:
    R6 = R6 + R0;
_dk_loop_reads_limits_set:
    R3 = 0;
    R13 = 0;
    R11 = R6 - 1;
    RTS;

_dk_loop_reads_call:
    R10 = DM(_dk_loop_reads_step);
    R5 = DM(_dk_loop_reads_step_frac);
    I1 = DM(_dk_loop_reads_pl);
    I3 = DM(_dk_loop_reads_pr);
    JUMP _dk_sinc6_stream;

// R0 = how many of the reads left lie, one after the other from here, before the frame R4: below it forward, at or above
// it backwards. By halves. Clobbers R1, R2, R4-R15 but R6, R8, R12.
_dk_loop_reads_count:
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    R10 = DM(_dk_loop_reads_step);
    R5 = DM(_dk_loop_reads_step_frac);
    R15 = DM(_dk_loop_reads_left);
    R14 = ASHIFT R10 BY -31;              // 0 forward, -1 backwards
    R0 = 0;
    R13 = 64;
    LCNTR = 7, DO _dk_loop_reads_count_end UNTIL LCE;
        R1 = R0 + R13;
        R11 = R1 - 1;
        R2 = R11 * R10 (SSI);
        R2 = R2 + R7;
        R2 = R2 - R4;
        R11 = R11 * R5 (UUF);
        R2 = R2 + R11;
        R11 = R1 - 1;
        R11 = R11 * R5 (UUI);
        R11 = R11 + R9;
        R2 = R2 + CI;
        R2 = R2 XOR R14;                  // below 0: the read before step R1 lies before the frame
        R11 = R15 - R1;
        R11 = NOT R11;
        R2 = R2 AND R11;
        IF LT R0 = PASS R1;
_dk_loop_reads_count_end: R13 = LSHIFT R13 BY -1;
    RTS;

// ---- a short loop with a fade: the frames of the loop, mixed, in the window ----
_dk_loop_reads_short:
    R0 = DM(_dk_loop_reads_pl);
    DM(_dk_sinc6_base_l) = R0;
    R0 = DM(_dk_loop_reads_pr);
    DM(_dk_sinc6_base_r) = R0;
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    R3 = DM(_dk_loop_reads_len);
    R13 = PASS R3;
    R11 = PASS R12;
    R4 = R12 - 1;
    R4 = R4 - 1;
    R0 = 5;
    R2 = R3 + R0;
    CALL _dk_sinc6_window;                // I1, I3 = frame 0 of the window
    R0 = I1;
    DM(_dk_loop_reads_wl) = R0;
    R0 = I3;
    DM(_dk_loop_reads_wr) = R0;
    // frame by frame: PEx and PEy a frame apart, both two frames a round
    R3 = DM(_dk_loop_reads_inv);
    R1 = R3 + R3;
    R0 = PASS R3;                         // PEy's first frame: one step in
    CALL _dk_loop_curve;
    S8 = R8;
    S9 = R9;
    S10 = R10;
    S11 = R11;
    S12 = R12;
    S13 = R13;
    R0 = DM(_dk_loop_reads_step);
    R0 = ASHIFT R0 BY -31;
    R1 = R3 + R3;
    R0 = R0 AND R1;                       // PEx's first frame: none in forward, two steps in backwards
    CALL _dk_loop_curve;
    R2 = DM(_dk_loop_reads_fade);
    R15 = R2 + 1;
    R15 = LSHIFT R15 BY -1;
    R4 = DM(_dk_loop_reads_len);
    R0 = DM(_dk_loop_reads_step);
    R0 = PASS R0;
    IF LT JUMP _dk_loop_reads_short_back;
    M4 = 2;
    R0 = DM(_dk_loop_reads_end);
    R0 = R0 - R2;                         // the first frame of the fade
    R1 = R0 - R4;                         // and the one that comes in with it
    JUMP _dk_loop_reads_short_mix;
_dk_loop_reads_short_back:
    M4 = -2;
    R0 = DM(_dk_loop_reads_first);
    R0 = R0 + R2;
    R0 = R0 - 1;
    R0 = R0 - 1;
    R1 = R0 + R4;
_dk_loop_reads_short_mix:
    R0 = R0 + R0;
    R1 = R1 + R1;
    R2 = DM(_dk_loop_reads_wl);
    R2 = R2 + R0;
    I0 = R2;
    I4 = R2;
    R2 = DM(_dk_loop_reads_wr);
    R2 = R2 + R0;
    I2 = R2;
    I5 = R2;
    R2 = DM(_dk_loop_reads_pl);
    R2 = R2 + R1;
    I1 = R2;
    R2 = DM(_dk_loop_reads_pr);
    R2 = R2 + R1;
    I3 = R2;
    R14 = 32767;
    S14 = R14;
    CALL _dk_loop_mix_frames;
    // the frames beside the loop again, from the mixed ones
    I0 = DM(_dk_loop_reads_wl);
    CALL _dk_loop_reads_round;
    I0 = DM(_dk_loop_reads_wr);
    CALL _dk_loop_reads_round;
    R15 = _dk_sinc6_table;
    R14 = 6;
    R8 = DM(_dk_loop_reads_left);
    R7 = DM(_dk_loop_reads_at);
    R9 = DM(_dk_loop_reads_frac);
    R10 = DM(_dk_loop_reads_step);
    R5 = DM(_dk_loop_reads_step_frac);
    R12 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    R3 = DM(_dk_loop_reads_len);
    I1 = DM(_dk_loop_reads_wl);
    I3 = DM(_dk_loop_reads_wr);
    I2 = DM(_dk_loop_reads_out);
    JUMP _dk_sinc6_around;

// In the plane at I0 (frame 0): the 3 frames behind the loop repeat its first ones, the 2 before it its last ones.
_dk_loop_reads_round:
    R0 = I0;
    R1 = DM(_dk_loop_reads_first);
    R1 = R1 + R1;
    R1 = R1 + R0;
    I4 = R1;                              // first
    R2 = DM(_dk_loop_reads_end);
    R2 = R2 + R2;
    R2 = R2 + R0;
    I5 = R2;                              // end
    LCNTR = 3, DO _dk_loop_reads_round_after UNTIL LCE;
        R0 = DM(I4, M6) (SWSE);
_dk_loop_reads_round_after: DM(I5, M6) = R0 (SW);
    R0 = 4;
    R2 = R2 - R0;
    I4 = R2;                              // end - 2
    R1 = R1 - R0;
    I5 = R1;                              // first - 2
    LCNTR = 2, DO _dk_loop_reads_round_before UNTIL LCE;
        R0 = DM(I4, M6) (SWSE);
_dk_loop_reads_round_before: DM(I5, M6) = R0 (SW);
    RTS;

// ---- a long loop with a fade: one pass of the loop at a time ----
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

.SECTION/DM seg_dmda;
.VAR _dk_loop_reads_in[129];             // 64 reads [left, right], and a word of room
.VAR _dk_loop_reads_first;
.VAR _dk_loop_reads_fade;
.VAR _dk_loop_reads_inv;
.VAR _dk_loop_reads_opening;
.VAR _dk_loop_reads_at;
.VAR _dk_loop_reads_frac;
.VAR _dk_loop_reads_step;
.VAR _dk_loop_reads_step_frac;
.VAR _dk_loop_reads_len;
.VAR _dk_loop_reads_start;
.VAR _dk_loop_reads_end;
.VAR _dk_loop_reads_left;
.VAR _dk_loop_reads_out;
.VAR _dk_loop_reads_out0;
.VAR _dk_loop_reads_pl;
.VAR _dk_loop_reads_pr;
.VAR _dk_loop_reads_wl;
.VAR _dk_loop_reads_wr;
.VAR _dk_loop_reads_n;
.VAR _dk_loop_reads_fade_at;
.VAR _dk_loop_reads_pass_n;
.VAR _dk_loop_reads_before_n;
.VAR _dk_loop_reads_pass_at;
.VAR _dk_loop_reads_pass_frac;
.VAR _dk_loop_reads_pass_k;
.VAR _dk_loop_reads_wait_n;
.VAR _dk_loop_reads_wait_m;
.VAR _dk_loop_reads_wait_at;
.VAR _dk_loop_reads_wait_frac;

#endif
