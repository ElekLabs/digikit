// Takes a frame back into a loop [first, end), whole lengths at a time.
//
// _dk_loop_up, _dk_loop_down (private entries: CALL, return with RTS): R7 = the frame, R3 = the loop's length (not 0).
//   up: R2 = first, until R7 >= first.   down: R6 = end, until R7 < end.

#ifndef DK_SAMPLE_LOOP_WRAP_INC
#define DK_SAMPLE_LOOP_WRAP_INC

.SECTION/PM seg_pmco;
_dk_loop_up:
    COMP(R7, R2);
    IF GE RTS;
    R7 = R7 + R3;
    JUMP _dk_loop_up;
_dk_loop_down:
    COMP(R7, R6);
    IF LT RTS;
    R7 = R7 - R3;
    JUMP _dk_loop_down;

#endif
