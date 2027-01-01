// The reads of a loop that has its own first frame or a fade, for the fine reader (sample/pcm16_stereo_fine.inc). A loop
// from start with no fade does not come here.
//
// The positions of the reads are the path of the reader, wrapped into the loop [first, end). What a read sees:
//   limits   the frames that may be read: forward [min(start, first - fade), end), backwards [start, end + fade), in both
//            inside the sample. A frame outside is read as the nearest one inside. A read that is tested against the limits
//            alone is "straight".
//   way      the reads go by the sign of the step. The fade is cut to the frames the sample has on the side that the rate
//            gives, and a sharp fall of the rate turns the step round for a block (sample/pcm16_stereo_fine.inc). The limits
//            hold such a block inside the sample; a short loop, which mixes whole pieces, stands still instead.
//   lead-in  until the note has gone round (_dk_loop_reads_entered 0), the reads before first + 2 forwards, at or above
//            end - 3 backwards, are straight.
//   no fade  behind the lead-in the loop is read as a loop (sample/sinc6_stream.inc).
//   short    a loop that fits the window, with a fade: the reads go round a copy of its frames with the fade mixed in
//            (sample/loop_reads_short.inc).
//   long     a longer loop with a fade: each pass is read straight, so the reads behind a wrap see the frames before the
//            loop, and the outputs in the fade are read a second time, one loop length away (sample/loop_reads_long.inc).
// The fade is the last `fade` frames of the loop forward and the first backwards. What lies behind the loop: see the
// reader's header.
//
// _dk_loop_reads (private entry: CALL, returns with RTS): the registers of _dk_sinc6_stream for R8 reads (an even count):
// R7, R9 position; R10, R5 step; R12, R6 start and end; R3 the loop's length, or 0 when the reads do not wrap; I1, I3 the
// planes; I2 the output, a static buffer (its pointer moves by bytes), with a word of room behind it. The caller sets
// _dk_loop_reads_first, _fade, _inv (the step of the fade, sample/loop_fade.inc), _frames (the sample's) and _entered (1: the note has been round
// this loop, or the run starts round it).
// Clobbers what _dk_sinc6_stream does, and R6, R8, R12, I2. M5 = 0, M6 = 1.
//
// Needs "dsp/sample/sinc6_stream.inc" before it.

#ifndef DK_SAMPLE_LOOP_READS_INC
#define DK_SAMPLE_LOOP_READS_INC

#include "dsp/sample/loop_curve.inc"
#include "dsp/sample/loop_mix.inc"
#include "dsp/sample/loop_wrap.inc"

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
    R0 = DM(_dk_loop_reads_entered);
    R0 = PASS R0;
    IF NE JUMP _dk_loop_reads_inside_loop;
    R10 = PASS R10;
    IF LT JUMP _dk_loop_reads_lead_back;
    R4 = DM(_dk_loop_reads_first);
    R4 = R4 + 1;
    R4 = R4 + 1;
    JUMP _dk_loop_reads_lead_run;
_dk_loop_reads_lead_back:
    R4 = 3;
    R4 = R6 - R4;
    R0 = DM(_dk_loop_reads_first);        // not past the loop's far side, in a loop shorter than that
    R4 = MAX(R4, R0);
_dk_loop_reads_lead_run:
    CALL _dk_loop_reads_count;
    R8 = PASS R0;
    IF EQ JUMP _dk_loop_reads_inside_loop;
    CALL _dk_loop_reads_straight;
_dk_loop_reads_inside_loop:
    R0 = DM(_dk_loop_reads_left);
    R0 = PASS R0;
    IF EQ RTS;
    // a step longer than what is left of the lead-in's way can have left the loop: back into it, whole lengths at a time
    R7 = DM(_dk_loop_reads_at);
    R3 = DM(_dk_loop_reads_len);
    R2 = DM(_dk_loop_reads_first);
    R6 = DM(_dk_loop_reads_end);
    CALL _dk_loop_up;
    CALL _dk_loop_down;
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
    R1 = 0;
    R12 = MAX(R12, R1);
    JUMP _dk_loop_reads_limits_set;
_dk_loop_reads_limits_back:
    R6 = R6 + R0;
    R1 = DM(_dk_loop_reads_frames);
    R6 = MIN(R6, R1);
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

#include "dsp/sample/loop_reads_short.inc"
#include "dsp/sample/loop_reads_long.inc"

.SECTION/DM seg_dmda;
.VAR _dk_loop_reads_in[129];             // 64 reads [left, right], and a word of room
.VAR _dk_loop_reads_first;
.VAR _dk_loop_reads_fade;
.VAR _dk_loop_reads_inv;
.VAR _dk_loop_reads_frames;
.VAR _dk_loop_reads_entered;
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
