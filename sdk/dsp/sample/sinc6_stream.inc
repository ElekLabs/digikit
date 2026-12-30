// The first stage of the fine reader (sample/pcm16_stereo_fine.inc): 6-point reads of two PCM16 planes along a straight
// path of positions, into an interleaved [left, right] int32 buffer (int16 x Q15 = Q30).
//
// _dk_sinc6_stream (private entry: CALL, returns with RTS): R8 reads, at position, position + step, ...
//   R7, R9   position: whole frame and fraction (all 32 bits)
//   R10, R5  step: whole frames (signed) and fraction
//   R12, R6  the piece [lo, hi), frames
//   R3       0: a frame outside the piece is read as the nearest frame of the piece. Else the piece loops and R3 = hi - lo:
//            the frame after hi - 1 is lo, the frame before lo is hi - 1, and the position wraps.
//   R11      what a frame at or above hi is read as: hi - 1 (held), or lo where it has looped
//   R13      R3, or 0 to read the frames before lo as lo even in a loop (nothing has been played there yet)
//   I1, I3   the byte addresses of frame 0 of the planes
//   I2       the output, 2 R8 words and one word of room behind them (written, never to be read)
// R7, R9 and R10 are left changed.
// One loop reads (25 instructions a read), from the planes or from a window (sample/sinc6_window.inc):
//   planes   all windows of the reads lie inside the piece
//   window   they do not: the frames of the run, with the edge rules applied, are copied out once
//   loop     a loop of DK_SINC6_WINDOW_FRAMES - 5 frames or less that the run goes round: the loop is copied out once and
//            the position wraps after each read (29 instructions a read; 34 in a note's first block in reverse)
// A run too long for the window is halved until a part fits. All give the same numbers, and no frame outside [lo, hi) is
// read. In a note's first block of a loop the two ends differ (held behind, looped ahead), so there a window from the
// frames of a run serves only a part that does not go round.
// SIMD on inside, off on return (dsp/util/simd.inc); the caller keeps the S registers.
// Clobbers R0-R2, R4, R7-R10, R14, R15, S0-S4, S7-S9, I0, I1, I3, I4, I5, M1, M2, M4, MRF, MRB, MSF, MSB. M5 = 0, M6 = 1.

#include "dsp/sample/sinc6_table.inc"
#include "dsp/util/simd.inc"
#include "dsp/sample/sinc6_window.inc"

// R4 = the frame of this tap, not yet held inside the piece; R11 = what follows hi - 1.
#define DK_SINC6_HELD_FRAME \
    COMP(R4, R6); \
    IF GE R4 = PASS R11; \
    R0 = MAX(R4, R12); \
    R4 = R4 + 1, M4 = R0; \
    R1 = DM(M4, I1) (SWSE); \
    R2 = DM(M4, I3) (SWSE)

// The two common cases of a held frame, one instruction shorter each. In a piece that does not loop: hi - 1 and lo hold.
#define DK_SINC6_CLAMP_FRAME \
    R0 = MAX(R4, R12); \
    R0 = MIN(R0, R11); \
    R4 = R4 + 1, M4 = R0; \
    R1 = DM(M4, I1) (SWSE); \
    R2 = DM(M4, I3) (SWSE)

// In a loop that has been played into: the frame was taken back into the loop before the first tap, so it only wraps at hi.
#define DK_SINC6_WRAP_FRAME \
    COMP(R4, R6); \
    IF GE R4 = PASS R11; \
    R4 = R4 + 1, M4 = R4; \
    R1 = DM(M4, I1) (SWSE); \
    R2 = DM(M4, I3) (SWSE)

#define DK_SINC6_PRODUCTS \
    MRB = MRB + R2 * R8 (SSI); \
    MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6)

#define DK_SINC6_CLAMP_TAP \
    DK_SINC6_CLAMP_FRAME; \
    DK_SINC6_PRODUCTS

#define DK_SINC6_WRAP_TAP \
    DK_SINC6_WRAP_FRAME; \
    DK_SINC6_PRODUCTS

#define DK_SINC6_HELD_TAP \
    DK_SINC6_HELD_FRAME; \
    MRB = MRB + R2 * R8 (SSI); \
    MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6)

// Under SIMD (dsp/util/simd.inc) one load brings two neighbouring frames of a plane and one two weights of a row: PEx takes
// frames i-2, i, i+2 and PEy frames i-1, i+1, i+3, into MRF and MSF for the left plane, MRB and MSB for the right.
// I4, I5 on frame i-2, I0 on the row, M4 = 2 (two frames; two words).
#define DK_SINC6_PAIR_LOADS \
    R1 = DM(I4, M4) (SWSE); \
    R2 = DM(I5, M4) (SWSE)

#define DK_SINC6_SIX_PAIRS \
    R8 = DM(I0, M4); \
    DK_SINC6_PAIR_LOADS; \
    MRF = R1 * R8 (SSI); \
    MRB = R2 * R8 (SSI), R8 = DM(I0, M4); \
    DK_SINC6_PAIR_LOADS; \
    MRF = MRF + R1 * R8 (SSI); \
    MRB = MRB + R2 * R8 (SSI), R8 = DM(I0, M4); \
    DK_SINC6_PAIR_LOADS; \
    MRF = MRF + R1 * R8 (SSI); \
    MRB = MRB + R2 * R8 (SSI)

// The two elements' sums of a read added in both, then stored: the left sum to the word of the read and to the one behind
// it, which the right sum then takes, so one word behind the last read is written too.
#define DK_SINC6_STORE_PAIRS \
    R1 = MR0F; \
    R2 = MR0B, R0 = S1; \
    R1 = R1 + R0, R4 = S2; \
    R2 = R2 + R4, DM(I2, M6) = R1

#define DK_SINC6_STORE \
    R1 = MR0F; \
    R2 = MR0B, DM(I2, M6) = R1

// The wrap of a position into a loop after a read, for the reads that go round a window of the loop.
#define DK_SINC6_AROUND \
    COMP(R7, R6); \
    IF GE R7 = R7 - R3; \
    COMP(R7, R12); \
    IF LT R7 = R7 + R3;
#define DK_SINC6_STRAIGHT
// A loop with the frames at and past hi held, not looped (a note's first block in reverse): a read within two frames of lo
// takes its frames a loop further on, as if it had started there. R2 = the frame the read takes.
#define DK_SINC6_FROM_AHEAD \
    R2 = PASS R7; \
    R1 = R7 - R12; \
    R1 = R1 - 1; \
    R1 = R1 - 1; \
    IF LT R2 = R7 + R3;

// R8 reads from the planes at I1, I3 (frame 0), with I0 = the table, under R14 = 6. BEFORE and FROM: DK_SINC6_STRAIGHT and
// R7, or DK_SINC6_FROM_AHEAD and R2. AROUND: DK_SINC6_AROUND or DK_SINC6_STRAIGHT.
// The pointers are made two frames early, so the frame index alone picks frame i-2; they stay so.
#define DK_SINC6_READS(END_LABEL, BEFORE, FROM, AROUND) \
    M4 = 2; \
    DK_SIMD_ON; \
    R0 = I1; \
    R1 = 4; \
    R0 = R0 - R1; \
    I1 = R0; \
    R0 = I3; \
    R0 = R0 - R1; \
    I3 = R0; \
    LCNTR = R8, DO END_LABEL UNTIL LCE; \
        R0 = LSHIFT R9 BY -24; \
        R0 = R0 * R14 (UUI), I0 = R15; \
        BEFORE \
        R9 = R9 + R5, M1 = R0; \
        R7 = R7 + R10 + CI, M2 = FROM; \
        AROUND \
        MODIFY(I0, M1) (NW); \
        I4 = MODIFY(I1, M2) (SW); \
        I5 = MODIFY(I3, M2) (SW); \
        DK_SINC6_SIX_PAIRS; \
        DK_SINC6_STORE_PAIRS; \
END_LABEL: DM(I2, M6) = R2; \
    DK_SIMD_OFF; \
    RTS

.SECTION/PM seg_pmco;
_dk_sinc6_stream:
    R15 = _dk_sinc6_table;
    R14 = 6;                              // words of a row of the table
    R0 = I1;
    DM(_dk_sinc6_base_l) = R0;
    R0 = I3;
    DM(_dk_sinc6_base_r) = R0;
    DM(_dk_sinc6_left) = R8;
    JUMP _dk_sinc6_try;
_dk_sinc6_part:
    // twice the last part, so that a run that was cut is not cut again from the top
    R0 = DM(_dk_sinc6_left);
    R0 = PASS R0;
    IF LE RTS;
    R8 = DM(_dk_sinc6_size);
    R8 = R8 + R8;
    R8 = MIN(R8, R0);
_dk_sinc6_try:
    // The frames of the next R8 reads: R4 = the first, R2 = how many. The last position is R7 + (n - 1) step, at most one
    // frame above this estimate of it.
    R0 = R8 - 1;
    R1 = R0 * R10 (SSI);
    R2 = R0 * R5 (UUF);
    R1 = R1 + R2;
    R1 = R1 + R7;
    R4 = MIN(R7, R1);
    R4 = R4 - 1;
    R4 = R4 - 1;                          // two below the lowest position
    R2 = MAX(R7, R1);
    R2 = R2 - R4;
    R0 = 5;
    R2 = R2 + R0;                         // to three above the highest
    COMP(R4, R12);
    IF LT JUMP _dk_sinc6_outside;
    R0 = R4 + R2;
    COMP(R0, R6);
    IF GT JUMP _dk_sinc6_outside;
    CALL _dk_sinc6_part_taken;
    CALL _dk_sinc6_reads;
    CALL _dk_sinc6_planes;
    JUMP _dk_sinc6_wrap;
_dk_sinc6_outside:
    // A piece that does not loop, with this run and all behind it past one end: every frame they take is that end's, so
    // the positions can stand still there (only the fraction goes on, and picks the weights) and one window serves them.
    R3 = PASS R3;
    IF NE JUMP _dk_sinc6_fit;
    R10 = PASS R10;
    IF LT JUMP _dk_sinc6_falling;
    COMP(R4, R6);
    IF LT JUMP _dk_sinc6_fit;
    R7 = R6 + 1;
    R7 = R7 + 1;
    JUMP _dk_sinc6_still;
_dk_sinc6_falling:
    R0 = R4 + R2;
    COMP(R0, R12);
    IF GT JUMP _dk_sinc6_fit;
    R0 = 72;                              // below the piece by more than the fraction can carry it up, and a window
    R7 = R12 - R0;
_dk_sinc6_still:
    R10 = 0;
    R8 = DM(_dk_sinc6_left);
    R4 = R7 - 1;
    R4 = R4 - 1;
    R0 = 6;
    R2 = R8 + R0;                         // at most 70 frames
    JUMP _dk_sinc6_window_part;
_dk_sinc6_fit:
    R0 = DK_SINC6_WINDOW_FRAMES;
    COMP(R2, R0);
    IF GT JUMP _dk_sinc6_long;
    // A window stands for frames counted on past the ends, so it serves reads that wrap too, but for a loop whose two
    // ends differ (held on one side): there the part may not go round.
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_window_part;
    COMP(R13, R3);
    IF NE JUMP _dk_sinc6_one_sided;
    COMP(R11, R12);
    IF EQ JUMP _dk_sinc6_window_part;
_dk_sinc6_one_sided:
    R0 = 1;
    COMP(R8, R0);
    IF EQ JUMP _dk_sinc6_window_part;     // one read is where the position says
    // and no window that starts below lo when the loop lies behind: each such read counts from its own first frame
    R0 = R4;
    R1 = 2;
    R13 = PASS R13;
    IF EQ R0 = R4 + R1;                   // held behind: the lowest position in the piece is enough
    COMP(R0, R12);
    IF LT JUMP _dk_sinc6_long;
    R0 = R4 + R2;
    R1 = 4;
    R0 = R0 - R1;
    COMP(R0, R6);
    IF GE JUMP _dk_sinc6_long;
_dk_sinc6_window_part:
    CALL _dk_sinc6_part_taken;
    CALL _dk_sinc6_window;
    CALL _dk_sinc6_reads;
    CALL _dk_sinc6_planes;
_dk_sinc6_wrap:
    // back into the loop (more than one round for a run from a window)
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_part;
_dk_sinc6_wrap_down:
    COMP(R7, R6);
    IF LT JUMP _dk_sinc6_wrap_up;
    R7 = R7 - R3;
    JUMP _dk_sinc6_wrap_down;
_dk_sinc6_wrap_up:
    COMP(R7, R12);
    IF GE JUMP _dk_sinc6_part;
    R7 = R7 + R3;
    JUMP _dk_sinc6_wrap_up;
_dk_sinc6_long:
    // A short loop that the run goes round: its frames once, and all the reads left go round them, the position wrapping
    // after each. With the frames below lo held (R13 = 0) the window holds them too, and a wrapped position takes them as a
    // read of its own would. With the frames past hi held (a note's first block in reverse) the window starts at lo and the
    // reads near lo take their frames a loop further on.
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_halve;
    R0 = 5;
    R2 = R3 + R0;
    R0 = DK_SINC6_WINDOW_FRAMES;
    COMP(R2, R0);
    IF GT JUMP _dk_sinc6_halve;
    R8 = DM(_dk_sinc6_left);
    R4 = R12 - 1;
    R4 = R4 - 1;
    COMP(R11, R12);
    IF NE JUMP _dk_sinc6_held_ahead;
    CALL _dk_sinc6_window;
    CALL _dk_sinc6_around;
    CALL _dk_sinc6_planes;
    RTS;
_dk_sinc6_held_ahead:
    R4 = PASS R12;
    CALL _dk_sinc6_window;
    CALL _dk_sinc6_ahead;
    CALL _dk_sinc6_planes;
    RTS;
_dk_sinc6_halve:
    R8 = LSHIFT R8 BY -1;
    JUMP _dk_sinc6_try;

// The next R8 reads leave the count of reads left.
_dk_sinc6_part_taken:
    DM(_dk_sinc6_size) = R8;              // the reads take R8 for the weights
    R0 = DM(_dk_sinc6_left);
    R0 = R0 - R8;
    DM(_dk_sinc6_left) = R0;
    RTS;

// I1, I3 back on frame 0 of the planes: the reads leave them two frames early.
_dk_sinc6_planes:
    I1 = DM(_dk_sinc6_base_l);
    I3 = DM(_dk_sinc6_base_r);
    RTS;

_dk_sinc6_reads:
    DK_SINC6_READS(_dk_sinc6_reads_end, DK_SINC6_STRAIGHT, R7, DK_SINC6_STRAIGHT);
_dk_sinc6_around:
    DK_SINC6_READS(_dk_sinc6_around_end, DK_SINC6_STRAIGHT, R7, DK_SINC6_AROUND);
_dk_sinc6_ahead:
    DK_SINC6_READS(_dk_sinc6_ahead_end, DK_SINC6_FROM_AHEAD, R2, DK_SINC6_AROUND);

.SECTION/DM seg_dmda;
.VAR _dk_sinc6_left;
.VAR _dk_sinc6_size;
