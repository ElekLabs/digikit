// alexdorfler/freesample: a groovebox sampler voice. It plays an entry of the module's sample pool in stereo with a start point, four play
// modes and a tune, then GRIT colours it like an early sampler. The pool, the admission and epoch checks and the stereo reader are those of
// digikit/shot (modules/machine/digikit/shot/src/voice/dsp/shot.s, same licence): see that file for the pool protocol. What differs:
//   - no END: a sample plays from START to its end (FWD), from its end down to START (REV), or loops START .. end (the .L modes);
//   - GRIT after the level ramp (see the block after the gain call);
//   - the words are those of src/freesample.h: SMP, TUNE, START, PLAY, GRIT.
// R4 = the state, R8 = the dk_voice_in, R12 = the parameter words. TUNE 64 (0x4000) plays the note unchanged, each unit is 3/8 semitone;
// MIDI note 60 plays the sample at its own speed.
//
// State per voice (22 words, all cleared at note-on): 0 .. 5 the cursor of the kernel (start, end, index, fraction, rate, done), 6 the epoch,
// 7 base_l, 8 base_r, 9 and 10 the gain pair, 11 the source rate in Hz, 12 the pool index, 13 the play mode, 14 the adapter's return address,
// 15 the frame count, 16 out, 17 out_r, 18 the GRIT hold phase, 19 and 20 the held left and right values, 21 the parameter words' address.

#include "dk_machine.inc"
#include "dsp/contract/call.inc"
#include "dsp/dynamics/gain_ramp.inc"
#include "dsp/sample/float.inc"
#include "dsp/sample/pcm16.inc"
#include "dsp/sample/pcm16_stereo.inc"
#include "dsp/sample/bank.inc"
#include "dsp/sample/pool.inc"
#include "dsp/util/recip.inc"
#include "freesample.h"

// Voice state word indices (DM(n, I3) with I3 = the state), as in the layout comment above.
#define FSMP_ST_START 0
#define FSMP_ST_END 1
#define FSMP_ST_INDEX 2
#define FSMP_ST_FRAC 3
#define FSMP_ST_RATE 4
#define FSMP_ST_DONE 5
#define FSMP_ST_EPOCH 6
#define FSMP_ST_BASE_L 7
#define FSMP_ST_BASE_R 8
#define FSMP_ST_GAIN_START 9
#define FSMP_ST_GAIN_STEP 10
#define FSMP_ST_RATE_HZ 11
#define FSMP_ST_POOL 12
#define FSMP_ST_MODE 13
#define FSMP_ST_RET 14
#define FSMP_ST_FRAMES 15
#define FSMP_ST_OUT_L 16
#define FSMP_ST_OUT_R 17
#define FSMP_ST_PHASE 18
#define FSMP_ST_HOLD_L 19
#define FSMP_ST_HOLD_R 20
#define FSMP_ST_PARAMS 21
#define FSMP_ST_WORDS 22
// Byte offsets of the state words that the kernels take as pointers (4 bytes for each word).
#define FSMP_ST_BASE_L_BYTES 28
#define FSMP_ST_GAIN_START_BYTES 36
#define FSMP_ST_OUT_L_BYTES 64
#define FSMP_ST_BYTES 88

// Start and end frame, frames in R0: R2 = the START frame (0 .. frames), R3 = the end, always the last frame boundary.
// Clobbers R1, R9, F2, F11. The mapping is frames * word / 32512 (0x38010204 = 1 / 32512).
#define FSMP_START_END_FRAMES \
    R9 = DM(FSMP_P_START, I4); \
    F11 = FLOAT R0; \
    R1 = 0x38010204; \
    F2 = FLOAT R9; \
    F2 = F2 * F11; \
    F2 = F2 * F1; \
    R2 = FIX F2; \
    R2 = MIN(R2, R0); \
    R3 = PASS R0

// I5 = the record and I1 = the control set of the track in R0 (normal-word addresses); the DAG registers are ready 3 instructions later.
// Clobbers R1, R2.
#define FSMP_TRACK_PTRS \
    R1 = _freesample_sample_rec; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 3; \
    R1 = R1 + R2; \
    I5 = R1; \
    R1 = _freesample_sample_ctl; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 2; \
    R1 = R1 + R2; \
    I1 = R1

.SECTION/PM seg_pmco;
.GLOBAL _freesample_render;
.GLOBAL _freesample_note_on;
.EXTERN _dv_exp2;

_freesample_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = I13;
    DM(FSMP_ST_RET, I3) = R0;
    DM(FSMP_ST_PARAMS, I3) = R12;         // the parameter words, for GRIT after the kernel calls             // the adapter's return address (the kernel call may use I12; I13 is kept here in any case)
    // the cursor rate: srcrate / 48000 * 2^x, x = ((pitch / 256 - 60) + (PITCH - 0x4000) * 3 / 2048) / 12 in 2^-8 .. 2^8
    R0 = DM(DK_IN_W_PITCH, I2);
    F10 = FLOAT R0;
    R1 = 0x3b800000;                      // 1 / 256
    F10 = F10 * F1;
    R1 = 0x42700000;                      // 60.0
    F10 = F10 - F1;
    R0 = DM(FSMP_P_TUNE, I4);            // PITCH
    R1 = 0x4000;
    R0 = R0 - R1;
    F0 = FLOAT R0;
    R1 = 0x3ac00000;                      // 3 / 2048
    F0 = F0 * F1;
    F10 = F10 + F0;
    R1 = 0x3daaaaab;                      // 1 / 12
    F10 = F10 * F1;
    R1 = 0x41000000;                      // 8.0
    F10 = MIN(F10, F1);
    R1 = 0xc1000000;                      // -8.0
    F10 = MAX(F10, F1);
    F0 = PASS F10;
    CALL _dv_exp2;
    R1 = DM(FSMP_ST_RATE_HZ, I3);         // the source rate in Hz
    F1 = FLOAT R1;
    F0 = F0 * F1;
    R1 = 0x3faec33e;                      // 65536 / 48000
    F0 = F0 * F1;
    R1 = 0x4a800000;                      // 64.0 frames per sample in Q16.16
    F0 = MIN(F0, F1);
    R1 = 0x3f800000;                      // 1.0 (1 / 65536 frames per sample)
    F0 = MAX(F0, F1);
    R0 = FIX F0;
    R3 = DM(FSMP_P_PLAY, I4);             // PLAY, read every block: a change of direction flips at the current cursor
    R3 = LSHIFT R3 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD
    R9 = 3;
    R3 = MIN(R3, R9);
    DM(FSMP_ST_MODE, I3) = R3;
    R1 = 0;
    R2 = 1;
    COMP(R3, R2);
    IF LE R1 = PASS R2;                   // reverse for the modes 0 and 1
    R1 = PASS R1;
    IF NE R0 = -R0;
    DM(FSMP_ST_RATE, I3) = R0;
    R0 = DM(FSMP_ST_POOL, I3);            // the pool index latched at note-on (SMP clamped to 15, then the fallback to a published entry)
    FSMP_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _freesample_render_denied, _freesample_render_fault);
    DK_SAMPLE_POOL_CHECK_EPOCH(I5, I3, FSMP_ST_EPOCH, R0, R1, _freesample_render_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    // The kernel range from the live START, END and PLAY, as the stock one-shot does every block: FWD [0, END), REV [START, END).
    // The cursor stays. A cursor outside the range, or an empty range, renders this block over the whole sample and forces the end of the voice
    // after it (R9 = 1, kept by the kernel), so the end ramp fades the block. A voice that is already done keeps its range.
    // Looping modes (REV.L = 1, FWD.L = 2): the region is [START, END) in both directions, the kernel wraps the cursor (bit 1 of state word 5 is
    // the loop option of the kernel, set for every block) and the voice does not end by itself. A cursor outside the region (START or END moved)
    // goes into it: START forward, END - 1 in reverse. An empty region ends the voice as above.
    R9 = 0;
    R5 = DM(FSMP_ST_DONE, I3);
    R5 = PASS R5;
    IF NE JUMP _freesample_render_ranged;
    R0 = DM(FSMP_ST_FRAMES, I3);          // frames
    FSMP_START_END_FRAMES;                // R2 = start frame, R3 = end frame
    R9 = 0;                               // the force flag (R9 held the START word above)
    R1 = DM(FSMP_ST_MODE, I3);            // the play mode
    R10 = 3;
    COMP(R1, R10);
    IF EQ R2 = PASS R9;                   // FWD: the range starts at frame 0 (R9 = 0)
    R4 = DM(FSMP_ST_INDEX, I3);           // the cursor index
    R10 = 1;
    R11 = 2;
    COMP(R1, R10);
    IF EQ JUMP _freesample_render_looped;
    COMP(R1, R11);
    IF EQ JUMP _freesample_render_looped;
    COMP(R4, R2);
    IF LT JUMP _freesample_render_whole;
    COMP(R4, R3);
    IF LT JUMP _freesample_render_range_set;
_freesample_render_whole:
    R2 = 0;
    R3 = PASS R0;
    R9 = 1;
    JUMP _freesample_render_range_set;
_freesample_render_looped:
    COMP(R2, R3);
    IF GE JUMP _freesample_render_whole;        // empty region: the voice ends
    COMP(R4, R2);
    IF LT JUMP _freesample_render_into;
    COMP(R4, R3);
    IF LT JUMP _freesample_render_range_set;
_freesample_render_into:
    R4 = PASS R2;                         // forward: START
    COMP(R1, R10);
    IF EQ R4 = R3 - 1;                    // reverse: END - 1
    DM(FSMP_ST_INDEX, I3) = R4;
_freesample_render_range_set:
    DM(FSMP_ST_START, I3) = R2;
    DM(FSMP_ST_END, I3) = R3;
_freesample_render_ranged:
    // The loop option of the kernel: bit 1 of the done word, for the modes 1 and 2 (the kernel writes the word back without it).
    R0 = DM(FSMP_ST_MODE, I3);
    R1 = 1;
    R2 = 2;
    R4 = 0;
    COMP(R0, R1);
    IF EQ R4 = PASS R2;
    COMP(R0, R2);
    IF EQ R4 = PASS R2;
    R9 = PASS R9;
    IF NE R4 = R4 XOR R4;                 // a forced end block does not loop
    R1 = DM(FSMP_ST_DONE, I3);
    R1 = R1 OR R4;
    DM(FSMP_ST_DONE, I3) = R1;
    // One stereo read: R4 = the plane bases [base_l, base_r] (state words 7, 8), R8 = the output pointers [out, out_r] (state words 16, 17),
    // R12 = the cursor (state words 0 .. 5). The pointers are byte addresses of the state, which is how the adapters enter (finding 111).
    R0 = DM(DK_IN_W_OUT, I2);
    DM(FSMP_ST_OUT_L, I3) = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    DM(FSMP_ST_OUT_R, I3) = R0;
    MODIFY(I7, -1) (NW);                  // the adapter's frame ends at I7: one word for DK_CALL's second store
    R12 = I3;                             // the cursor
    R0 = FSMP_ST_BASE_L_BYTES;            // word 7 is 28 bytes on
    R4 = R12 + R0;
    R0 = FSMP_ST_OUT_L_BYTES;             // word 16 is 64 bytes on
    R8 = R12 + R0;
    R5 = DM(FSMP_ST_DONE, I3);                      // done before the block (R5 is kept by the kernel and the bank macros)
    R0 = 1;
    R5 = R5 AND R0;                       // without the loop bit
    DK_CALL(_dk_sample_pcm16_stereo_linear, _freesample_after_stereo);
    MODIFY(I7, 1) (NW);
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _freesample_render_release_fault, _freesample_render_released);
_freesample_render_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_freesample_render_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    // Level and end ramp (dsp/dynamics/gain_ramp.inc). Every block gets the gain of the stock one-shot, DK_SAMPLE_STOCK_GAIN (0.4045, the DC gain of the
    // stock interpolator). In the block where the voice becomes done, the gain also falls by G / 31 per sample, as the stock end ramp does
    // (finding 06, stock sample reader), so the sample does not end with a click: one block long, later blocks are silent.
    // The pair [start, step] is state words 9, 10. A voice that was already done before the block is silent: nothing to shape.
    R9 = PASS R9;
    IF EQ JUMP _freesample_render_unforced;
    R0 = 1;
    DM(FSMP_ST_DONE, I3) = R0;            // the cursor left the live range: this block is the last
_freesample_render_unforced:
    R5 = PASS R5;
    IF NE JUMP _freesample_render_faded;        // done before this block
    R1 = DM(FSMP_ST_DONE, I3);            // done now
    R2 = 0x3c55c8e7;                      // G / 31 = 0.4045 / 31 = 0.013048387 (float32)
    R0 = 0;                               // step 0: a constant gain
    R1 = PASS R1;
    IF NE R0 = PASS R2;                   // the ending block: the end ramp
    R1 = DK_SAMPLE_STOCK_GAIN;
    DM(FSMP_ST_GAIN_START, I3) = R1;
    DM(FSMP_ST_GAIN_STEP, I3) = R0;
    R4 = DM(DK_IN_W_OUT, I2);
    R8 = DM(DK_IN_W_OUT_R, I2);
    R12 = I3;
    R0 = FSMP_ST_GAIN_START_BYTES;        // word 9 is 36 bytes on
    R12 = R12 + R0;
    MODIFY(I7, -1) (NW);                  // one word for DK_CALL's second store, as above
    DK_CALL(_dk_gain_ramp_stereo, _freesample_after_gain);
    MODIFY(I7, 1) (NW);
    // GRIT, the colour of an early sampler, on both outputs after the level: a sample-and-hold at 48 kHz * 2^(-4 g) (down to 3 kHz), a
    // quantiser of 2^(10 g - 15) steps (16 bits down to about 6) and a soft drive s / (1 + |s|) with s = (1 + 3 g) x, scaled so that a
    // peak of 0.4 keeps its level. g = GRIT / 127; GRIT 0 leaves the block as the reader made it. The hold runs across blocks (state 18 .. 20).
    R0 = DM(FSMP_ST_PARAMS, I3);
    I4 = R0;
    NOP; NOP; NOP;
    R0 = DM(FSMP_P_GRIT, I4);
    R0 = PASS R0;
    IF LE JUMP _freesample_render_faded;
    F0 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F5 = F0 * F1;
    R1 = 0x3f800000;
    F5 = MIN(F5, F1);                     // g, 0 .. 1
    R1 = 0xc0800000;                      // -4.0
    F0 = F5 * F1;
    CALL _dv_exp2;
    F8 = PASS F0;                         // the hold rate, 1 .. 1/16
    R1 = 0x41200000;                      // 10.0
    F0 = F5 * F1;
    R1 = 0x41700000;                      // 15.0
    F0 = F0 - F1;
    CALL _dv_exp2;
    F9 = PASS F0;                         // the step q
    R1 = 0x41200000;
    F0 = F5 * F1;
    R1 = 0x41700000;
    F0 = F1 - F0;
    CALL _dv_exp2;
    F10 = PASS F0;                        // 1 / q
    R1 = 0x40400000;                      // 3.0
    F11 = F5 * F1;
    R13 = 0x3f800000;                     // 1.0
    F11 = F11 + F13;                      // the drive d
    R14 = 0x40000000;                     // 2.0 for the reciprocal
    R1 = 0x3ecccccd;                      // 0.4
    F0 = F11 * F1;
    F0 = F0 + F13;
    DK_DIV(F12, F0, F11, F14, F1, F2);    // k = (1 + 0.4 d) / d
    R15 = DM(FSMP_ST_PHASE, I3);
    R6 = DM(FSMP_ST_HOLD_L, I3);
    R7 = DM(FSMP_ST_HOLD_R, I3);
    R0 = DM(FSMP_ST_OUT_L, I3);
    I0 = R0;
    R0 = DM(FSMP_ST_OUT_R, I3);
    I4 = R0;
    NOP; NOP; NOP;
    LCNTR = DK_BLOCK, DO _freesample_grit_end UNTIL LCE;
        F15 = F15 + F8;
        R0 = DM(0, I0);
        F0 = F0 * F10;
        R0 = FIX F0;
        F0 = FLOAT R0;
        F0 = F0 * F9;
        F0 = F0 * F11;
        F1 = ABS F0;
        F1 = F1 + F13;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;
        F4 = F0 * F12;                    // the new left value
        R0 = DM(0, I4);
        F0 = F0 * F10;
        R0 = FIX F0;
        F0 = FLOAT R0;
        F0 = F0 * F9;
        F0 = F0 * F11;
        F1 = ABS F0;
        F1 = F1 + F13;
        DK_RECIP(F2, F1, F14, F3);
        F0 = F0 * F2;
        F5 = F0 * F12;                    // the new right value
        COMP(F15, F13);
        IF GE F6 = PASS F4;
        IF GE F7 = PASS F5;
        IF GE F15 = F15 - F13;
        DM(I4, M6) = R7;
_freesample_grit_end: DM(I0, M6) = R6;
    DM(FSMP_ST_PHASE, I3) = R15;
    DM(FSMP_ST_HOLD_L, I3) = R6;
    DM(FSMP_ST_HOLD_R, I3) = R7;
_freesample_render_faded:
    R0 = DM(FSMP_ST_DONE, I3);            // done: DK_DONE (1) or DK_OK (0)
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    I13 = DM(FSMP_ST_RET, I3);
    NOP; NOP; NOP;
    JUMP (M13, I13);
_freesample_render_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_freesample_render_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R1 = DM(DK_IN_W_OUT, I2);             // a silent block on both outputs, the voice ends
    I0 = R1;
    R1 = DM(DK_IN_W_OUT_R, I2);
    I4 = R1;
    R0 = 0;
    NOP; NOP; NOP;
    LCNTR = 32, DO _freesample_zero UNTIL LCE;
        DM(I4, M6) = R0;
_freesample_zero: DM(I0, M6) = R0;
    R0 = 1;
    DM(FSMP_ST_DONE, I3) = R0;
    I13 = DM(FSMP_ST_RET, I3);
    R0 = DK_DONE;
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_freesample_note_on:
    I3 = R4;                              // the state (cleared by the adapter)
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = 1;
    DM(FSMP_ST_DONE, I3) = R0;            // done until the sample is bound and acquired
    R0 = 0x3f800000;                      // GRIT: the phase starts at 1.0, so the first sample is held at once
    DM(FSMP_ST_PHASE, I3) = R0;
    R0 = DM(FSMP_P_SMP, I4);              // SMP word: pool index << 8, or a modulated word anywhere in 0 .. 0x7f00
    R1 = 0;
    R0 = MAX(R0, R1);                     // a negative word selects slot 0
    R0 = LSHIFT R0 BY -8;
    R1 = 15;
    R5 = MIN(R0, R1);                     // the selected slot, clamped to the last one
    // The entry that plays: the nearest published (ready) one at or below the slot, else the nearest above. The admission below stays the check.
    R6 = PASS R5;
_freesample_note_below:
    R0 = PASS R6;
    FSMP_TRACK_PTRS;
    NOP; NOP; NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I5);
    R0 = PASS R0;
    IF NE JUMP _freesample_note_picked;
    R6 = R6 - 1;
    IF GE JUMP _freesample_note_below;
    R6 = R5 + 1;
_freesample_note_above:
    R1 = 16;
    COMP(R6, R1);
    IF GE JUMP _freesample_note_return;        // no published entry: no epoch, render ends the voice
    R0 = PASS R6;
    FSMP_TRACK_PTRS;
    NOP; NOP; NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I5);
    R0 = PASS R0;
    IF NE JUMP _freesample_note_picked;
    R6 = R6 + 1;
    JUMP _freesample_note_above;
_freesample_note_picked:
    R0 = PASS R6;
    DM(FSMP_ST_POOL, I3) = R0;
    FSMP_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _freesample_note_denied, _freesample_note_fault);
    DK_SAMPLE_POOL_LATCH_EPOCH(I5, I3, FSMP_ST_EPOCH, R0, R1, _freesample_note_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(DK_SAMPLE_POOL_W_FRAMES, I5);      // frames
    DM(FSMP_ST_FRAMES, I3) = R0;          // kept for the live START and END
    R1 = DM(DK_SAMPLE_POOL_W_RATE, I5);        // source rate
    R2 = DM(DK_SAMPLE_POOL_W_CHANNELS, I5);    // channels
    R3 = DM(DK_SAMPLE_POOL_W_FMT, I5);         // fmt
    R9 = DM(DK_SAMPLE_POOL_W_BASE_L, I5);      // base_l
    R10 = DM(DK_SAMPLE_POOL_W_BASE_R, I5);     // base_r
    DM(FSMP_ST_BASE_L, I3) = R9;
    DM(FSMP_ST_RATE_HZ, I3) = R1;
    R1 = 1;
    COMP(R2, R1);
    IF EQ R10 = PASS R9;                  // mono: both outputs read the one plane
    DM(FSMP_ST_BASE_R, I3) = R10;
    R1 = 1;                               // DK_SAMPLE_POOL_FMT_PCM16
    COMP(R3, R1);
    IF NE JUMP _freesample_note_release;       // not PCM16: stay done
    FSMP_START_END_FRAMES;                // R2 = start frame, R3 = end frame (frames in R0)
    DM(FSMP_ST_START, I3) = R2;
    DM(FSMP_ST_END, I3) = R3;
    COMP(R2, R3);
    IF GE JUMP _freesample_note_release;       // empty: stay done
    DM(FSMP_ST_INDEX, I3) = R2;           // forward: the first frame is START
    R0 = DM(FSMP_P_PLAY, I4);             // PLAY word
    R0 = LSHIFT R0 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD
    R1 = 1;
    COMP(R0, R1);
    IF GT JUMP _freesample_note_forward;
    R0 = R3 - 1;
    DM(FSMP_ST_INDEX, I3) = R0;           // reverse (REV, REV.L): the first frame is END - 1
_freesample_note_forward:
    R0 = 0;
    DM(FSMP_ST_DONE, I3) = R0;                      // playing
_freesample_note_release:
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _freesample_note_release_fault, _freesample_note_released);
_freesample_note_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_freesample_note_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    JUMP _freesample_note_return;
_freesample_note_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_freesample_note_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
_freesample_note_return:
    R0 = 0;
    NOP;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// The pool table (<dk/sample/pool.h>): the runtime fills the records and moves the control words; the module only reads them.
.PKDATA _freesample_sample_rec, 512;                 // 16 dk_sample_pool_entry records of 8 words, one for each pool index
.PKDATA _freesample_sample_ctl, 256;                 // 16 control sets of 4 words: closed, count, fault, reserved
// dk_machine_desc: magic, contract (machine contract 1.2: stereo), n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _freesample_desc;
.VAR _freesample_desc = DK_MAGIC;
.VAR _freesample_desc1 = 257;                  // DK_MACHINE_V1 | DK_MACHINE_STEREO (an expression is not accepted here)
.VAR _freesample_desc2 = FSMP_P_COUNT;
.VAR _freesample_desc3 = DK_MAX_VOICES;
.VAR _freesample_desc4 = FSMP_ST_BYTES;
.VAR _freesample_desc5 = FSMP_ST_BYTES;
.VAR _freesample_desc6 = 3;
.VAR _freesample_desc7 = 192;
