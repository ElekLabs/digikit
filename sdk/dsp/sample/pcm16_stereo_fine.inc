// The fine reader for planar packed PCM16 stereo. FIRST KERNEL, FOR COST ONLY: the in-range block; no bounds, loop, end or done.
// Design, in ten lines:
//   1. gives: 32 float32 frames per plane, as _dk_sample_pcm16_stereo_linear: R4 = [base_l, base_r], R8 = [out_l, out_r], R12 = the cursor.
//   2. takes one word more: cursor word 6 = the base of the voice's history, 64 normal words (a ring of 32 per plane), zero = silent.
//   3. reads 6 frames i-2 .. i+3 with the weights of sinc6_table.inc at the phase frac(position) (256 phases), 64 times a block at rate/2.
//   4. halves with filter/halfband.inc (group delay 5.5 output frames). Sums are exact int32; one rounding to float per plane.
//   5. cursor: index and fraction advance by 32 x rate exactly, as in the linear reader (the half step is rate/2 in a 32-bit fraction).
//   6. equal bases (mono): one plane is read and filtered, then copied.
//   7. open: the delay. To sit on the linear reader's time the inputs must start 11 half steps ahead of the cursor.
//   8. open: neighbours outside [start, end) repeat the edge frame; a loop wraps them; reverse uses the same window.
//   9. open: the block is cut into the run whose six frames are all inside, and the edge frames that check each frame.
//  10. scratch (2 x 64 words) is static and shared by all voices: the reader is not re-entrant.
// Needs "dsp/contract/call.inc", DK_BLOCK, "dsp/filter/halfband.inc" before it, and MODE1.CBUFEN as halfband.inc does.

#include "dsp/sample/sinc6_table.inc"

.SECTION/PM seg_pmco;
.GLOBAL _dk_sample_pcm16_stereo_fine;

// R2 = byte address of frame -2 of the plane at normal-word base `W` (see Sample reads in pcm16_stereo.inc); R12 = start / 2.
#define DK_FINE_PLANE(W) \
    R1 = W + R12; \
    R1 = LSHIFT R1 BY -27; \
    R2 = LSHIFT W BY 2; \
    R0 = 2; \
    COMP(R1, R0); \
    IF EQ R2 = R2 + R13; \
    R0 = 4; \
    R2 = R2 - R0

// One tap of both planes: the two sample loads, then the two products with the weight in R8, the next weight loading beside the second.
#define DK_FINE_TAP \
    R1 = DM(I4, M6) (SWSE); \
    R2 = DM(I5, M6) (SWSE); \
    MRB = MRB + R2 * R8 (SSI); \
    MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6)

_dk_sample_pcm16_stereo_fine:
    DK_ENTER(21);
    DK_SAVE(2, R3);
    DK_SAVE(3, R5);
    DK_SAVE(4, R6);
    DK_SAVE(5, R7);
    DK_SAVE(6, R9);
    DK_SAVE(7, R10);
    DK_SAVE(8, R11);
    DK_SAVE(9, R13);
    DK_SAVE(10, R14);
    DK_SAVE(11, R15);
    R0 = I0;
    DK_SAVE(12, R0);
    R0 = I1;
    DK_SAVE(13, R0);
    R0 = I2;
    DK_SAVE(14, R0);
    R0 = I3;
    DK_SAVE(15, R0);
    R0 = I5;
    DK_SAVE(16, R0);
    R0 = M1;
    DK_SAVE(17, R0);
    R0 = M2;
    DK_SAVE(21, R0);
    DK_SAVE(18, R12);                     // the cursor
    I1 = R8;
    R6 = DM(0, I1);                       // left output
    R11 = DM(1, I1);                      // right output
    I1 = R4;
    R3 = DM(0, I1);                       // left plane
    R5 = DM(1, I1);                       // right plane
    I1 = R12;
    R12 = DM(0, I1);                      // start
    R7 = DM(2, I1);                       // index
    R9 = DM(3, I1);                       // fraction
    R14 = DM(4, I1);                      // rate
    R15 = DM(6, I1);                      // history base
    R12 = LSHIFT R12 BY -1;
    R13 = 0x40000000;
    DK_SAVE(19, R15);
    R15 = R3 - R5;                        // 0: mono
    DK_SAVE(20, R15);
    DK_FINE_PLANE(R3);
    I1 = R2;
    DK_FINE_PLANE(R5);
    I3 = R2;
    R9 = LSHIFT R9 BY 16;                 // fraction in all 32 bits
    R10 = ASHIFT R14 BY -17;              // half step, whole frames (signed)
    R5 = LSHIFT R14 BY 15;                // half step, fraction
    R15 = _dk_sinc6_table;
    R3 = -30;                             // int16 x Q15 to float
    I2 = _dk_fine_scratch;
    M1 = 63;                              // the right plane's scratch is 64 words after the left one's
    R0 = DM(-20, I6);
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_mono;
    LCNTR = 64, DO _dk_fine_stereo_end UNTIL LCE;
        R0 = FEXT R9 BY 24:8;             // phase
        R1 = LSHIFT R0 BY 1;
        R0 = R0 + R1, M4 = R7;            // 3 phase, frame index
        R0 = R0 + R0, I0 = R15;           // 6 words a row
        R9 = R9 + R5, M2 = R0;            // fraction step (sets the carry)
        R7 = R7 + R10 + CI;
        MODIFY(I0, M2) (NW);              // the table may be a byte or a normal-word address
        I4 = MODIFY(I1, M4) (SW);
        I5 = MODIFY(I3, M4) (SW);
        R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        R2 = DM(I5, M6) (SWSE);
        MRB = R2 * R8 (SSI);
        MRF = R1 * R8 (SSI), R8 = DM(I0, M6);
        DK_FINE_TAP;
        DK_FINE_TAP;
        DK_FINE_TAP;
        DK_FINE_TAP;
        R1 = DM(I4, M6) (SWSE);
        R2 = DM(I5, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI);
        MRB = MRB + R2 * R8 (SSI);
        R1 = MR0F;
        R2 = MR0B;
        F1 = FLOAT R1 BY R3;
        F2 = FLOAT R2 BY R3, DM(I2, M6) = F1;
_dk_fine_stereo_end: DM(M1, I2) = F2;
    JUMP _dk_fine_halve;
_dk_fine_mono:
    LCNTR = 64, DO _dk_fine_mono_end UNTIL LCE;
        R0 = FEXT R9 BY 24:8;
        R1 = LSHIFT R0 BY 1;
        R0 = R0 + R1, M4 = R7;
        R0 = R0 + R0, I0 = R15;
        R9 = R9 + R5, M2 = R0;
        R7 = R7 + R10 + CI;
        MODIFY(I0, M2) (NW);
        I4 = MODIFY(I1, M4) (SW);
        R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = R1 * R8 (SSI), R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI), R8 = DM(I0, M6);
        R1 = DM(I4, M6) (SWSE);
        MRF = MRF + R1 * R8 (SSI);
        R1 = MR0F;
        F1 = FLOAT R1 BY R3;
_dk_fine_mono_end: DM(I2, M6) = F1;
_dk_fine_halve:
    I1 = DM(-18, I6);                     // the cursor
    R9 = LSHIFT R9 BY -16;
    NOP; NOP;
    DM(2, I1) = R7;
    DM(3, I1) = R9;
    I1 = _dk_fine_halfband_state;
    R0 = DM(-19, I6);                     // history base
    NOP; NOP; NOP;
    DM(0, I1) = R0;
    R0 = 0;
    DM(1, I1) = R0;                       // offset 0 every block: 64 inputs are two turns of the ring
    R4 = _dk_fine_scratch;
    R8 = PASS R6;
    R12 = _dk_fine_halfband_state;
    DK_CALL(_dk_halfband_down, _dk_fine_left_done);
    R0 = DM(-20, I6);
    R0 = PASS R0;
    IF EQ JUMP _dk_fine_copy;
    I1 = _dk_fine_halfband_state;
    R0 = DM(-19, I6);
    R1 = 32;
    R0 = R0 + R1;                         // the right plane's ring
    NOP; NOP;
    DM(0, I1) = R0;
    I4 = _dk_fine_scratch;
    M4 = 64;
    NOP; NOP; NOP;
    MODIFY(I4, M4) (NW);
    R4 = I4;
    R8 = PASS R11;
    R12 = _dk_fine_halfband_state;
    DK_CALL(_dk_halfband_down, _dk_fine_right_done);
    JUMP _dk_fine_exit;
_dk_fine_copy:
    I0 = R6;
    I2 = R11;
    NOP; NOP; NOP;
    LCNTR = DK_BLOCK, DO _dk_fine_copy_end UNTIL LCE;
        R0 = DM(I0, M6);
_dk_fine_copy_end: DM(I2, M6) = R0;
_dk_fine_exit:
    DK_RETADDR;
    DK_RESTORE(R0, 12);
    I0 = R0;
    DK_RESTORE(R0, 13);
    I1 = R0;
    DK_RESTORE(R0, 14);
    I2 = R0;
    DK_RESTORE(R0, 15);
    I3 = R0;
    DK_RESTORE(R0, 16);
    I5 = R0;
    DK_RESTORE(R0, 17);
    M1 = R0;
    DK_RESTORE(R0, 21);
    M2 = R0;
    DK_RESTORE(R3, 2);
    DK_RESTORE(R5, 3);
    DK_RESTORE(R6, 4);
    DK_RESTORE(R7, 5);
    DK_RESTORE(R9, 6);
    DK_RESTORE(R10, 7);
    DK_RESTORE(R11, 8);
    DK_RESTORE(R13, 9);
    DK_RESTORE(R14, 10);
    DK_LEAVE(R15, 11);

.SECTION/DM seg_dmda;
.VAR _dk_fine_scratch[128];
.VAR _dk_fine_halfband_state[2];
