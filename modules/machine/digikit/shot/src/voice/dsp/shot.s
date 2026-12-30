// digikit/shot: one-shot playback of the stereo sample bound to the track, a stereo machine of the SDK contract (<dk/machine/machine.h>, contract 1.3),
// one body for both devices. The adapter of core/dsp-voice calls `_shot_note_on` once per note and `_shot_render` once per block with
// R4 = this voice's state, R8 = the `dk_voice_in` (pitch in semitones << 8 with the tune folded in, the track, the outputs `out` (L) and `out_r` (R)),
// R12 = the seven parameter words SMP, START, END, PLAY, PITCH, LOOP, XFD (unit << 8: 0 .. 0x7f00 = UI 0 .. 127; SMP is 0 .. 15, 0 .. 0x0f00).
//
// The sample is a pool entry's `dk_sample_pool_entry` record (<dk/sample/pool.h>), written by the runtime into `_shot_sample_rec` (16 records of 8 words, one for
// each pool index; the control sets of 4 words are in `_shot_sample_ctl`). `note_on` takes the pool index from the SMP word (word >> 8 clamped to 15, then the nearest published entry; a p-lock of
// SMP picks the entry of that step) and, in one masked scope, checks the admission (the record
// is ready, not closed, count in range), latches the epoch (the record's token) in the voice and acquires the track. It copies the plane
// bases, the frame count, the channels and the source rate, releases the track and sets up the cursor. Every `render` checks the admission and
// the cached epoch in one masked scope, acquires the track, reads, and releases it. A refused admission or a stale token (select, unbind, a
// stock reset) makes the block silent and ends the voice with DK_DONE; the PCM is not touched. The status always carries DK_STEREO.
//
// Parameters, as in the stock one-shot (latched at note-on: SMP and the first cursor; read every block: START, END, PLAY, PITCH):
//   SMP          pool index 0 .. 15 (the word is index << 8). A word above 15 << 8 (a modulated SMP) selects slot 15. An empty entry plays the nearest
//                published one below it, else above; with none published, or a closed or unplayable entry, the voice ends.
//   START, END   frame = round(frames * word / 0x7f00), clamped to 0 .. frames: 0 .. 127 spread over the sample. An END at or before START gives the
//                piece between them, from END to START (PLAY still decides the direction), never shorter than as many frames as SHOT_MIN_GAP_RAW
//                words (the closest the knobs go), at least 2, at most the sample; at the end of the sample it moves back to lie inside it
//                (the rule of src/shot_piece.h). An END one frame after START counts as that close too.
//                FWD reads [0, END) from the cursor, so START only sets the first frame; REV reads [START, END).
//                In a one-shot a cursor outside the range (END moved behind it, or START above it in REV) ends the voice in that block with the end ramp.
//   PLAY         mode = word >> 8, 0 .. 7: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (the stock order), 4 and 5 as FWD, 6 and 7 REV.L and FWD.L with loop points. REV and REV.L play
//                backwards from END - 1 down to START. A change flips the direction at the current cursor. The .L modes loop in their direction (the kernel
//                wraps the cursor by the loop's length) and never end by themselves. Modes 1 and 2 loop [START, END); modes 6 and 7 loop [LOOP, END) with a
//                fade of XFD. A cursor behind the region (below it forwards, above it backwards) plays on into it; one past the far end goes to the loop's
//                first frame (forwards) or END - 1 (backwards).
//   LOOP, XFD    words 5 and 6, read every block by modes 6 and 7 only. LOOP: the frame where the loop begins, mapped as START is; at or before START, and at or
//                after END, it means START. XFD: the length of the fade, 127 (0x7f00) is half of the loop. The rule is <dk/sample/loop_piece.h>
//                (dsp/sample/loop_piece.inc is its SHARC form).
//   PITCH        UI 64 (0x4000) is the played note unchanged, each UI unit is 3/8 semitone: -24 .. +23.625 semitones.
// The cursor rate (Q16.16 frames per output sample) is srcrate / 48000 * 2^((pitch / 256 - 60 + (PITCH - 0x4000) * 3 / 2048) / 12), clamped to
// 1 / 65536 .. 64 frames per sample, negative for REV and REV.L. MIDI note 60 plays the sample at its own speed. A mono sample (channels 1) uses
// base_r = base_l: the same samples go to both outputs (centred). REV and FWD play once, then the voice ends; the .L modes loop.
//
// State per voice (all cleared at note-on): the word indices are the SHOT_ST_* defines below. First the fine cursor of the reader
// (dsp/sample/pcm16_stereo_fine.inc): start, end, index, fraction, rate, done, then the reader's own words. Behind it the epoch (token),
// base_l, base_r, the sample's frame count, the gain pair [start, step] for the gain ramp (written every block), the source rate in Hz, the pool index, the play mode
// 0 .. 3 (every block), the adapter's return address (I13) across the kernel call, out, out_r (the output
// pointer pair for the reader) and the note's playhead stamp.
//
// The reader: at its own pitch (MIDI note 60, PITCH 64, a 48 kHz sample) a note reads exact frames; else six frames at twice the rate, halved by
// a half-band filter (see dsp/sample/pcm16_stereo_fine.inc for the rule between the two).
//
// Playhead (sdk/dsp/contract/dk_playhead.inc): at the end of every block of a voice that is not done, a voice of the selected track publishes its cursor (state word 2, the frame the next
// block reads first) and the pool entry it latched (state word 12), by the stamp of its note. A voice that is done publishes nothing, so a voice that ended is not active.

#include "dk_machine.inc"
#include "dsp/contract/call.inc"
#include "dsp/dynamics/gain_ramp.inc"
#include "dsp/sample/float.inc"
#include "dsp/sample/pcm16.inc"
#include "dsp/sample/pcm16_stereo.inc"
#include "dsp/sample/pcm16_stereo_fine.inc"
#include "dsp/sample/loop_piece.inc"
#include "dsp/sample/bank.inc"
#include "dsp/sample/pool.inc"
#include "dsp/contract/dk_playhead.inc"
#include "shot_params.h"

// Voice state word indices (DM(n, I3) with I3 = the state), as in the layout comment above.
#define SHOT_ST_START 0
#define SHOT_ST_END 1
#define SHOT_ST_INDEX 2
#define SHOT_ST_FRAC 3
#define SHOT_ST_RATE 4
#define SHOT_ST_DONE 5
// The reader's own state follows the six cursor words; the voice's words follow that.
#define SHOT_ST_EPOCH (6 + DK_SAMPLE_FINE_STATE_WORDS)
// BASE_L, BASE_R, FRAMES are the sample as the reader takes it: keep them together.
#define SHOT_ST_BASE_L (SHOT_ST_EPOCH + 1)
#define SHOT_ST_BASE_R (SHOT_ST_EPOCH + 2)
#define SHOT_ST_FRAMES (SHOT_ST_EPOCH + 3)
#define SHOT_ST_GAIN_START (SHOT_ST_EPOCH + 4)
#define SHOT_ST_GAIN_STEP (SHOT_ST_EPOCH + 5)
#define SHOT_ST_RATE_HZ (SHOT_ST_EPOCH + 6)
#define SHOT_ST_POOL (SHOT_ST_EPOCH + 7)
#define SHOT_ST_MODE (SHOT_ST_EPOCH + 8)
#define SHOT_ST_RET (SHOT_ST_EPOCH + 9)
#define SHOT_ST_OUT_L (SHOT_ST_EPOCH + 10)
#define SHOT_ST_OUT_R (SHOT_ST_EPOCH + 11)
#define SHOT_ST_STAMP (SHOT_ST_EPOCH + 12)
#define SHOT_ST_POINTS (SHOT_ST_EPOCH + 13)
#define SHOT_ST_WORDS (SHOT_ST_EPOCH + 14)
// Byte offsets of the state words that the kernels take as pointers (4 bytes for each word).
#define SHOT_ST_BASE_L_BYTES (4 * SHOT_ST_BASE_L)
#define SHOT_ST_GAIN_START_BYTES (4 * SHOT_ST_GAIN_START)
#define SHOT_ST_OUT_L_BYTES (4 * SHOT_ST_OUT_L)
#define SHOT_ST_BYTES (4 * SHOT_ST_WORDS)

// R9 = the frames of the closest the knobs go (SHOT_MIN_GAP_RAW words): at least 2, at most the frames of R0. F11 = the frames as a float, F1 = 1 / 32512.
// Clobbers R10.
#define SHOT_LEAST \
    R9 = SHOT_MIN_GAP_RAW; \
    F9 = FLOAT R9; \
    F9 = F9 * F11; \
    F9 = F9 * F1; \
    R9 = FIX F9; \
    R10 = 2; \
    R9 = MAX(R9, R10); \
    R9 = MIN(R9, R0)

// Start and end frame from the START and END parameter words, frames in R0: R2 = start frame, R3 = end frame, 0 .. frames.
// Clobbers R1, R9, R10, F2, F3, F11. The mapping is frames * word / 32512 (0x38010204 = 1 / 32512).
// An END less than 2 frames after START: R2 = the smaller, R3 = the larger, both at least 0; then R3 is at least R2 + the shortest piece (R9), at most frames,
// and R2 at most R3 - R9. DONE labels the instruction after the macro.
#define SHOT_START_END_FRAMES(DONE) \
    R9 = DM(SHOT_P_START, I4); \
    R10 = DM(SHOT_P_END, I4); \
    F11 = FLOAT R0; \
    R1 = 0x38010204; \
    F2 = FLOAT R9; \
    F2 = F2 * F11; \
    F2 = F2 * F1; \
    R2 = FIX F2; \
    R2 = MIN(R2, R0); \
    F3 = FLOAT R10; \
    F3 = F3 * F11; \
    F3 = F3 * F1; \
    R3 = FIX F3; \
    R3 = MIN(R3, R0); \
    R10 = R2 + 1; \
    COMP(R3, R10); \
    IF GT JUMP DONE; \
    SHOT_LEAST; \
    R10 = 0; \
    R2 = MAX(R2, R10); \
    R3 = MAX(R3, R10); \
    R10 = MIN(R2, R3); \
    R3 = MAX(R2, R3); \
    R2 = PASS R10; \
    R10 = R2 + R9; \
    R3 = MAX(R3, R10); \
    R3 = MIN(R3, R0); \
    R10 = R3 - R9; \
    R2 = MIN(R2, R10)

// I5 = the record and I1 = the control set of the track in R0 (normal-word addresses); the DAG registers are ready 3 instructions later.
// Clobbers R1, R2.
#define SHOT_TRACK_PTRS \
    R1 = _shot_sample_rec; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 3; \
    R1 = R1 + R2; \
    I5 = R1; \
    R1 = _shot_sample_ctl; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 2; \
    R1 = R1 + R2; \
    I1 = R1

.SECTION/PM seg_pmco;
.GLOBAL _shot_render;
.GLOBAL _shot_note_on;
.EXTERN _dv_exp2;

_shot_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = I13;
    DM(SHOT_ST_RET, I3) = R0;             // the adapter's return address (the kernel call may use I12; I13 is kept here in any case)
    // the cursor rate: srcrate / 48000 * 2^x, x = ((pitch / 256 - 60) + (PITCH - 0x4000) * 3 / 2048) / 12 in 2^-8 .. 2^8
    R0 = DM(DK_IN_W_PITCH, I2);
    F10 = FLOAT R0;
    R1 = 0x3b800000;                      // 1 / 256
    F10 = F10 * F1;
    R1 = 0x42700000;                      // 60.0
    F10 = F10 - F1;
    R0 = DM(SHOT_P_PITCH, I4);            // PITCH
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
    R1 = DM(SHOT_ST_RATE_HZ, I3);         // the source rate in Hz
    F1 = FLOAT R1;
    F0 = F0 * F1;
    R1 = 0x3faec33e;                      // 65536 / 48000
    F0 = F0 * F1;
    R1 = 0x4a800000;                      // 64.0 frames per sample in Q16.16
    F0 = MIN(F0, F1);
    R1 = 0x3f800000;                      // 1.0 (1 / 65536 frames per sample)
    F0 = MAX(F0, F1);
    R0 = FIX F0;
    R3 = DM(SHOT_P_PLAY, I4);             // PLAY, read every block: a change of direction flips at the current cursor
    R3 = LSHIFT R3 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD, 4 and 5 play as FWD, 6 and 7 the loops with loop points
    R9 = 7;
    R3 = MIN(R3, R9);
    R1 = 0;
    R9 = 6;
    COMP(R3, R9);
    IF LT JUMP _shot_render_no_points;
    R1 = 1;                               // REV.L and FWD.L that begin at LOOP and fade by XFD: modes 1 and 2 from here on
    R9 = 5;
    R3 = R3 - R9;
    JUMP _shot_render_mode;
_shot_render_no_points:
    R9 = 3;
    R3 = MIN(R3, R9);                     // 4 and 5: FWD
_shot_render_mode:
    DM(SHOT_ST_POINTS, I3) = R1;
    DM(SHOT_ST_MODE, I3) = R3;
    R1 = 0;
    R2 = 1;
    COMP(R3, R2);
    IF LE R1 = PASS R2;                   // reverse for the modes 0 and 1
    R1 = PASS R1;
    IF NE R0 = -R0;
    DM(SHOT_ST_RATE, I3) = R0;
    R0 = DM(SHOT_ST_POOL, I3);            // the pool index latched at note-on (SMP clamped to 15, then the fallback to a published entry)
    SHOT_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _shot_render_denied, _shot_render_fault);
    DK_SAMPLE_POOL_CHECK_EPOCH(I5, I3, SHOT_ST_EPOCH, R0, R1, _shot_render_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    // The kernel range from the live START, END and PLAY, as the stock one-shot does every block: FWD [0, END), REV [START, END).
    // The cursor stays. In a one-shot a cursor outside the range, or an empty range, renders this block over the whole sample and forces the end
    // of the voice after it (R9 = 1, kept by the kernel), so the end ramp fades the block. A voice that is already done keeps its range.
    // Looping modes (REV.L = 1, FWD.L = 2): the region is [START, END) in both directions, the kernel wraps the cursor (bit 1 of state word 5 is
    // the loop option of the kernel, set for every block) and the voice does not end by itself. A cursor behind the region plays on into it
    // (below); one past the far end goes into it: START forward, END - 1 in reverse. An empty region ends the voice as above.
    R9 = 0;
    R5 = DM(SHOT_ST_DONE, I3);
    R5 = PASS R5;
    IF NE JUMP _shot_render_ranged;
    R0 = DM(SHOT_ST_FRAMES, I3);          // frames
    SHOT_START_END_FRAMES(_shot_render_frames); // R2 = start frame, R3 = end frame
_shot_render_frames:
    // The loop's first frame and the fade of the reader, from the rule of <dk/sample/loop_piece.h>. A mode without loop points gives 0 and 0 (the rule of
    // shot_loop_words_of): the loop is START to END, with no fade.
    R4 = 0;
    R5 = 0;
    R6 = DM(SHOT_ST_POINTS, I3);
    R6 = PASS R6;
    IF EQ JUMP _shot_render_piece;
    SHOT_LEAST;
    R8 = PASS R9;
    R4 = DM(SHOT_P_LOOP, I4);
    F4 = FLOAT R4;
    F4 = F4 * F11;
    F4 = F4 * F1;
    R4 = FIX F4;                          // the LOOP frame, mapped as START is
    R5 = DM(SHOT_P_XFD, I4);
    R6 = 0;
    R5 = MAX(R5, R6);
    R6 = DM(SHOT_ST_MODE, I3);
    R9 = 2;
    R6 = R6 - R9;
    R6 = ASHIFT R6 BY -31;                // not 0: backwards (modes 0 and 1)
    CALL _dk_loop_piece;
_shot_render_piece:
    DM(DK_SAMPLE_FINE_LOOP, I3) = R4;
    DM(DK_SAMPLE_FINE_FADE, I3) = R5;
    R9 = 0;                               // the force flag (R9 held the START word above)
    R1 = DM(SHOT_ST_MODE, I3);            // the play mode
    R10 = 3;
    COMP(R1, R10);
    IF EQ R2 = PASS R9;                   // FWD: the range starts at frame 0 (R9 = 0)
    R4 = DM(SHOT_ST_INDEX, I3);           // the cursor index
    R10 = 1;
    R11 = 2;
    // A loop (modes 1 and 2): a cursor behind the piece plays on into it: the kernel's range is widened to the cursor for this block, so that
    // an edge that moves faster than the sound cannot restart it in every block. R12 = the frames the block can move, rounded up. When the block
    // can reach the far end, the range stays and the cursor goes into it, as a wrap does.
    R12 = DM(SHOT_ST_RATE, I3);
    R12 = ABS R12;
    R12 = LSHIFT R12 BY -11;
    R12 = R12 + 1;
    COMP(R1, R10);
    IF EQ JUMP _shot_render_above;        // REV.L
    COMP(R1, R11);
    IF NE JUMP _shot_render_bounded;      // a one-shot
    // The cursor behind the start, or within the reader's window of a start that has just come up to it.
    R5 = DM(SHOT_ST_START, I3);           // the start of the last block's range
    COMP(R2, R5);
    IF LE JUMP _shot_render_start_still;
    R5 = DK_SAMPLE_FINE_FRAMES_BEHIND;
    R5 = R2 + R5;
    JUMP _shot_render_start_known;
_shot_render_start_still:
    R5 = PASS R2;
_shot_render_start_known:
    COMP(R4, R5);
    IF GE JUMP _shot_render_bounded;
    R12 = R4 + R12;
    R12 = R12 + 1;                        // one frame more: past R3 the interpolation's next frame would wrap to the cursor's own start
    COMP(R12, R3);
    IF GE JUMP _shot_render_bounded;
    R12 = DK_SAMPLE_FINE_FRAMES_BEHIND;   // the frames below the cursor that the reader's window takes: the real ones,
    R2 = R4 - R12;                        // not the far end of a loop that now starts at the cursor
    R12 = 0;
    R2 = MAX(R2, R12);
    JUMP _shot_render_bounded;
_shot_render_above:
    R5 = DM(SHOT_ST_END, I3);             // the end of the last block's range
    COMP(R3, R5);
    IF GE JUMP _shot_render_end_still;
    R5 = DK_SAMPLE_FINE_FRAMES_AHEAD;     // the reader's window over an end that has just come down
    R5 = R3 - R5;
    JUMP _shot_render_end_known;
_shot_render_end_still:
    R5 = PASS R3;
_shot_render_end_known:
    COMP(R4, R5);
    IF LT JUMP _shot_render_bounded;
    R12 = R4 - R12;
    COMP(R12, R2);
    IF LT JUMP _shot_render_bounded;
    R3 = R4 + 1;                          // the frames above the cursor that the reader's window takes,
    R12 = DK_SAMPLE_FINE_FRAMES_AHEAD;
    R3 = R3 + R12;
    R3 = MIN(R3, R0);                     // inside the sample
_shot_render_bounded:
    COMP(R1, R10);
    IF EQ JUMP _shot_render_looped;
    COMP(R1, R11);
    IF EQ JUMP _shot_render_looped;
    COMP(R4, R2);
    IF LT JUMP _shot_render_whole;
    COMP(R4, R3);
    IF LT JUMP _shot_render_range_set;
_shot_render_whole:
    R2 = 0;
    R3 = PASS R0;
    R9 = 1;
    JUMP _shot_render_range_set;
_shot_render_looped:
    COMP(R2, R3);
    IF GE JUMP _shot_render_whole;        // empty region: the voice ends
    COMP(R4, R2);
    IF LT JUMP _shot_render_into;
    COMP(R4, R3);
    IF LT JUMP _shot_render_range_set;
_shot_render_into:
    R4 = DM(DK_SAMPLE_FINE_LOOP, I3);
    R4 = MAX(R4, R2);                     // forward: where the loop begins
    COMP(R1, R10);
    IF EQ R4 = R3 - 1;                    // reverse: END - 1
    DM(SHOT_ST_INDEX, I3) = R4;
_shot_render_range_set:
    DM(SHOT_ST_START, I3) = R2;
    DM(SHOT_ST_END, I3) = R3;
_shot_render_ranged:
    // The loop option of the kernel: bit 1 of the done word, for the modes 1 and 2 (the kernel writes the word back without it).
    R0 = DM(SHOT_ST_MODE, I3);
    R1 = 1;
    R2 = 2;
    R4 = 0;
    COMP(R0, R1);
    IF EQ R4 = PASS R2;
    COMP(R0, R2);
    IF EQ R4 = PASS R2;
    R9 = PASS R9;
    IF NE R4 = R4 XOR R4;                 // a forced end block does not loop
    R1 = DM(SHOT_ST_DONE, I3);
    R1 = R1 OR R4;
    DM(SHOT_ST_DONE, I3) = R1;
    // One stereo read: R4 = the sample [base_l, base_r, frames] (SHOT_ST_BASE_L, _R and SHOT_ST_FRAMES), R8 = the output pointers [out, out_r] (SHOT_ST_OUT_L and _R),
    // R12 = the fine cursor (the words before SHOT_ST_EPOCH). The pointers are byte addresses of the state, which is how the adapters enter (finding 111).
    R0 = DM(DK_IN_W_OUT, I2);
    DM(SHOT_ST_OUT_L, I3) = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    DM(SHOT_ST_OUT_R, I3) = R0;
    MODIFY(I7, -1) (NW);                  // the adapter's frame ends at I7: one word for DK_CALL's second store
    R12 = I3;                             // the cursor
    R0 = SHOT_ST_BASE_L_BYTES;            // the plane bases
    R4 = R12 + R0;
    R0 = SHOT_ST_OUT_L_BYTES;             // the output pointers
    R8 = R12 + R0;
    R5 = DM(SHOT_ST_DONE, I3);                      // done before the block (R5 is kept by the kernel and the bank macros)
    R0 = 1;
    R5 = R5 AND R0;                       // without the loop bit
    DK_CALL(_dk_sample_pcm16_stereo_fine, _shot_after_stereo);
    MODIFY(I7, 1) (NW);
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _shot_render_release_fault, _shot_render_released);
_shot_render_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_shot_render_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    // Level and end ramp (dsp/dynamics/gain_ramp.inc). Every block gets the gain of the stock one-shot, DK_SAMPLE_STOCK_GAIN (0.4045, the DC gain of the
    // stock interpolator). In the block where the voice becomes done, the gain also falls by G / 31 per sample, as the stock end ramp does
    // (finding 06, stock sample reader), so the sample does not end with a click: one block long, later blocks are silent.
    // The pair [start, step] is SHOT_ST_GAIN_START and _STEP. A voice that was already done before the block is silent: nothing to shape.
    R9 = PASS R9;
    IF EQ JUMP _shot_render_unforced;
    R0 = 1;
    DM(SHOT_ST_DONE, I3) = R0;            // the cursor left the live range: this block is the last
_shot_render_unforced:
    R5 = PASS R5;
    IF NE JUMP _shot_render_faded;        // done before this block
    R1 = DM(SHOT_ST_DONE, I3);            // done now
    R2 = 0x3c55c8e7;                      // G / 31 = 0.4045 / 31 = 0.013048387 (float32)
    R0 = 0;                               // step 0: a constant gain
    R1 = PASS R1;
    IF NE R0 = PASS R2;                   // the ending block: the end ramp
    R1 = DK_SAMPLE_STOCK_GAIN;
    DM(SHOT_ST_GAIN_START, I3) = R1;
    DM(SHOT_ST_GAIN_STEP, I3) = R0;
    R4 = DM(DK_IN_W_OUT, I2);
    R8 = DM(DK_IN_W_OUT_R, I2);
    R12 = I3;
    R0 = SHOT_ST_GAIN_START_BYTES;        // the gain pair
    R12 = R12 + R0;
    MODIFY(I7, -1) (NW);                  // one word for DK_CALL's second store, as above
    DK_CALL(_dk_gain_ramp_stereo, _shot_after_gain);
    MODIFY(I7, 1) (NW);
_shot_render_faded:
    R4 = DM(DK_IN_W_TRACK, I2);
    DK_PLAYHEAD_SELECTED(_shot_playhead_skip, R4, R5);
    R0 = DM(SHOT_ST_DONE, I3);
    R0 = PASS R0;
    IF NE JUMP _shot_playhead_skip;       // the voice ended in this block: not active
    R4 = DM(SHOT_ST_POOL, I3);            // the slot: the entry of the pool this voice latched at note-on (the nearest published one when the chosen one is empty)
    R5 = DM(SHOT_ST_INDEX, I3);           // the cursor
    R6 = DM(SHOT_ST_STAMP, I3);
    DK_PLAYHEAD_PUBLISH(_shot_playhead_skip, R4, R5, R6, R7, R8);
_shot_playhead_skip:
    R0 = DM(SHOT_ST_DONE, I3);            // done: DK_DONE (1) or DK_OK (0)
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    I13 = DM(SHOT_ST_RET, I3);
    NOP; NOP; NOP;
    JUMP (M13, I13);
_shot_render_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_shot_render_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R1 = DM(DK_IN_W_OUT, I2);             // a silent block on both outputs, the voice ends
    I0 = R1;
    R1 = DM(DK_IN_W_OUT_R, I2);
    I4 = R1;
    R0 = 0;
    NOP; NOP; NOP;
    LCNTR = 32, DO _shot_zero UNTIL LCE;
        DM(I4, M6) = R0;
_shot_zero: DM(I0, M6) = R0;
    R0 = 1;
    DM(SHOT_ST_DONE, I3) = R0;
    I13 = DM(SHOT_ST_RET, I3);
    R0 = DK_DONE;
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_shot_note_on:
    I3 = R4;                              // the state (cleared by the adapter)
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = 1;
    DM(SHOT_ST_DONE, I3) = R0;            // done until the sample is bound and acquired
    DK_PLAYHEAD_STAMP(R1);
    DM(SHOT_ST_STAMP, I3) = R1;
    R0 = DM(SHOT_P_SMP, I4);              // SMP word: pool index << 8, or a modulated word anywhere in 0 .. 0x7f00
    R1 = 0;
    R0 = MAX(R0, R1);                     // a negative word selects slot 0
    R0 = LSHIFT R0 BY -8;
    R1 = 15;
    R5 = MIN(R0, R1);                     // the selected slot, clamped to the last one
    // The entry that plays: the nearest published (ready) one at or below the slot, else the nearest above. The admission below stays the check.
    R6 = PASS R5;
_shot_note_below:
    R0 = PASS R6;
    SHOT_TRACK_PTRS;
    NOP; NOP; NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I5);
    R0 = PASS R0;
    IF NE JUMP _shot_note_picked;
    R6 = R6 - 1;
    IF GE JUMP _shot_note_below;
    R6 = R5 + 1;
_shot_note_above:
    R1 = 16;
    COMP(R6, R1);
    IF GE JUMP _shot_note_return;        // no published entry: no epoch, render ends the voice
    R0 = PASS R6;
    SHOT_TRACK_PTRS;
    NOP; NOP; NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I5);
    R0 = PASS R0;
    IF NE JUMP _shot_note_picked;
    R6 = R6 + 1;
    JUMP _shot_note_above;
_shot_note_picked:
    R0 = PASS R6;
    DM(SHOT_ST_POOL, I3) = R0;
    SHOT_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _shot_note_denied, _shot_note_fault);
    DK_SAMPLE_POOL_LATCH_EPOCH(I5, I3, SHOT_ST_EPOCH, R0, R1, _shot_note_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(DK_SAMPLE_POOL_W_FRAMES, I5);      // frames
    DM(SHOT_ST_FRAMES, I3) = R0;          // kept for the live START and END
    R1 = DM(DK_SAMPLE_POOL_W_RATE, I5);        // source rate
    R2 = DM(DK_SAMPLE_POOL_W_CHANNELS, I5);    // channels
    R3 = DM(DK_SAMPLE_POOL_W_FMT, I5);         // fmt
    R9 = DM(DK_SAMPLE_POOL_W_BASE_L, I5);      // base_l
    R10 = DM(DK_SAMPLE_POOL_W_BASE_R, I5);     // base_r
    DM(SHOT_ST_BASE_L, I3) = R9;
    DM(SHOT_ST_RATE_HZ, I3) = R1;
    R1 = 1;
    COMP(R2, R1);
    IF EQ R10 = PASS R9;                  // mono: both outputs read the one plane
    DM(SHOT_ST_BASE_R, I3) = R10;
    R1 = 1;                               // DK_SAMPLE_POOL_FMT_PCM16
    COMP(R3, R1);
    IF NE JUMP _shot_note_release;       // not PCM16: stay done
    SHOT_START_END_FRAMES(_shot_note_frames);   // R2 = start frame, R3 = end frame (frames in R0)
_shot_note_frames:
    DM(SHOT_ST_START, I3) = R2;
    DM(SHOT_ST_END, I3) = R3;
    COMP(R2, R3);
    IF GE JUMP _shot_note_release;       // no frames: stay done
    DM(SHOT_ST_INDEX, I3) = R2;           // forward: the first frame is START
    R0 = DM(SHOT_P_PLAY, I4);             // PLAY word
    R0 = LSHIFT R0 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD, 4 and 5 FWD, 6 REV.L and 7 FWD.L with loop points
    R1 = 6;
    COMP(R0, R1);
    IF EQ JUMP _shot_note_reverse;
    R1 = 1;
    COMP(R0, R1);
    IF GT JUMP _shot_note_forward;
_shot_note_reverse:
    R0 = R3 - 1;
    DM(SHOT_ST_INDEX, I3) = R0;           // reverse (REV, REV.L): the first frame is END - 1
_shot_note_forward:
    R0 = 0;
    DM(SHOT_ST_DONE, I3) = R0;                      // playing
_shot_note_release:
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _shot_note_release_fault, _shot_note_released);
_shot_note_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_shot_note_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    JUMP _shot_note_return;
_shot_note_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_shot_note_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
_shot_note_return:
    R0 = 0;
    NOP;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// The pool table (<dk/sample/pool.h>): the runtime fills the records and moves the control words; the module only reads them.
.PKDATA _shot_sample_rec, 512;                 // 16 dk_sample_pool_entry records of 8 words, one for each pool index
.PKDATA _shot_sample_ctl, 256;                 // 16 control sets of 4 words: closed, count, fault, reserved
// dk_machine_desc: magic, contract (machine contract 1.2: stereo), n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _shot_desc;
.VAR _shot_desc = DK_MAGIC;
.VAR _shot_desc1 = 257;                  // DK_MACHINE_V1 | DK_MACHINE_STEREO (an expression is not accepted here)
.VAR _shot_desc2 = SHOT_P_COUNT;
.VAR _shot_desc3 = DK_MAX_VOICES;
.VAR _shot_desc4 = SHOT_ST_BYTES;
.VAR _shot_desc5 = SHOT_ST_BYTES;
.VAR _shot_desc6 = 9;                    // nested calls at the deepest: render, the reader's parts down to the window's copy
.VAR _shot_desc7 = 256;
