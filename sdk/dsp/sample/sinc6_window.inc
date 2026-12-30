// What a run of reads of sample/sinc6_stream.inc sees past the ends of its piece, as plain memory: a run of frames of the
// signal with the piece's hold and loop rules applied, copied into a window of two planes. The reads then take the window as
// they take the planes, so the edge rules live here alone.
//
// The signal at frame k (k counts on from the positions, past the ends):
//   k < lo     lo (R13 = 0: held), or the loop periodically (R13 = R3); with the loop behind and hi - 1 held ahead (a
//              note's first block, in reverse) the frames count on from R4 one loop further on, as one read takes them
//   k >= hi    hi - 1 (R11 != lo: held), or the loop periodically (R11 = lo)
//
// _dk_sinc6_window (private entry: CALL, returns with RTS): R4 = first frame, R2 = frames (1 to DK_SINC6_WINDOW_FRAMES: 512 bytes of static data),
//   R12, R6 the piece [lo, hi); R11, R13, R3 as above; _dk_sinc6_base_l, _r = the byte addresses of frame 0 of the planes.
//   Returns I1, I3 = the addresses at which frame k of the signal would lie, so that the reads take them as planes.
// Clobbers R0-R2, R4, S0, I0, I4, I5, M4. Reads no frame outside [lo, hi). SIMD off on return. M5 = 0, M6 = 1.
// Instructions: about 30, and 2 a frame (4 a held one).

#ifndef DK_SAMPLE_SINC6_WINDOW_INC
#define DK_SAMPLE_SINC6_WINDOW_INC

#define DK_SINC6_WINDOW_FRAMES 256

#include "dsp/util/simd.inc"

.SECTION/PM seg_pmco;
_dk_sinc6_window:
    DM(_dk_sinc6_window_first) = R4;
    I4 = _dk_sinc6_window_l;
    I5 = _dk_sinc6_window_r;
    COMP(R4, R12);
    IF GE JUMP _dk_sinc6_window_ahead;
    R13 = PASS R13;
    IF NE JUMP _dk_sinc6_window_behind;
    // held behind: lo, up to the piece
    R0 = R12 - R4;
    R0 = MIN(R0, R2);
    R2 = R2 - R0;
    R4 = PASS R12;
    CALL _dk_sinc6_window_repeat;
    R4 = PASS R12;
    JUMP _dk_sinc6_window_ahead;
_dk_sinc6_window_behind:
    R4 = R4 + R13;                       // a whole loop further on
    COMP(R4, R12);
    IF LT JUMP _dk_sinc6_window_behind;
_dk_sinc6_window_ahead:
    // the first frame may lie at or past hi: take it back into the loop, or hold
    COMP(R4, R6);
    IF LT JUMP _dk_sinc6_window_run;
    COMP(R11, R12);
    IF NE JUMP _dk_sinc6_window_held;
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_window_held;    // a piece of one frame that does not loop
    R4 = R4 - R3;
    JUMP _dk_sinc6_window_ahead;
_dk_sinc6_window_held:
    R4 = PASS R11;
_dk_sinc6_window_run:
    R2 = PASS R2;
    IF LE JUMP _dk_sinc6_window_done;
    // up to the piece's end
    DM(_dk_sinc6_window_from) = R4;
    R0 = R6 - R4;
    R0 = MIN(R0, R2);
    R2 = R2 - R0;
    CALL _dk_sinc6_window_frames;
    R2 = PASS R2;
    IF LE JUMP _dk_sinc6_window_done;
    R4 = PASS R11;
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_window_tail;
    COMP(R11, R12);
    IF NE JUMP _dk_sinc6_window_tail;
    // a loop: the rest of the round from lo, then the window repeats itself one loop back
    R0 = DM(_dk_sinc6_window_from);
    R0 = R0 - R12;
    R0 = MIN(R0, R2);
    R0 = PASS R0;
    IF EQ JUMP _dk_sinc6_window_again;
    R2 = R2 - R0;
    CALL _dk_sinc6_window_frames;
    R2 = PASS R2;
    IF LE JUMP _dk_sinc6_window_done;
_dk_sinc6_window_again:
    R1 = R3 + R3;                        // one loop back, in bytes
    R0 = I4;
    R0 = R0 - R1;
    I0 = R0;
    R0 = I5;
    R0 = R0 - R1;
    I3 = R0;
    R0 = PASS R2;
    CALL _dk_sinc6_window_copy;
    JUMP _dk_sinc6_window_done;
_dk_sinc6_window_tail:
    R0 = PASS R2;
    CALL _dk_sinc6_window_repeat;
_dk_sinc6_window_done:
    R0 = DM(_dk_sinc6_window_first);
    R0 = R0 + R0;
    R1 = _dk_sinc6_window_l;
    R1 = R1 - R0;
    I1 = R1;
    R1 = _dk_sinc6_window_r;
    R1 = R1 - R0;
    I3 = R1;
    RTS;

// R0 frames of the planes from frame R4 on (_frames), or frame R4 R0 times (_repeat, which clobbers R4).
_dk_sinc6_window_frames:
    R0 = PASS R0;
    IF LE RTS;
    CALL _dk_sinc6_window_from_frame;
// R0 frames (at least 1) from I0, I3 to I4, I5. Under SIMD (dsp/util/simd.inc) one short-word load or store moves two
// neighbouring frames of a plane; an odd last frame goes alone, so no frame past the count is read.
_dk_sinc6_window_copy:
    R1 = 1;
    R1 = R0 AND R1;
    R0 = LSHIFT R0 BY -1;
    R0 = PASS R0;                        // a shift sets SZ, not the flag EQ reads
    IF EQ JUMP _dk_sinc6_window_odd;
    M4 = 2;
    DK_SIMD_ON;
    LCNTR = R0, DO _dk_sinc6_window_pairs_end UNTIL LCE;
        R0 = DM(I0, M4) (SWSE);
        DM(I4, M4) = R0 (SW);
        R0 = DM(I3, M4) (SWSE);
_dk_sinc6_window_pairs_end: DM(I5, M4) = R0 (SW);
    DK_SIMD_OFF;
    NOP;
_dk_sinc6_window_odd:
    R1 = PASS R1;
    IF EQ RTS;
    R0 = DM(I0, M6) (SWSE);
    DM(I4, M6) = R0 (SW);
    R0 = DM(I3, M6) (SWSE);
    DM(I5, M6) = R0 (SW);
    RTS;
_dk_sinc6_window_repeat:
    R0 = PASS R0;
    IF LE RTS;
    CALL _dk_sinc6_window_from_frame;
    R1 = DM(M5, I0) (SWSE);              // the one frame of each plane
    R4 = DM(M5, I3) (SWSE);
    LCNTR = R0, DO _dk_sinc6_window_repeat_end UNTIL LCE;
        DM(I4, M6) = R1 (SW);
_dk_sinc6_window_repeat_end: DM(I5, M6) = R4 (SW);
    RTS;
// I0, I3 = frame R4 of the planes. R1 clobbered.
_dk_sinc6_window_from_frame:
    R1 = DM(_dk_sinc6_base_l);
    R1 = R1 + R4;
    R1 = R1 + R4;                        // two bytes a frame
    I0 = R1;
    R1 = DM(_dk_sinc6_base_r);
    R1 = R1 + R4;
    R1 = R1 + R4;
    I3 = R1;
    RTS;

.SECTION/DM seg_dmda;
.VAR _dk_sinc6_window_l[DK_SINC6_WINDOW_FRAMES / 2];
.VAR _dk_sinc6_window_r[DK_SINC6_WINDOW_FRAMES / 2];
.VAR _dk_sinc6_base_l;
.VAR _dk_sinc6_base_r;
.VAR _dk_sinc6_window_first;
.VAR _dk_sinc6_window_from;

#endif
