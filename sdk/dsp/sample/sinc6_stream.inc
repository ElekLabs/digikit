// The first stage of the fine reader (sample/pcm16_stereo_fine.inc): 6-point reads of two PCM16 planes along a straight
// path of positions, into an interleaved [left, right] int32 buffer (int16 x Q15 = Q30).
//
// _dk_sinc6_stream (private entry: CALL, returns with RTS): R8 reads, at position, position + step, ...
//   R7, R9   position: whole frame and fraction (all 32 bits)
//   R10, R5  step: whole frames (signed) and fraction
//   R12, R6  the piece [lo, hi), frames
//   R3       0: a frame outside the piece is read as the nearest frame of the piece. Else the piece loops and R3 = hi - lo:
//            the frame after hi - 1 is lo, the frame before lo is hi - 1, and the position wraps (once per step).
//   R11      what a frame at or above hi is read as: hi - 1 (held), or lo where it has looped
//   R13      R3, or 0 to read the frames before lo as lo even in a loop (nothing has been played there yet)
//   I1, I3   the byte addresses of frame 0 of the planes
//   I2       the output, 2 R8 words
// Reads whose six-frame windows all lie inside the piece run without any test (35 instructions); the others test each
// frame (62; 68 in a note's first block of a loop). All give the same numbers, and no read is outside [lo, hi). A path that does not lie inside as a whole is
// taken 8 reads at a time, so that only the reads at a crossing pay for it. A loop of 8 frames or less crosses all the
// time and is read frame by frame as a whole.
// Returns R7, R9 advanced. Clobbers R0-R2, R4, R8, R14, R15, I0, I1, I3, I4, I5, M2, M4, MRF, MRB.

#include "dsp/sample/sinc6_table.inc"
#include "dsp/util/simd.inc"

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

.SECTION/PM seg_pmco;
_dk_sinc6_stream:
    R15 = _dk_sinc6_table;
    R14 = 6;                              // words of a row of the table
    CALL _dk_sinc6_inside;
    IF GE JUMP _dk_sinc6_fast;
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_parts;
    R0 = 8;
    COMP(R3, R0);
    IF LE JUMP _dk_sinc6_held;            // a tiny loop
_dk_sinc6_parts:
    DM(_dk_sinc6_left) = R8;
_dk_sinc6_part:
    R8 = DM(_dk_sinc6_left);
    R0 = 8;
    R1 = R8 - R0;
    DM(_dk_sinc6_left) = R1;              // 0 or less after the last part
    R8 = MIN(R8, R0);
    CALL _dk_sinc6_part_run;
    COMP(R7, R6);                         // the fast reads do not wrap the position; R3 = 0 without a loop
    IF GE R7 = R7 - R3;
    COMP(R7, R12);
    IF LT R7 = R7 + R3;
    R0 = DM(_dk_sinc6_left);
    R0 = PASS R0;
    IF GT JUMP _dk_sinc6_part;
    RTS;

// R8 reads, fast when they all lie inside.
_dk_sinc6_part_run:
    CALL _dk_sinc6_inside;
    IF LT JUMP _dk_sinc6_held;
    JUMP _dk_sinc6_fast;

// GE when every window of the next R8 reads lies inside the piece. Clobbers R0-R2, R4.
_dk_sinc6_inside:
    // The last position is R7 + (n - 1) step, at most one frame above this estimate of it.
    R0 = R8 - 1;
    R1 = R0 * R10 (SSI);
    R2 = R0 * R5 (UUF);
    R1 = R1 + R2;
    R1 = R1 + R7;
    R2 = MIN(R7, R1);
    R4 = R12 + 1;
    R4 = R4 + 1;
    COMP(R2, R4);
    IF LT RTS;
    R2 = MAX(R7, R1);
    R4 = 5;
    R4 = R6 - R4;                         // the last index is at most one more, its window ends 3 frames above it
    COMP(R4, R2);
    RTS;

_dk_sinc6_fast:
    // Every window inside: the pointers are made two frames early, so the frame index alone picks frame i-2.
    M4 = 2;
    DK_SIMD_ON;
    R0 = I1;
    R1 = 4;
    R0 = R0 - R1;
    I1 = R0;
    R0 = I3;
    R0 = R0 - R1;
    I3 = R0;
    LCNTR = R8, DO _dk_sinc6_stream_inside_end UNTIL LCE;
        R0 = LSHIFT R9 BY -24;            // phase
        R0 = R0 * R14 (UUI), I0 = R15;    // 6 words a row
        R9 = R9 + R5, M1 = R0;            // fraction step (sets the carry)
        R7 = R7 + R10 + CI, M2 = R7;
        MODIFY(I0, M1) (NW);              // the table may be a byte or a normal-word address
        I4 = MODIFY(I1, M2) (SW);
        I5 = MODIFY(I3, M2) (SW);
        DK_SINC6_SIX_PAIRS;
        DK_SINC6_STORE_PAIRS;
_dk_sinc6_stream_inside_end: DM(I2, M6) = R2;
    R0 = I1;                              // frame 0 again, for the next reads
    R1 = 4;
    R0 = R0 + R1;
    I1 = R0;
    R0 = I3;
    R0 = R0 + R1;
    DK_SIMD_OFF;
    I3 = R0;
    RTS;
_dk_sinc6_held:
    R3 = PASS R3;
    IF EQ JUMP _dk_sinc6_clamped;
    COMP(R13, R3);
    IF NE JUMP _dk_sinc6_mixed;           // a note's first block: held behind, looped ahead (or the other way)
    COMP(R11, R12);
    IF NE JUMP _dk_sinc6_mixed;
    LCNTR = R8, DO _dk_sinc6_stream_loop_end UNTIL LCE;
        R0 = LSHIFT R9 BY -24;
        R0 = R0 * R14 (UUI), I0 = R15;
        M2 = R0;
        R4 = R7 - 1;
        R4 = R4 - 1;                      // frame i-2
        COMP(R4, R12);
        IF LT R4 = R4 + R3;               // before the loop: from its end
        MODIFY(I0, M2) (NW);
        R8 = DM(I0, M6);
        DK_SINC6_WRAP_FRAME;
        MRB = R2 * R8 (SSI);
        MRF = R1 * R8 (SSI), R8 = DM(I0, M6);
        DK_SINC6_WRAP_TAP;
        DK_SINC6_WRAP_TAP;
        DK_SINC6_WRAP_TAP;
        DK_SINC6_WRAP_TAP;
        DK_SINC6_WRAP_TAP;
        R9 = R9 + R5;
        R7 = R7 + R10 + CI;
        COMP(R7, R6);
        IF GE R7 = R7 - R3;
        COMP(R7, R12);
        IF LT R7 = R7 + R3;
        DK_SINC6_STORE;
_dk_sinc6_stream_loop_end: DM(I2, M6) = R2;
    RTS;
_dk_sinc6_clamped:
    LCNTR = R8, DO _dk_sinc6_stream_clamp_end UNTIL LCE;
        R0 = LSHIFT R9 BY -24;
        R0 = R0 * R14 (UUI), I0 = R15;
        M2 = R0;
        R4 = R7 - 1;
        R4 = R4 - 1;
        MODIFY(I0, M2) (NW);
        R8 = DM(I0, M6);
        DK_SINC6_CLAMP_FRAME;
        MRB = R2 * R8 (SSI);
        MRF = R1 * R8 (SSI), R8 = DM(I0, M6);
        DK_SINC6_CLAMP_TAP;
        DK_SINC6_CLAMP_TAP;
        DK_SINC6_CLAMP_TAP;
        DK_SINC6_CLAMP_TAP;
        DK_SINC6_CLAMP_TAP;
        R9 = R9 + R5;
        R7 = R7 + R10 + CI;
        DK_SINC6_STORE;
_dk_sinc6_stream_clamp_end: DM(I2, M6) = R2;
    RTS;
_dk_sinc6_mixed:
    LCNTR = R8, DO _dk_sinc6_stream_held_end UNTIL LCE;
        R0 = LSHIFT R9 BY -24;            // phase
        R0 = R0 * R14 (UUI), I0 = R15;    // 6 words a row
        M2 = R0;
        R4 = R7 - 1;
        R4 = R4 - 1;                      // frame i-2
        COMP(R4, R12);
        IF LT R4 = R4 + R13;              // before the piece of a loop: from its end (R13 = 0: held at lo)
        MODIFY(I0, M2) (NW);
        R8 = DM(I0, M6);
        DK_SINC6_HELD_FRAME;
        MRB = R2 * R8 (SSI);
        MRF = R1 * R8 (SSI), R8 = DM(I0, M6);
        DK_SINC6_HELD_TAP;
        DK_SINC6_HELD_TAP;
        DK_SINC6_HELD_TAP;
        DK_SINC6_HELD_TAP;
        DK_SINC6_HELD_TAP;
        R9 = R9 + R5;
        R7 = R7 + R10 + CI;
        COMP(R7, R6);
        IF GE R7 = R7 - R3;               // R3 = 0 without a loop
        COMP(R7, R12);
        IF LT R7 = R7 + R3;
        DK_SINC6_STORE;
_dk_sinc6_stream_held_end: DM(I2, M6) = R2;
    RTS;

.SECTION/DM seg_dmda;
.VAR _dk_sinc6_left;
