// jrs/xfade: digikit's SHOT machine with a crossfaded REV.L and FWD.L loop (XFD, word 1: see the crossfade pass after the kernel call) and a
// time stretch (SPEED, word 4). From shot: one-shot playback of the stereo sample bound to the track, a stereo machine of the SDK contract
// (<dk/machine/machine.h>, contract 1.3), one body for both devices. The adapter of core/dsp-voice calls `_xfade_note_on` once per note and
// `_xfade_render` once per block with R4 = this voice's state, R8 = the `dk_voice_in` (pitch in semitones << 8 with the stock TUNE folded in,
// the track, the outputs `out` (L) and `out_r` (R)), R12 = the six parameter words PLAY, XFD, START, LEN, SPEED, SAMP (unit << 8: 0 .. 0x7f00
// = UI 0 .. 127; SAMP is 0 .. 15, 0 .. 0x0f00).
//
// The sample is a pool entry's `dk_sample_pool_entry` record (<dk/sample/pool.h>), written by the runtime into `_xfade_sample_rec` (16 records of 8 words, one for
// each pool index; the control sets of 4 words are in `_xfade_sample_ctl`). `note_on` takes the pool index from the SAMP word (word >> 8, so a p-lock of
// SAMP picks the entry of that step) and, in one masked scope, checks the admission (the record
// is ready, not closed, count in range), latches the epoch (the record's token) in the voice and acquires the track. It copies the plane
// bases, the frame count, the channels and the source rate, releases the track and sets up the cursor. Every `render` checks the admission and
// the cached epoch in one masked scope, acquires the track, reads, and releases it. A refused admission or a stale token (select, unbind, a
// stock reset) makes the block silent and ends the voice with DK_DONE; the PCM is not touched. The status always carries DK_STEREO.
//
// Parameters, as in the stock one-shot (latched at note-on: SAMP and the first cursor; read every block: START, LEN, PLAY, SPEED; FWD.L and REV.L
// without the stretch latch START, LEN and XFD per loop cycle, see _xfade_render_latched):
//   SAMP         pool index 0 .. 15 (the word is index << 8). An empty or closed entry is silent: the voice ends. A word above 15 << 8 is silent too.
//   START, LEN   frame = round(frames * word / 0x7f00), clamped to 0 .. frames: 0 .. 127 spread over the sample. END is the frame of the word
//                START + LEN (stock: the end is START + LEN, clamped to the sample's end). LEN 0 plays nothing.
//                FWD reads [0, END) from the cursor, so START only sets the first frame; REV reads [START, END).
//                A cursor outside the range (END moved behind it, or START above it in REV) ends the voice in that block with the end ramp.
//   PLAY         mode = word >> 8, 0 .. 3: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (the stock order). REV and REV.L play backwards from END - 1 down to START.
//                A change flips the direction at the current cursor. The .L modes loop [START, END) in their direction (the kernel wraps the
//                cursor by the region length) and never end by themselves. A turn of START or LEN never moves the loop under the cursor: the
//                cursor carries on and the change applies at the loop point (as stock).
//   SPEED        unit 64 (0x4000) is 0: no stretch, the reader above, byte for byte. Unit 64 + v (v -64 .. +63) is the time stretch
//                (_xfade_stretch): the sample's time runs at 2^(v / 32) of its own speed (0.25 .. 3.9) and the pitch stays with the note and TUNE.
// The cursor rate (Q16.16 frames per output sample) is srcrate / 48000 * 2^((pitch / 256 - 60) / 12), clamped to 1 / 65536 .. 64 frames per
// sample, negative for REV and REV.L. MIDI note 60 plays the sample at its own speed. A mono sample (channels 1) uses
// base_r = base_l: the same samples go to both outputs (centred). REV and FWD play once, then the voice ends; the .L modes loop.
//
// State per voice (XFADE_ST_WORDS words, all cleared at note-on; 18 .. 25 are the crossfade: X, block-start index and fraction, rate halves, 1 / X, saved I1, I5;
// 26 .. 40 and 44 .. 68 the stretch; 41 .. 43 the loop cycle: the mode it latched, the wrap target taken, a wrap since it started): the word indices are the XFADE_ST_* defines below. Words 0 .. 5 are the cursor of the kernel
// (start, end, index, fraction, rate, done), 6 the epoch (token), 7 base_l, 8 base_r, 9 and 10 the gain pair [start, step] for the gain ramp
// (written every block), 11 the source rate in Hz, 12 the pool index, 13 the play mode 0 .. 3 (every block), 14 the adapter's return address (I13)
// across the kernel call, 15 the frame count of the sample, 16 out, 17 out_r (the output pointer pair for the stereo kernel).
//
// The page-2 playhead (src/dsp/playhead.inc) defines XFADE_PLAYHEAD and brings the track-word store; emptied (an SDK without
// dk_track_word.inc), the module builds without the playhead.

#include "dk_machine.inc"
#include "dsp/contract/call.inc"
#include "dsp/dynamics/gain_ramp.inc"
#include "dsp/sample/float.inc"
#include "dsp/sample/pcm16.inc"
#include "dsp/sample/pcm16_stereo.inc"
#include "dsp/sample/bank.inc"
#include "dsp/sample/pool.inc"
#include "dsp/util/recip.inc"
#include "xfade_params.h"
#include "playhead.inc"
#include "dk_para.inc"
#include "stock_sample.inc"

// Voice state word indices (DM(n, I3) with I3 = the state), as in the layout comment above.
#define XFADE_ST_START 0
#define XFADE_ST_END 1
#define XFADE_ST_INDEX 2
#define XFADE_ST_FRAC 3
#define XFADE_ST_RATE 4
#define XFADE_ST_DONE 5
#define XFADE_ST_EPOCH 6
#define XFADE_ST_BASE_L 7
#define XFADE_ST_BASE_R 8
#define XFADE_ST_GAIN_START 9
#define XFADE_ST_GAIN_STEP 10
#define XFADE_ST_RATE_HZ 11
#define XFADE_ST_POOL 12
#define XFADE_ST_MODE 13
#define XFADE_ST_RET 14
#define XFADE_ST_FRAMES 15
#define XFADE_ST_OUT_L 16
#define XFADE_ST_OUT_R 17
#define XFADE_ST_XF 18
#define XFADE_ST_IDX0 19
#define XFADE_ST_FRAC0 20
#define XFADE_ST_RATE_F 21
#define XFADE_ST_RATE_I 22
#define XFADE_ST_INVX 23
#define XFADE_ST_SAVE_I1 24
#define XFADE_ST_SAVE_I5 25
#define XFADE_ST_G_IDX 26
#define XFADE_ST_G_FRAC 27
#define XFADE_ST_T_IDX 28
#define XFADE_ST_T_FRAC 29
#define XFADE_ST_SPL 30
#define XFADE_ST_RATE_G 31
#define XFADE_ST_STRETCH 32
#define XFADE_ST_CHI 33
#define XFADE_ST_RHF 34
#define XFADE_ST_RHI 35
#define XFADE_ST_RGF 36
#define XFADE_ST_RGI 37
#define XFADE_ST_LO 38
#define XFADE_ST_HI 39
#define XFADE_ST_LENW 40
#define XFADE_ST_LATCH 41
#define XFADE_ST_TARGET 42
#define XFADE_ST_WRAP 43
#define XFADE_ST_CLO 44
#define XFADE_ST_SV_R5 45
#define XFADE_ST_SV_R8 46
#define XFADE_ST_SV_R9 47
#define XFADE_ST_SV_I0 48
#define XFADE_ST_SV_OFF 49
#define XFADE_ST_REF 50
#define XFADE_ST_EDGE 66
#define XFADE_ST_EDGE2 67
#define XFADE_ST_SV_R11 68
#define XFADE_ST_SHADOW 69
#define XFADE_ST_SV_IN 70
#define XFADE_ST_SV_PAR 71
#define XFADE_ST_N2_GAIN 72
#define XFADE_ST_N2_LIVE 73
#define XFADE_ST_STOCK 74
#define XFADE_ST_WORDS 76
// Byte offsets of the state words that the kernels take as pointers (4 bytes for each word).
#define XFADE_ST_BASE_L_BYTES 28
#define XFADE_ST_GAIN_START_BYTES 36
#define XFADE_ST_OUT_L_BYTES 64
#define XFADE_ST_REF_BYTES 200
#define XFADE_ST_BYTES 304
#define XFADE_ST_BYTES2 608

// PARA (core/voice-pool, the device-test build: sdk/dsp/contract/dk_para.inc). A voice's state is three blocks of XFADE_ST_BYTES (the
// first note, then two playheads of the second note: one sounds, the other fades out in the block a new second note takes its place),
// then the control words XFADE_N2_* (word indices from the voice's state). Only the first block is cleared at a note-on. Words 69 .. 73
// of a block: 69 = 1 in a second note's playhead (no playhead store, no offer), 70 and 71 the dk_voice_in and the parameter words of the
// block (the second note reads them: the dispatch calls it right after the render), 72 the playhead's gain at the end of the last block,
// 73 = 1 while it sounds.
#define XFADE_N2_CTL 228
#define XFADE_N2_GEN 228
#define XFADE_N2_CUR 229
#define XFADE_N2_FADE 230
#define XFADE_N2_CALLED 231
#define XFADE_N2_PREV 232
#define XFADE_N2_RET 233
#define XFADE_N2_TGT 234
#define XFADE_N2_PITCH 235
#define XFADE_N2_LIVE0 149
#define XFADE_N2_LIVE1 225
#define XFADE_VOICE_BYTES 960

// Time stretch (SPEED not 0), after capicola's Granule (github.com/heavylight-industries/capicola, lib/Granule.h, AGPL-3.0), made a two-grain
// overlap-add with a similarity search (WSOLA-lite): a grid cursor g runs at the sample's own speed times 2^(SPEED / 32) and is the time; a read
// head h runs at the pitched rate. When the head is more than XFADE_DRIFT frames off the grid, out of the region or within a splice's reach
// of the bound it runs to, a splice cursor t starts
// near the grid and fades in over XFADE_GRAIN output samples with the raised cosine w = (1 - cos(pi x)) / 2 while the head fades out with 1 - w
// (one grain's rise and the other's fall: Hann grains of 2 XFADE_GRAIN samples, 43 ms, at most 50 % overlap); then h = t. The start of t is the
// one of XFADE_SEARCH_COUNT candidates around the grid (every XFADE_SEARCH_STEP frames, up to XFADE_SEARCH_REACH away) whose source correlates
// best with the source the head plays next: XFADE_SEARCH_POINTS samples XFADE_SEARCH_GAP frames apart (the left plane), so the two grains
// are in phase where they overlap. The grid ends a one-shot and wraps by the region length in a loop; h and t are clamped to the region in a
// one-shot and to the sample in a loop, where a head past the loop's end reads on into the audio there while it fades out: every wrap is a
// splice (a loop's t within two splices' reach of the sample's bound starts one loop length back).
#define XFADE_GRAIN 1024
#define XFADE_DRIFT 512
#define XFADE_SEARCH_POINTS 16
#define XFADE_SEARCH_GAP 8
#define XFADE_SEARCH_REACH 64
#define XFADE_SEARCH_STEP 8
#define XFADE_SEARCH_COUNT 17
// (XFADE_SEARCH_POINTS - 1) * XFADE_SEARCH_GAP: in reverse the segments end at the cursor
#define XFADE_SEARCH_OFF 120

// One channel of a stretch read (L: plane I1, R: plane I5): F4 = a + f (b - a) at frame R7, neighbor R12, fraction F13. Clobbers R4, R6.
#define XFADE_ST_READ_L \
    M4 = R7; \
    R4 = DM(M4, I1) (SWSE); \
    M4 = R12; \
    R6 = DM(M4, I1) (SWSE); \
    F4 = FLOAT R4 BY R3; \
    F6 = FLOAT R6 BY R3; \
    F6 = F6 - F4; \
    F6 = F6 * F13; \
    F4 = F4 + F6

#define XFADE_ST_READ_R \
    M4 = R7; \
    R4 = DM(M4, I5) (SWSE); \
    M4 = R12; \
    R6 = DM(M4, I5) (SWSE); \
    F4 = FLOAT R4 BY R3; \
    F6 = FLOAT R6 BY R3; \
    F6 = F6 - F4; \
    F6 = F6 * F13; \
    F4 = F4 + F6

// The frame R7 of a cursor whose fraction is in the high half of FR: F13 = the fraction, R12 = the neighbor R7 + 1, at most the cursor
// bound CHI. Clobbers R14.
#define XFADE_ST_AT(FR) \
    R14 = LSHIFT FR BY R15; \
    F13 = FLOAT R14 BY R15; \
    R12 = R7 + 1; \
    R14 = DM(XFADE_ST_CHI, I3); \
    R12 = MIN(R12, R14)

// Keep the grid index in its region: a loop wraps by the region length (LENW, 0 for a one-shot), then the index is clamped to
// [LO, HI - 1]. Clobbers R4, R6, R12.
#define XFADE_ST_RANGE(IDX) \
    R4 = DM(XFADE_ST_LO, I3); \
    R6 = DM(XFADE_ST_HI, I3); \
    R12 = DM(XFADE_ST_LENW, I3); \
    COMP(IDX, R6); \
    IF GE IDX = IDX - R12; \
    COMP(IDX, R4); \
    IF LT IDX = IDX + R12; \
    IDX = MAX(IDX, R4); \
    R6 = R6 - 1; \
    IDX = MIN(IDX, R6)

// Keep a read cursor index (h or t) in [CLO, CHI]. Clobbers R4, R6.
#define XFADE_ST_CLAMP(IDX) \
    R4 = DM(XFADE_ST_CLO, I3); \
    R6 = DM(XFADE_ST_CHI, I3); \
    IDX = MAX(IDX, R4); \
    IDX = MIN(IDX, R6)

// Start and end frame from the START and LEN parameter words (end word = START + LEN), frames in R0: R2 = start frame, R3 = end frame, 0 .. frames.
// Clobbers R1, R9, R10, F2, F3, F11. The mapping is frames * word / 32512 (0x38010204 = 1 / 32512).
#define XFADE_START_END_FRAMES \
    R9 = DM(XFADE_P_START, I4); \
    R10 = DM(XFADE_P_LEN, I4); \
    R10 = R9 + R10; \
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
    R3 = MIN(R3, R0)

// I5 = the record and I1 = the control set of the track in R0 (normal-word addresses); the DAG registers are ready 3 instructions later.
// Clobbers R1, R2.
#define XFADE_TRACK_PTRS \
    R1 = _xfade_sample_rec; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 3; \
    R1 = R1 + R2; \
    I5 = R1; \
    R1 = _xfade_sample_ctl; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 2; \
    R1 = R1 + R2; \
    I1 = R1

.SECTION/PM seg_pmco;
.GLOBAL _xfade_render;
.GLOBAL _xfade_note_on;
.EXTERN _dv_exp2;

_xfade_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = I13;
    DM(XFADE_ST_RET, I3) = R0;             // the adapter's return address (the kernel call may use I12; I13 is kept here in any case)
    R0 = I2;
    DM(XFADE_ST_SV_IN, I3) = R0;           // for the second note (PARA), which the dispatch calls after this render
    R0 = I4;
    DM(XFADE_ST_SV_PAR, I3) = R0;
    R0 = DM(XFADE_ST_SHADOW, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_render_go;
    R0 = DM(XFADE_N2_CALLED, I3);          // the second note was called in the last block
    DM(XFADE_N2_PREV, I3) = R0;
    R0 = 0;
    DM(XFADE_N2_CALLED, I3) = R0;
_xfade_render_go:
    // SPEED: v = (SPEED - 0x4000) / 256; 0 is no stretch, else the grid runs at 2^(v / 32) of the sample's speed (word 31 holds the factor
    // until the grid rate below)
    R9 = DM(XFADE_P_SPEED, I4);
    R1 = 0x4000;
    R9 = R9 - R1;
    R0 = 0;
    R1 = 1;
    R9 = PASS R9;
    IF NE R0 = PASS R1;
    DM(XFADE_ST_STRETCH, I3) = R0;
    R0 = PASS R0;
    IF EQ JUMP _xfade_render_unstretched;  // no stretch: the grid rate is not used
    F0 = FLOAT R9;
    R1 = 0x39000000;                      // 1 / 8192: v / 32
    F0 = F0 * F1;
    CALL _dv_exp2;
_xfade_render_unstretched:
    DM(XFADE_ST_RATE_G, I3) = F0;
    // the cursor rate: srcrate / 48000 * 2^x, x = (pitch / 256 - 60) / 12 in 2^-8 .. 2^8 (the pitch holds the stock TUNE)
    R0 = DM(DK_IN_W_PITCH, I2);
    F10 = FLOAT R0;
    R1 = 0x3b800000;                      // 1 / 256
    F10 = F10 * F1;
    R1 = 0x42700000;                      // 60.0
    F10 = F10 - F1;
    R1 = 0x3daaaaab;                      // 1 / 12
    F10 = F10 * F1;
    R1 = 0x41000000;                      // 8.0
    F10 = MIN(F10, F1);
    R1 = 0xc1000000;                      // -8.0
    F10 = MAX(F10, F1);
    F0 = PASS F10;
    CALL _dv_exp2;
    R1 = DM(XFADE_ST_RATE_HZ, I3);         // the source rate in Hz
    F1 = FLOAT R1;
    F0 = F0 * F1;
    R1 = 0x3faec33e;                      // 65536 / 48000
    F0 = F0 * F1;
    R1 = 0x4a800000;                      // 64.0 frames per sample in Q16.16
    F0 = MIN(F0, F1);
    R1 = 0x3f800000;                      // 1.0 (1 / 65536 frames per sample)
    F0 = MAX(F0, F1);
    R0 = FIX F0;
    R3 = DM(XFADE_P_PLAY, I4);             // PLAY, read every block: a change of direction flips at the current cursor
    R3 = LSHIFT R3 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD
    R9 = 3;
    R3 = R3 AND R9;
    DM(XFADE_ST_MODE, I3) = R3;
    R1 = 0;
    R2 = 1;
    COMP(R3, R2);
    IF LE R1 = PASS R2;                   // reverse for the modes 0 and 1
    R1 = PASS R1;
    IF NE R0 = -R0;
    DM(XFADE_ST_RATE, I3) = R0;
    // The grid rate of the stretch: srcrate / 48000 * 2^(v / 32) in Q16.16, in the direction of play.
    R2 = DM(XFADE_ST_RATE_HZ, I3);
    F2 = FLOAT R2;
    R10 = 0x3faec33e;                     // 65536 / 48000
    F2 = F2 * F10;
    F10 = DM(XFADE_ST_RATE_G, I3);         // 2^(v / 32)
    F2 = F2 * F10;
    R2 = FIX F2;
    R1 = PASS R1;
    IF NE R2 = -R2;
    DM(XFADE_ST_RATE_G, I3) = R2;
    R0 = DM(XFADE_ST_STOCK, I3);           // a stock sample slot (the track's SAMP, src/dsp/stock_sample.inc): no pool entry to admit
    R0 = PASS R0;
    IF NE JUMP _xfade_render_admitted;
    R0 = DM(XFADE_ST_POOL, I3);            // the pool index the note-on took; the bound metadata and epoch stay in voice state
    XFADE_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _xfade_render_denied, _xfade_render_fault);
    DK_SAMPLE_POOL_CHECK_EPOCH(I5, I3, XFADE_ST_EPOCH, R0, R1, _xfade_render_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
_xfade_render_admitted:
    // The kernel range from the live START, END and PLAY, as the stock one-shot does every block: FWD [0, END), REV [START, END).
    // The cursor stays. A cursor outside the range, or an empty range, renders this block over the whole sample and forces the end of the voice
    // after it (R9 = 1, kept by the kernel), so the end ramp fades the block. A voice that is already done keeps its range.
    // Looping modes (REV.L = 1, FWD.L = 2): the region is [START, END) in both directions, the kernel wraps the cursor (bit 1 of state word 5 is
    // the loop option of the kernel, set for every block) and the voice does not end by itself; the region is latched per loop cycle (STRETCH:
    // live, and a cursor outside it goes into it: START forward, END - 1 in reverse). An empty live region ends the voice as above.
    R9 = 0;
    R5 = DM(XFADE_ST_DONE, I3);
    R5 = PASS R5;
    IF NE JUMP _xfade_render_ranged;
    R0 = DM(XFADE_ST_FRAMES, I3);          // frames
    XFADE_START_END_FRAMES;                // R2 = start frame, R3 = end frame
    R9 = 0;                               // the force flag (R9 held the START word above)
    R1 = DM(XFADE_ST_MODE, I3);            // the play mode
    R10 = 3;
    COMP(R1, R10);
    IF EQ R2 = PASS R9;                   // FWD: the range starts at frame 0 (R9 = 0)
    R4 = DM(XFADE_ST_INDEX, I3);           // the cursor index
    R10 = 1;
    R11 = 2;
    COMP(R1, R10);
    IF EQ JUMP _xfade_render_looped;
    COMP(R1, R11);
    IF EQ JUMP _xfade_render_looped;
    COMP(R4, R2);
    IF LT JUMP _xfade_render_whole;
    COMP(R4, R3);
    IF LT JUMP _xfade_render_range_set;
_xfade_render_whole:
    R2 = 0;
    R3 = PASS R0;
    R9 = 1;
    JUMP _xfade_render_range_set;
_xfade_render_looped:
    COMP(R2, R3);
    IF GE JUMP _xfade_render_whole;        // empty region: the voice ends
    R5 = DM(XFADE_ST_STRETCH, I3);
    R5 = PASS R5;
    IF EQ JUMP _xfade_render_latched;
    // The stretch: the live region; a grid outside it goes into it (the head follows with a splice).
    R4 = DM(XFADE_ST_G_IDX, I3);
    COMP(R4, R2);
    IF LT JUMP _xfade_render_into;
    COMP(R4, R3);
    IF LT JUMP _xfade_render_range_set;
_xfade_render_into:
    R4 = PASS R2;                         // forward: START
    COMP(R1, R10);
    IF EQ R4 = R3 - 1;                    // reverse: END - 1
    DM(XFADE_ST_G_IDX, I3) = R4;
    R4 = 0;
    DM(XFADE_ST_G_FRAC, I3) = R4;
_xfade_render_range_set:
    DM(XFADE_ST_START, I3) = R2;
    DM(XFADE_ST_END, I3) = R3;
    R5 = 0;
    DM(XFADE_ST_LATCH, I3) = R5;          // not a latched loop: the next looped block starts a cycle
    JUMP _xfade_render_ranged;
_xfade_render_latched:
    // FWD.L and REV.L without the stretch latch the loop per cycle, so that a turn of STRT, LEN or XFD never moves the loop under the cursor
    // (as stock: the cursor carries on, the change applies at the loop point) and the crossfade always reads one region. A cycle starts
    // in the note's first block, the block after a wrap and the first block after PLAY changed (word 41 = the mode it latched, word 43 =
    // the kernel wrapped in the last block). Its range is [min(S, c), max(E, c + 1)) from the live S (R2), E (R3) and the cursor c (R4),
    // and its X (word 18) = round(XFD * (E - S) / 65024), at most the fade-in audio (the S frames before the range in FWD.L, the frames - 1
    // - E after it in REV.L; where that is short, as at STRT 0, up to a third of the frames from the far end: the wrap target below moves
    // in by X and the range's own head fades in, so every wrap is faded) and at most what keeps the zone clear of the cursor. The end
    // (START in REV.L) and X then hold to the wrap.
    R5 = DM(XFADE_ST_LATCH, I3);
    COMP(R5, R1);
    IF NE JUMP _xfade_render_cycle;
    R5 = DM(XFADE_ST_WRAP, I3);
    R5 = PASS R5;
    IF EQ JUMP _xfade_render_target;
    // After a wrap the cycle starts once the cursor is out of the old zone (a short loop at a high rate can wrap into it): the zone and its
    // weights stay the same until then.
    R6 = DM(XFADE_ST_XF, I3);
    COMP(R1, R10);
    IF EQ JUMP _xfade_render_wrapped_rev;
    R5 = DM(XFADE_ST_END, I3);
    R5 = R5 - R6;
    COMP(R4, R5);
    IF GE JUMP _xfade_render_target;      // in the zone [E - X, E)
    JUMP _xfade_render_cycle;
_xfade_render_wrapped_rev:
    R5 = DM(XFADE_ST_START, I3);
    R5 = R5 + R6;
    COMP(R4, R5);
    IF LT JUMP _xfade_render_target;      // in the zone [S, S + X)
_xfade_render_cycle:
    DM(XFADE_ST_LATCH, I3) = R1;
    R5 = 0;
    DM(XFADE_ST_WRAP, I3) = R5;
    DM(XFADE_ST_TARGET, I3) = R5;
    R5 = R3 - R2;                         // the live length
    R6 = DM(XFADE_P_XFD, I4);
    F6 = FLOAT R6;
    F5 = FLOAT R5;
    F6 = F6 * F5;
    R5 = 0x37810204;                      // 1 / 65024
    F6 = F6 * F5;
    R6 = FIX F6;                          // X
    R7 = MIN(R2, R4);                     // the range start
    R8 = R4 + 1;
    R8 = MAX(R3, R8);                     // the range end
    DM(XFADE_ST_START, I3) = R7;
    DM(XFADE_ST_END, I3) = R8;
    COMP(R1, R10);
    IF EQ JUMP _xfade_render_cycle_rev;
    R11 = 0x3EAAAAAB;                     // 1 / 3
    F5 = FLOAT R8;
    F5 = F5 * F11;
    R5 = FIX F5;                          // a third of the range end: the head of the range fades in when START is short
    R5 = MAX(R5, R7);
    R6 = MIN(R6, R5);                     // FWD.L: at most max(the range start, a third of the range end)
    R5 = R8 - R4;
    R5 = R5 - 1;
    R6 = MIN(R6, R5);                     // the zone [E - X, E) starts after the cursor
    JUMP _xfade_render_cycle_x;
_xfade_render_cycle_rev:
    R11 = 0x3EAAAAAB;                     // 1 / 3
    R5 = R0 - R7;
    R5 = R5 - 1;
    F5 = FLOAT R5;
    F5 = F5 * F11;
    R5 = FIX F5;                          // a third of frames - 1 - the range start: the range's top fades in when the end is short
    R11 = R0 - R8;
    R11 = R11 - 1;
    R5 = MAX(R5, R11);
    R6 = MIN(R6, R5);                     // REV.L: at most max(frames - 1 - the range end, that third)
    R5 = R4 - R7;
    R6 = MIN(R6, R5);                     // the zone [S, S + X) ends at or below the cursor
_xfade_render_cycle_x:
    R5 = 0;
    R6 = MAX(R6, R5);
    DM(XFADE_ST_XF, I3) = R6;
_xfade_render_target:
    // The wrap target, START in FWD.L (END in REV.L), from the live S (E) in the first block of the cycle that can reach the zone (the wrap
    // when X = 0): min(S, c, END - 2), at least X (max(E, c + 1, START + 2), at most frames - 1 - X, or frames when X = 0), so the cursor
    // stays in the range and the fade-in audio exists. It holds to the wrap (word 42 = taken).
    R5 = DM(XFADE_ST_TARGET, I3);
    R5 = PASS R5;
    IF NE JUMP _xfade_render_ranged;
    R6 = DM(XFADE_ST_XF, I3);
    R7 = DM(XFADE_ST_START, I3);
    R8 = DM(XFADE_ST_END, I3);
    R5 = DM(XFADE_ST_RATE, I3);
    COMP(R1, R10);
    IF EQ JUMP _xfade_render_target_rev;
    R5 = LSHIFT R5 BY -11;                // frames in 32 samples, rounded down (the reach test of the crossfade pass)
    R5 = R5 + R4;
    R5 = R5 + 1;
    R11 = R8 - R6;                        // Z = E - X
    COMP(R5, R11);
    IF LT JUMP _xfade_render_ranged;      // the block ends before the zone
    R5 = MIN(R2, R4);
    R11 = R8 - 1;
    R11 = R11 - 1;                        // END - 2
    R5 = MIN(R5, R11);
    R5 = MAX(R5, R6);
    DM(XFADE_ST_START, I3) = R5;
    JUMP _xfade_render_target_set;
_xfade_render_target_rev:
    R5 = -R5;
    R5 = LSHIFT R5 BY -11;
    R5 = R4 - R5;
    R5 = R5 - 1;
    R11 = R7 + R6;                        // Z = S + X
    COMP(R5, R11);
    IF GE JUMP _xfade_render_ranged;      // the block stays above the zone
    R5 = R4 + 1;
    R5 = MAX(R5, R3);
    R11 = R7 + 1;
    R11 = R11 + 1;                        // START + 2
    R5 = MAX(R5, R11);
    R11 = R0 - R6;
    R11 = R11 - 1;
    R6 = PASS R6;
    IF EQ R11 = PASS R0;                  // X = 0 reads nothing past END: a loop to the sample's end keeps its last frame (SHOT's loop)
    R5 = MIN(R5, R11);
    DM(XFADE_ST_END, I3) = R5;
_xfade_render_target_set:
    R5 = 1;
    DM(XFADE_ST_TARGET, I3) = R5;
_xfade_render_ranged:
    // The loop option of the kernel: bit 1 of the done word, for the modes 1 and 2 (the kernel writes the word back without it).
    R0 = DM(XFADE_ST_MODE, I3);
    R1 = 1;
    R2 = 2;
    R4 = 0;
    COMP(R0, R1);
    IF EQ R4 = PASS R2;
    COMP(R0, R2);
    IF EQ R4 = PASS R2;
    R9 = PASS R9;
    IF NE R4 = R4 XOR R4;                 // a forced end block does not loop
    R1 = DM(XFADE_ST_DONE, I3);
    R1 = R1 OR R4;
    DM(XFADE_ST_DONE, I3) = R1;
    // Crossfade length X (state word 18): the X of the loop cycle (latched above) in REV.L and FWD.L, 0 for the other modes, STRETCH, a
    // forced end block or a voice already done. The block-start cursor (words 19, 20) is kept for the crossfade pass after the kernel. Keeps R9.
    R0 = 0;
    R1 = DM(XFADE_ST_MODE, I3);
    R2 = 1;
    COMP(R1, R2);
    IF LT JUMP _xfade_render_xf_set;       // REV
    R2 = 2;
    COMP(R1, R2);
    IF GT JUMP _xfade_render_xf_set;       // FWD
    R1 = DM(XFADE_ST_STRETCH, I3);
    R1 = PASS R1;
    IF NE JUMP _xfade_render_xf_set;
    R9 = PASS R9;
    IF NE JUMP _xfade_render_xf_set;
    R1 = DM(XFADE_ST_DONE, I3);
    R2 = 1;
    R1 = R1 AND R2;
    IF NE JUMP _xfade_render_xf_set;
    R0 = DM(XFADE_ST_XF, I3);
_xfade_render_xf_set:
    DM(XFADE_ST_XF, I3) = R0;
    R0 = DM(XFADE_ST_INDEX, I3);
    DM(XFADE_ST_IDX0, I3) = R0;
    R0 = DM(XFADE_ST_FRAC, I3);
    DM(XFADE_ST_FRAC0, I3) = R0;
    // STRETCH on, a voice still playing and no forced end: the stretch reader instead of the kernel. Otherwise the grid follows the head,
    // so that STRETCH turned on mid-note starts in place.
    R0 = DM(XFADE_ST_STRETCH, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_render_kernel;
    R9 = PASS R9;
    IF NE JUMP _xfade_render_kernel;
    R0 = DM(XFADE_ST_DONE, I3);
    R1 = 1;
    R0 = R0 AND R1;
    IF EQ JUMP _xfade_stretch;
_xfade_render_kernel:
    R0 = DM(XFADE_ST_INDEX, I3);
    DM(XFADE_ST_G_IDX, I3) = R0;
    R0 = DM(XFADE_ST_FRAC, I3);
    DM(XFADE_ST_G_FRAC, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_SPL, I3) = R0;
    // One stereo read: R4 = the plane bases [base_l, base_r] (state words 7, 8), R8 = the output pointers [out, out_r] (state words 16, 17),
    // R12 = the cursor (state words 0 .. 5). The pointers are byte addresses of the state, which is how the adapters enter (finding 111).
    R0 = DM(DK_IN_W_OUT, I2);
    DM(XFADE_ST_OUT_L, I3) = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    DM(XFADE_ST_OUT_R, I3) = R0;
    MODIFY(I7, -1) (NW);                  // the adapter's frame ends at I7: one word for DK_CALL's second store
    R12 = I3;                             // the cursor
    R0 = XFADE_ST_BASE_L_BYTES;            // word 7 is 28 bytes on
    R4 = R12 + R0;
    R0 = XFADE_ST_OUT_L_BYTES;             // word 16 is 64 bytes on
    R8 = R12 + R0;
    R5 = DM(XFADE_ST_DONE, I3);                      // done before the block (R5 is kept by the kernel and the bank macros)
    R0 = 1;
    R5 = R5 AND R0;                       // without the loop bit
    DK_CALL(_dk_sample_pcm16_stereo_linear, _xfade_after_stereo);
    MODIFY(I7, 1) (NW);
    // Word 43: the kernel wrapped since the cycle started (here: the cursor is not the block-start cursor plus 32 steps), so a new loop cycle is due.
    R0 = DM(XFADE_ST_RATE, I3);
    R0 = LSHIFT R0 BY 5;
    R1 = DM(XFADE_ST_FRAC0, I3);
    R0 = R0 + R1;
    R0 = ASHIFT R0 BY -16;
    R1 = DM(XFADE_ST_IDX0, I3);
    R0 = R0 + R1;
    R1 = DM(XFADE_ST_INDEX, I3);
    R0 = R0 - R1;
    R1 = DM(XFADE_ST_WRAP, I3);
    R0 = R0 OR R1;
    DM(XFADE_ST_WRAP, I3) = R0;
    // Crossfade pass (REV.L or FWD.L, X > 0, the voice still playing). The kernel has written the looped block A. Each output sample whose
    // cursor c (with its fraction) is in the zone next to the wrap fades in the audio just outside the region: out = A + g (B - A), B the sample
    // at c + D (the same fraction), g rising 0 .. 1 over the zone, so the wrap joins B to itself.
    //   FWD.L: zone [E - X, E), D = -L (the X frames before START), g = (c + frac - (E - X)) / X.
    //   REV.L: zone [S, S + X), D = +L (the X frames from END on), g = ((S + X) - c - frac) / X.
    // Both are g = (c + frac - Z) * K with Z the zone's inner edge and K = 1 / X or -1 / X; g <= 0 is outside the zone. The cursor of the block
    // is replayed from words 19, 20 with the kernel's split step and its wrap by D (c >= E forward, c < S in reverse). A block that cannot reach
    // the zone is skipped. Keeps R5, R9, I1, I2, I3, I5.
    R0 = DM(XFADE_ST_DONE, I3);
    R1 = 1;
    R0 = R0 AND R1;
    IF NE JUMP _xfade_xf_done;             // the kernel ended the voice
    R0 = DM(XFADE_ST_XF, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_xf_done;
    R10 = DM(XFADE_ST_START, I3);
    R11 = DM(XFADE_ST_END, I3);            // E
    R12 = R11 - R10;                      // L
    R1 = DM(XFADE_ST_IDX0, I3);            // c
    R2 = DM(XFADE_ST_FRAC0, I3);
    R2 = LSHIFT R2 BY 16;                 // fraction in the high half
    R3 = DM(XFADE_ST_RATE, I3);            // rate (positive in FWD.L, negative in REV.L)
    R4 = DM(XFADE_ST_MODE, I3);
    R6 = 2;
    COMP(R4, R6);
    IF NE JUMP _xfade_xf_rev;
    R14 = R11 - R0;                       // Z = E - X
    R12 = -R12;                           // D = -L
    R4 = LSHIFT R3 BY -11;                // frames in 32 samples, rounded down
    R4 = R4 + R1;
    R4 = R4 + 1;
    COMP(R4, R14);
    IF LT JUMP _xfade_xf_done;             // the block ends before the zone
    JUMP _xfade_xf_setup;
_xfade_xf_rev:
    R14 = R10 + R0;                       // Z = S + X
    R4 = -R3;
    R4 = LSHIFT R4 BY -11;                // frames in 32 samples, rounded down
    R4 = R1 - R4;
    R4 = R4 - 1;
    COMP(R4, R14);
    IF GE JUMP _xfade_xf_done;             // the block stays above the zone
_xfade_xf_setup:
    R4 = LSHIFT R3 BY 16;
    DM(XFADE_ST_RATE_F, I3) = R4;          // rate low half in the high half
    R4 = ASHIFT R3 BY -16;
    DM(XFADE_ST_RATE_I, I3) = R4;          // rate high half
    F0 = FLOAT R0;
    R10 = 0x40000000;                     // 2.0
    DK_RECIP(F13, F0, F10, F4);
    R4 = DM(XFADE_ST_MODE, I3);
    R6 = 2;
    COMP(R4, R6);
    IF NE F13 = -F13;
    DM(XFADE_ST_INVX, I3) = F13;           // K: 1 / X (FWD.L), -1 / X (REV.L)
    R0 = I1;
    DM(XFADE_ST_SAVE_I1, I3) = R0;
    R0 = I5;
    DM(XFADE_ST_SAVE_I5, I3) = R0;
    // Plane bases to byte addresses as the kernel does (pcm16_stereo.inc, Sample reads): the DDR alias 0x10000000 .. 0x17ffffff adds 0x40000000.
    R4 = 2;
    R6 = 0x40000000;
    R0 = DM(XFADE_ST_BASE_L, I3);
    R7 = LSHIFT R0 BY -27;
    R0 = LSHIFT R0 BY 2;
    COMP(R7, R4);
    IF EQ R0 = R0 + R6;
    I1 = R0;                              // left plane, byte address
    R0 = DM(XFADE_ST_BASE_R, I3);
    R7 = LSHIFT R0 BY -27;
    R0 = LSHIFT R0 BY 2;
    COMP(R7, R4);
    IF EQ R0 = R0 + R6;
    I5 = R0;                              // right plane, byte address
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    I4 = R0;
    R3 = -15;                             // PCM16 to float scale
    R15 = -16;                            // fraction scale
    R8 = 32;
    NOP; NOP; NOP;
_xfade_xf_loop:
    R7 = R1 - R14;
    F0 = FLOAT R7;                        // c - Z
    R7 = LSHIFT R2 BY R15;
    F10 = FLOAT R7 BY R15;                // frac = fraction / 65536
    F0 = F0 + F10;
    F13 = DM(XFADE_ST_INVX, I3);
    F0 = F0 * F13;                        // g
    F0 = PASS F0;
    IF LE JUMP _xfade_xf_step;             // outside the zone: A as it is
    R7 = R1 + R12;                        // c + D, a frame outside the region
    M4 = R7;
    R4 = DM(M4, I1) (SWSE);               // aL
    R7 = R7 + 1;
    M4 = R7;
    R6 = DM(M4, I1) (SWSE);               // bL (at most START, or END + X: inside the sample)
    F4 = FLOAT R4 BY R3;
    F6 = FLOAT R6 BY R3;
    F6 = F6 - F4;
    F6 = F6 * F10;
    F4 = F4 + F6;                         // BL = aL + frac (bL - aL)
    F13 = DM(0, I0);                      // AL
    F4 = F4 - F13;
    F4 = F4 * F0;
    F13 = F13 + F4;
    DM(0, I0) = F13;                      // AL + g (BL - AL)
    R7 = R1 + R12;
    M4 = R7;
    R4 = DM(M4, I5) (SWSE);               // aR
    R7 = R7 + 1;
    M4 = R7;
    R6 = DM(M4, I5) (SWSE);               // bR
    F4 = FLOAT R4 BY R3;
    F6 = FLOAT R6 BY R3;
    F6 = F6 - F4;
    F6 = F6 * F10;
    F4 = F4 + F6;
    F13 = DM(0, I4);
    F4 = F4 - F13;
    F4 = F4 * F0;
    F13 = F13 + F4;
    DM(0, I4) = F13;
_xfade_xf_step:
    MODIFY(I0, 1) (NW);
    MODIFY(I4, 1) (NW);
    R4 = DM(XFADE_ST_RATE_F, I3);
    R6 = DM(XFADE_ST_RATE_I, I3);
    R2 = R2 + R4;                         // fraction step (sets the carry)
    R1 = R1 + R6 + CI;
    COMP(R1, R11);
    IF GE R1 = R1 + R12;                  // the kernel's wrap: forward past E (D = -L)
    R4 = DM(XFADE_ST_START, I3);           // S (R10 is the fraction's float register in the loop)
    COMP(R1, R4);
    IF LT R1 = R1 + R12;                  // in reverse below S (D = +L)
    R8 = R8 - 1;
    IF NE JUMP _xfade_xf_loop;
    R0 = DM(XFADE_ST_SAVE_I1, I3);
    I1 = R0;
    R0 = DM(XFADE_ST_SAVE_I5, I3);
    I5 = R0;
    NOP; NOP; NOP;
    JUMP _xfade_xf_done;
_xfade_stretch:
    // The stretch reader (see XFADE_GRAIN): 32 samples of [out, out_r] from the grid g (R10, R11), the head h (R1, R2) and, while splicing,
    // t (state words 28, 29). Fractions run in the high half of a register (the kernel's split step). SPL (word 30) is 0, or n + 1 while splicing.
    // Keeps R9, I1, I2, I3, I5; R5 = 0 (the voice was playing before the block).
    R0 = DM(XFADE_ST_DONE, I3);
    R1 = 1;
    R0 = R0 AND R1;
    DM(XFADE_ST_DONE, I3) = R0;            // without the loop bit
    R5 = 0;
    R10 = DM(XFADE_ST_START, I3);
    R11 = DM(XFADE_ST_END, I3);
    DM(XFADE_ST_LO, I3) = R10;
    DM(XFADE_ST_HI, I3) = R11;
    R0 = DM(XFADE_ST_MODE, I3);
    R1 = 0;
    R2 = 1;
    R4 = 2;
    R12 = R11 - R10;                      // the region length
    COMP(R0, R2);
    IF EQ R1 = PASS R12;
    COMP(R0, R4);
    IF EQ R1 = PASS R12;
    DM(XFADE_ST_LENW, I3) = R1;            // the wrap: the region length when looping, else 0
    // the read cursors' bounds: the region in a one-shot, the sample in a loop
    R6 = R11 - 1;
    R4 = DM(XFADE_ST_FRAMES, I3);
    R4 = R4 - 1;
    R1 = PASS R1;
    IF NE R6 = PASS R4;
    R1 = PASS R1;
    IF NE R10 = R10 XOR R10;
    DM(XFADE_ST_CLO, I3) = R10;
    DM(XFADE_ST_CHI, I3) = R6;
    // EDGE: a splice's reach (XFADE_GRAIN + 32 samples at the head's rate, (|rate| >> 6) + (|rate| >> 11) frames) before the bound the cursors run to, CHI forward
    // and CLO in reverse: a head past it splices, so that it fades out before it stops at the bound
    // and EDGE2 two reaches before it: a loop's t past EDGE2 would stop at the bound before it fades out
    R0 = DM(XFADE_ST_RATE, I3);
    R4 = ABS R0;
    R12 = LSHIFT R4 BY -11;               // and a block's frames: a splice starts at a block's first sample
    R4 = LSHIFT R4 BY -6;
    R4 = R4 + R12;
    R12 = R6 - R4;
    R13 = R10 + R4;
    R0 = PASS R0;
    IF GE R13 = PASS R12;
    DM(XFADE_ST_EDGE, I3) = R13;
    R4 = R4 + R4;
    R12 = R6 - R4;
    R13 = R10 + R4;
    R0 = PASS R0;
    IF GE R13 = PASS R12;
    DM(XFADE_ST_EDGE2, I3) = R13;
    R0 = DM(XFADE_ST_RATE, I3);
    R1 = LSHIFT R0 BY 16;
    DM(XFADE_ST_RHF, I3) = R1;
    R1 = ASHIFT R0 BY -16;
    DM(XFADE_ST_RHI, I3) = R1;
    R0 = DM(XFADE_ST_RATE_G, I3);
    R1 = LSHIFT R0 BY 16;
    DM(XFADE_ST_RGF, I3) = R1;
    R1 = ASHIFT R0 BY -16;
    DM(XFADE_ST_RGI, I3) = R1;
    R0 = I1;
    DM(XFADE_ST_SAVE_I1, I3) = R0;
    R0 = I5;
    DM(XFADE_ST_SAVE_I5, I3) = R0;
    R4 = 2;
    R6 = 0x40000000;
    R0 = DM(XFADE_ST_BASE_L, I3);
    R7 = LSHIFT R0 BY -27;
    R0 = LSHIFT R0 BY 2;
    COMP(R7, R4);
    IF EQ R0 = R0 + R6;
    I1 = R0;                              // left plane, byte address
    R0 = DM(XFADE_ST_BASE_R, I3);
    R7 = LSHIFT R0 BY -27;
    R0 = LSHIFT R0 BY 2;
    COMP(R7, R4);
    IF EQ R0 = R0 + R6;
    I5 = R0;                              // right plane, byte address
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    I4 = R0;
    R3 = -15;
    R15 = -16;
    R1 = DM(XFADE_ST_INDEX, I3);
    XFADE_ST_CLAMP(R1);
    R2 = DM(XFADE_ST_FRAC, I3);
    R2 = LSHIFT R2 BY 16;
    R10 = DM(XFADE_ST_G_IDX, I3);
    R11 = DM(XFADE_ST_G_FRAC, I3);
    R11 = LSHIFT R11 BY 16;
    R8 = 32;
    NOP; NOP; NOP;
    // A splice starts at a block's first sample (no splice running): when the head is more than XFADE_DRIFT frames off the grid, out of the
    // region or past EDGE in its direction.
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_loop;
    R4 = R1 - R10;
    R4 = ABS R4;
    R6 = XFADE_DRIFT;
    COMP(R4, R6);
    IF GT JUMP _xfade_st_splice;          // the head is more than XFADE_DRIFT frames off the grid
    R4 = DM(XFADE_ST_LO, I3);
    COMP(R1, R4);
    IF LT JUMP _xfade_st_splice;          // or out of the region (a loop's head reads on past the loop)
    R4 = DM(XFADE_ST_HI, I3);
    COMP(R1, R4);
    IF GE JUMP _xfade_st_splice;
    R4 = DM(XFADE_ST_EDGE, I3);
    R6 = R1 - R4;
    R4 = DM(XFADE_ST_RHI, I3);
    R4 = PASS R4;
    IF LT R6 = -R6;
    R6 = PASS R6;
    IF LT JUMP _xfade_st_loop;            // or past EDGE in its direction
_xfade_st_splice:
    CALL _xfade_st_search;                // R7 = where t starts
    DM(XFADE_ST_T_IDX, I3) = R7;
    DM(XFADE_ST_T_FRAC, I3) = R2;          // the head's fraction: t - h is whole frames
    R0 = 1;
    DM(XFADE_ST_SPL, I3) = R0;
_xfade_st_loop:
    R7 = PASS R1;
    XFADE_ST_AT(R2);
    XFADE_ST_READ_L;
    DM(0, I0) = F4;                       // the head, left
    XFADE_ST_READ_R;
    DM(0, I4) = F4;                       // the head, right
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_adv_h;
    // w = (1 - cos(pi x)) / 2, x = (n - 1) / XFADE_GRAIN, as 1/2 + y (b1 + y2 (b3 + y2 (b5 + y2 b7))), y = x - 1/2 (sin to degree 7: error 8e-5)
    R0 = R0 - 1;
    F0 = FLOAT R0;
    R4 = 0x3a800000;                      // 1 / XFADE_GRAIN
    F0 = F0 * F4;                         // x
    R4 = 0x3f000000;                      // 0.5
    F0 = F0 - F4;                         // y
    F6 = F0 * F0;                         // y2
    R13 = 0xbe996966;                     // b7 = -pi^7 / 10080
    F13 = F13 * F6;
    R4 = 0x3fa335e3;                      // b5 = pi^5 / 240
    F13 = F13 + F4;
    F13 = F13 * F6;
    R4 = 0xc0255de7;                      // b3 = -pi^3 / 12
    F13 = F13 + F4;
    F13 = F13 * F6;
    R4 = 0x3fc90fdb;                      // b1 = pi / 2
    F13 = F13 + F4;
    F13 = F13 * F0;
    R4 = 0x3f000000;                      // 0.5
    F0 = F13 + F4;                        // w
    R7 = DM(XFADE_ST_T_IDX, I3);
    R14 = DM(XFADE_ST_T_FRAC, I3);
    XFADE_ST_AT(R14);
    XFADE_ST_READ_L;
    F6 = DM(0, I0);
    F4 = F4 - F6;
    F4 = F4 * F0;
    F4 = F4 + F6;
    DM(0, I0) = F4;                       // h + w (t - h), left
    XFADE_ST_READ_R;
    F6 = DM(0, I4);
    F4 = F4 - F6;
    F4 = F4 * F0;
    F4 = F4 + F6;
    DM(0, I4) = F4;                       // right
    R7 = DM(XFADE_ST_T_IDX, I3);
    R14 = DM(XFADE_ST_T_FRAC, I3);
    R4 = DM(XFADE_ST_RHF, I3);
    R6 = DM(XFADE_ST_RHI, I3);
    R14 = R14 + R4;
    R7 = R7 + R6 + CI;
    XFADE_ST_CLAMP(R7);
    DM(XFADE_ST_T_IDX, I3) = R7;
    DM(XFADE_ST_T_FRAC, I3) = R14;
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = R0 + 1;
    R4 = 1025;                            // XFADE_GRAIN + 1
    COMP(R0, R4);
    IF LT JUMP _xfade_st_spl_on;
    R1 = PASS R7;                         // the splice is complete: the head is t
    R2 = PASS R14;
    R0 = 0;
    DM(XFADE_ST_SPL, I3) = R0;
    JUMP _xfade_st_adv_g;
_xfade_st_spl_on:
    DM(XFADE_ST_SPL, I3) = R0;
_xfade_st_adv_h:
    R4 = DM(XFADE_ST_RHF, I3);
    R6 = DM(XFADE_ST_RHI, I3);
    R2 = R2 + R4;
    R1 = R1 + R6 + CI;
    XFADE_ST_CLAMP(R1);
_xfade_st_adv_g:
    R4 = DM(XFADE_ST_RGF, I3);
    R6 = DM(XFADE_ST_RGI, I3);
    R11 = R11 + R4;
    R10 = R10 + R6 + CI;
    MODIFY(I0, 1) (NW);
    MODIFY(I4, 1) (NW);
    R0 = DM(XFADE_ST_LENW, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_wrap_g;
    R4 = DM(XFADE_ST_LO, I3);
    R6 = DM(XFADE_ST_HI, I3);
    COMP(R10, R4);
    IF LT JUMP _xfade_st_end;
    COMP(R10, R6);
    IF GE JUMP _xfade_st_end;
    JUMP _xfade_st_next;
_xfade_st_wrap_g:
    XFADE_ST_RANGE(R10);
_xfade_st_next:
    R8 = R8 - 1;
    IF NE JUMP _xfade_st_loop;
    JUMP _xfade_st_store;
_xfade_st_end:
    // A one-shot whose grid left the region: the rest of the block is silent and the voice ends (the end ramp fades this block).
    R0 = 1;
    DM(XFADE_ST_DONE, I3) = R0;
    R0 = 0;
    R8 = R8 - 1;
    IF EQ JUMP _xfade_st_store;
_xfade_st_zero:
    DM(0, I0) = R0;
    DM(0, I4) = R0;
    MODIFY(I0, 1) (NW);
    MODIFY(I4, 1) (NW);
    R8 = R8 - 1;
    IF NE JUMP _xfade_st_zero;
_xfade_st_store:
    DM(XFADE_ST_INDEX, I3) = R1;
    R2 = LSHIFT R2 BY -16;
    DM(XFADE_ST_FRAC, I3) = R2;
    DM(XFADE_ST_G_IDX, I3) = R10;
    R11 = LSHIFT R11 BY -16;
    DM(XFADE_ST_G_FRAC, I3) = R11;
    R0 = DM(XFADE_ST_SAVE_I1, I3);
    I1 = R0;
    R0 = DM(XFADE_ST_SAVE_I5, I3);
    I5 = R0;
    NOP; NOP; NOP;
    JUMP _xfade_xf_done;

// The splice search (WSOLA-lite, see XFADE_GRAIN), a subroutine of the stretch loop: R7 = where the splice cursor t starts. The XFADE_SEARCH_POINTS
// samples of the left plane XFADE_SEARCH_GAP frames apart from the head's segment start (the head R1, less XFADE_SEARCH_OFF in reverse,
// clamped into the sample) are taken as floats into state words 50 .. 65; each candidate segment start c = g - off - XFADE_SEARCH_REACH +
// k XFADE_SEARCH_STEP (g = R10, in a loop past EDGE2 one loop length back, k = 0 .. XFADE_SEARCH_COUNT - 1) whose segment lies in the sample gets the sum of the products with them,
// in order (float32); the first largest sum wins, and t = c + off, clamped to [CLO, CHI]. No candidate in the sample: t = g. Keeps R1, R2,
// R3, R10, R11, R15, I0 to I5 (R5, R8, R9, R11 and I0 through state words 45 .. 48 and 68).
_xfade_st_search:
    DM(XFADE_ST_SV_R5, I3) = R5;
    DM(XFADE_ST_SV_R8, I3) = R8;
    DM(XFADE_ST_SV_R9, I3) = R9;
    DM(XFADE_ST_SV_R11, I3) = R11;
    R0 = I0;
    DM(XFADE_ST_SV_I0, I3) = R0;
    R6 = 0;
    R0 = XFADE_SEARCH_OFF;
    R4 = DM(XFADE_ST_RATE, I3);
    R4 = PASS R4;
    IF LT R6 = PASS R0;                   // reverse: the segments end at the cursors
    DM(XFADE_ST_SV_OFF, I3) = R6;
    // the grid as the search sees it: in a loop, a grid past EDGE2 one loop length back (where it is about to wrap), clamped to the
    // cursors' bounds, so that t does not stop at the bound before it has faded in and out
    R13 = PASS R10;
    R0 = DM(XFADE_ST_LENW, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_srch_grid;
    R4 = DM(XFADE_ST_EDGE2, I3);
    R12 = R13 - R4;
    R4 = DM(XFADE_ST_RATE, I3);
    R4 = PASS R4;
    IF LT R12 = -R12;
    R4 = PASS R4;
    IF LT R0 = -R0;
    R12 = PASS R12;
    IF LT JUMP _xfade_srch_grid;
    R13 = R13 - R0;
    XFADE_ST_CLAMP(R13);
    R6 = DM(XFADE_ST_SV_OFF, I3);
_xfade_srch_grid:
    R5 = R13 - R6;                        // the best segment start: the grid's until a candidate wins
    R9 = DM(XFADE_ST_FRAMES, I3);
    R0 = XFADE_SEARCH_OFF;
    R0 = R0 + 1;
    R9 = R9 - R0;                         // the last segment start in the sample
    R9 = PASS R9;
    IF LT JUMP _xfade_srch_done;          // a sample shorter than a segment: t = g
    R12 = R1 - R6;
    R0 = 0;
    R12 = MAX(R12, R0);
    R12 = MIN(R12, R9);                   // the head's segment start
    R0 = I3;
    R4 = XFADE_ST_REF_BYTES;
    R0 = R0 + R4;
    I0 = R0;                              // state word 50 (a byte address, as I3)
    R6 = XFADE_SEARCH_GAP;
    NOP; NOP; NOP;
    LCNTR = XFADE_SEARCH_POINTS, DO _xfade_srch_ref UNTIL LCE;
        M4 = R12;
        R4 = DM(M4, I1) (SWSE);
        F4 = FLOAT R4;
        DM(I0, M6) = F4;
_xfade_srch_ref: R12 = R12 + R6;
    MODIFY(I0, -XFADE_SEARCH_POINTS) (NW);
    R8 = 0xff800000;                      // the best sum: -inf
    R0 = XFADE_SEARCH_REACH;
    R13 = R5 - R0;                        // the first candidate
    R14 = XFADE_SEARCH_COUNT;
_xfade_srch_cand:
    R13 = PASS R13;
    IF LT JUMP _xfade_srch_next;
    COMP(R13, R9);
    IF GT JUMP _xfade_srch_next;
    R7 = PASS R13;
    R12 = 0;
    R11 = 0;                              // the product of the point before (none: 0, so the sum runs 0 + p0 + p1 + ...)
    LCNTR = XFADE_SEARCH_POINTS, DO _xfade_srch_pt UNTIL LCE;
        M4 = R7;
        R4 = DM(M4, I1) (SWSE);
        F4 = FLOAT R4, F0 = DM(I0, M6);
        F11 = F0 * F4, F12 = F11 + F12;
_xfade_srch_pt: R7 = R7 + R6;
    F12 = F11 + F12;
    MODIFY(I0, -XFADE_SEARCH_POINTS) (NW);
    COMP(F12, F8);
    IF LE JUMP _xfade_srch_next;
    R8 = PASS R12;
    R5 = PASS R13;
_xfade_srch_next:
    R0 = XFADE_SEARCH_STEP;
    R13 = R13 + R0;
    R14 = R14 - 1;
    IF NE JUMP _xfade_srch_cand;
_xfade_srch_done:
    R6 = DM(XFADE_ST_SV_OFF, I3);
    R7 = R5 + R6;
    XFADE_ST_CLAMP(R7);
    R5 = DM(XFADE_ST_SV_R5, I3);
    R8 = DM(XFADE_ST_SV_R8, I3);
    R9 = DM(XFADE_ST_SV_R9, I3);
    R11 = DM(XFADE_ST_SV_R11, I3);
    R0 = DM(XFADE_ST_SV_I0, I3);
    I0 = R0;
    NOP; NOP; NOP;
    RTS;

_xfade_xf_done:
    R0 = DM(XFADE_ST_STOCK, I3);           // a stock slot holds no pool entry
    R0 = PASS R0;
    IF NE JUMP _xfade_render_unbound;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _xfade_render_release_fault, _xfade_render_released);
_xfade_render_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_xfade_render_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
_xfade_render_unbound:
    // Level and end ramp (dsp/dynamics/gain_ramp.inc). Every block gets the gain of the stock one-shot, DK_SAMPLE_STOCK_GAIN (0.4045, the DC gain of the
    // stock interpolator). In the block where the voice becomes done, the gain also falls by G / 31 per sample, as the stock end ramp does
    // (finding 06, stock sample reader), so the sample does not end with a click: one block long, later blocks are silent.
    // The pair [start, step] is state words 9, 10. A voice that was already done before the block is silent: nothing to shape.
    R9 = PASS R9;
    IF EQ JUMP _xfade_render_unforced;
    R0 = 1;
    DM(XFADE_ST_DONE, I3) = R0;            // the cursor left the live range: this block is the last
_xfade_render_unforced:
    R5 = PASS R5;
    IF NE JUMP _xfade_render_faded;        // done before this block
    R1 = DM(XFADE_ST_DONE, I3);            // done now
    R2 = 0x3c55c8e7;                      // G / 31 = 0.4045 / 31 = 0.013048387 (float32)
    R0 = 0;                               // step 0: a constant gain
    R1 = PASS R1;
    IF NE R0 = PASS R2;                   // the ending block: the end ramp
    R1 = DK_SAMPLE_STOCK_GAIN;
    DM(XFADE_ST_GAIN_START, I3) = R1;
    DM(XFADE_ST_GAIN_STEP, I3) = R0;
    R4 = DM(DK_IN_W_OUT, I2);
    R8 = DM(DK_IN_W_OUT_R, I2);
    R12 = I3;
    R0 = XFADE_ST_GAIN_START_BYTES;        // word 9 is 36 bytes on
    R12 = R12 + R0;
    MODIFY(I7, -1) (NW);                  // one word for DK_CALL's second store, as above
    DK_CALL(_dk_gain_ramp_stereo, _xfade_after_gain);
    MODIFY(I7, 1) (NW);
_xfade_render_faded:
#ifdef XFADE_PLAYHEAD
    // The playhead for page 2 (the track word, dsp/contract/dk_track_word.inc): the cursor's fraction of the sample (Q24) + 1 while the voice
    // plays, the grid's while stretching.
    // A done voice stores nothing: the link's tail clears the word every block. Nor does a second note's playhead.
    R0 = DM(XFADE_ST_SHADOW, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_render_status;
    R0 = DM(XFADE_ST_DONE, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_render_status;
    R1 = DM(XFADE_ST_INDEX, I3);
    R0 = DM(XFADE_ST_STRETCH, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_render_head;
    R1 = DM(XFADE_ST_G_IDX, I3);
_xfade_render_head:
    // the playhead as a fraction of the sample, Q24, + 1: the page scales it by the frames it knows (a stock slot's frames are the DSP's)
    F1 = FLOAT R1;
    R0 = DM(XFADE_ST_FRAMES, I3);
    F0 = FLOAT R0;
    R3 = 0x40000000;                      // 2.0
    DK_DIV(F1, F1, F0, F3, F4, F5);
    R0 = 0x4b800000;                      // 2^24
    F1 = F1 * F0;
    R1 = FIX F1;
    R1 = R1 + 1;
    R2 = DM(DK_IN_W_TRACK, I2);
    DK_TRACK_WORD_STORE(I4, R2, R1, R3);
#endif
_xfade_render_status:
    R0 = DM(XFADE_ST_DONE, I3);            // done: DK_DONE (1) or DK_OK (0)
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    R2 = DM(XFADE_ST_SHADOW, I3);
    R2 = PASS R2;
    IF NE JUMP _xfade_render_return;
    R1 = I3;                              // the second note's entry for core/voice-pool's PARA
    DK_PARA_OFFER(_xfade_note2, R1, R2);
    // A first note that ended keeps its voice while a second note sounds (the dispatch calls the second note only after DK_OK and ends
    // the voice on DK_DONE): DK_OK while a playhead of the second note sounds and the second note was called in the last block.
    R1 = DM(XFADE_ST_DONE, I3);
    R1 = PASS R1;
    IF EQ JUMP _xfade_render_return;
    R1 = DM(XFADE_N2_PREV, I3);
    R1 = PASS R1;
    IF EQ JUMP _xfade_render_return;
    R1 = DM(XFADE_N2_LIVE0, I3);
    R2 = DM(XFADE_N2_LIVE1, I3);
    R1 = R1 OR R2;
    R2 = DK_STEREO;
    IF NE R0 = PASS R2;
_xfade_render_return:
    I13 = DM(XFADE_ST_RET, I3);
    NOP; NOP; NOP;
    JUMP (M13, I13);
_xfade_render_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_xfade_render_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R1 = DM(DK_IN_W_OUT, I2);             // a silent block on both outputs, the voice ends
    I0 = R1;
    R1 = DM(DK_IN_W_OUT_R, I2);
    I4 = R1;
    R0 = 0;
    NOP; NOP; NOP;
    LCNTR = 32, DO _xfade_zero UNTIL LCE;
        DM(I4, M6) = R0;
_xfade_zero: DM(I0, M6) = R0;
    R0 = 1;
    DM(XFADE_ST_DONE, I3) = R0;
    I13 = DM(XFADE_ST_RET, I3);
    R0 = DK_DONE;
    R1 = DK_STEREO;
    R0 = R0 OR R1;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_xfade_note_on:
    I3 = R4;                              // the state (cleared by the adapter)
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    NOP; NOP; NOP;
    R0 = 1;
    DM(XFADE_ST_DONE, I3) = R0;            // done until the sample is bound and acquired
#ifdef XFADE_STOCK_SAMPLE
    // The track's stock SAMP (knob D, dk_page_bind_stock DK_PAGE_STOCK_SAMPLE): the sample slot of this note, p-locks and the LFO included,
    // latched here as the stock one-shot latches it at the trig. A slot plays from the stock pool (src/dsp/stock_sample.inc); OFF (0) falls
    // back to the module pool's entry 0, which only the rig fills (on the device it is empty: OFF is silent, as stock).
    XFADE_STOCK_SLOT;                      // R0 = the slot, 0 .. 0x3ff; I4 is the parameter words again
    R0 = PASS R0;
    IF EQ JUMP _xfade_note_pool;
    XFADE_STOCK_BIND(_xfade_note_return);  // the state's frames, rate, planes and XFADE_ST_STOCK; an empty slot stays done
    R0 = DM(XFADE_ST_FRAMES, I3);
    JUMP _xfade_note_frames;
_xfade_note_pool:
#endif
    R0 = 0;                                // the module pool's entry 0 (the rig's sample)
    DM(XFADE_ST_POOL, I3) = R0;
    XFADE_TRACK_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _xfade_note_denied, _xfade_note_fault);
    DK_SAMPLE_POOL_LATCH_EPOCH(I5, I3, XFADE_ST_EPOCH, R0, R1, _xfade_note_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(DK_SAMPLE_POOL_W_FRAMES, I5);      // frames
    DM(XFADE_ST_FRAMES, I3) = R0;          // kept for the live START and END
    R1 = DM(DK_SAMPLE_POOL_W_RATE, I5);        // source rate
    R2 = DM(DK_SAMPLE_POOL_W_CHANNELS, I5);    // channels
    R3 = DM(DK_SAMPLE_POOL_W_FMT, I5);         // fmt
    R9 = DM(DK_SAMPLE_POOL_W_BASE_L, I5);      // base_l
    R10 = DM(DK_SAMPLE_POOL_W_BASE_R, I5);     // base_r
    DM(XFADE_ST_BASE_L, I3) = R9;
    DM(XFADE_ST_RATE_HZ, I3) = R1;
    R1 = 1;
    COMP(R2, R1);
    IF EQ R10 = PASS R9;                  // mono: both outputs read the one plane
    DM(XFADE_ST_BASE_R, I3) = R10;
    R1 = 1;                               // DK_SAMPLE_POOL_FMT_PCM16
    COMP(R3, R1);
    IF NE JUMP _xfade_note_release;       // not PCM16: stay done
_xfade_note_frames:
    XFADE_START_END_FRAMES;                // R2 = start frame, R3 = end frame (frames in R0)
    DM(XFADE_ST_START, I3) = R2;
    DM(XFADE_ST_END, I3) = R3;
    COMP(R2, R3);
    IF GE JUMP _xfade_note_release;       // empty: stay done
    DM(XFADE_ST_INDEX, I3) = R2;           // forward: the first frame is START
    R0 = DM(XFADE_P_PLAY, I4);             // PLAY word
    R0 = LSHIFT R0 BY -8;                 // mode: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (SPEED does not change the first frame)
    R1 = 3;
    R0 = R0 AND R1;
    R1 = 1;
    COMP(R0, R1);
    IF GT JUMP _xfade_note_forward;
    R0 = R3 - 1;
    DM(XFADE_ST_INDEX, I3) = R0;           // reverse (REV, REV.L): the first frame is END - 1
_xfade_note_forward:
    R0 = DM(XFADE_ST_INDEX, I3);
    DM(XFADE_ST_G_IDX, I3) = R0;           // the stretch grid starts at the first frame (fractions are 0)
    R0 = 0;
    DM(XFADE_ST_DONE, I3) = R0;                      // playing
_xfade_note_release:
    R0 = DM(XFADE_ST_STOCK, I3);           // a stock slot acquired nothing
    R0 = PASS R0;
    IF NE JUMP _xfade_note_return;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _xfade_note_release_fault, _xfade_note_released);
_xfade_note_release_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_xfade_note_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    JUMP _xfade_note_return;
_xfade_note_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_xfade_note_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
_xfade_note_return:
    R0 = 0;
    NOP;
    JUMP (M13, I13);

// ---- the second note of a voice (PARA, the device-test build) ----------------------------------------------------------------------
// sdk/dsp/contract/dk_para.inc: the machines dispatch calls this after `_xfade_render` returned DK_OK with the offer, in the same block,
// the way it calls render (I13 = the return address, JUMP, M13 = 0; it returns with JUMP (M13, I13) and R0 = 0):
//   R4   the voice state that render got (its first block, the first note)
//   R8   the note, five words: 0 the generation (not 0; a new value starts the note), 1 the pitch (semitones << 8, as dk_voice_in.pitch),
//        2 the gain (float32, velocity / 32512; 0 in the note's last block: it fades out), 3 and 4 unused
//   R12  the block the first note was written to (the voice's out; out_r is in the dk_voice_in render saved)
// The second note is a second playhead of the voice: `_xfade_render` itself on one of the two playhead blocks of the state, with the
// note's pitch, the block's parameter words (the voice's sample, PLAY, STRT, LEN, XFD and SPEED, so the same crossfaded loop and
// stretch) and a scratch output pair, then mixed into the voice's block (before its filter) with a gain that ramps over the block to
// the note's gain against the first note's (XFADE_N2_REL). A new note starts its playhead with `_xfade_note_on` (the first frame as the
// first note's) and ramps up from 0; the playhead it replaces ramps to 0 in the same block, so a replacement does not click.
// Registers: as render (the clobber class of sdk/dsp/REGISTERS.md).
_xfade_note2:
    I3 = R4;
    I2 = R8;
    R0 = I13;
    NOP; NOP;
    DM(XFADE_N2_RET, I3) = R0;
    R0 = 1;
    DM(XFADE_N2_CALLED, I3) = R0;
    R0 = I3;
    DM(_xfade_n2cx) = R0;                 // the voice state across the renders below
    R0 = DM(1, I2);
    DM(XFADE_N2_PITCH, I3) = R0;
    // The gain against the first note's. The voice's level follows the first note's velocity on the stock curve (40 dB from 1 to 127, linear
    // in dB, measured: tests/xfade-pool.device.test.ts), so the second note is 10^((v2 - v1) / 63) of it, at most 16 (24 dB: the guard's bound
    // stays far); a gain of 0 (the note's last block) stays 0.
    R0 = DM(XFADE_ST_SV_IN, I3);
    I4 = R0;
    F2 = DM(2, I2);
    NOP; NOP;
    F2 = PASS F2;
    IF EQ JUMP _xfade_n2_gain;
    R1 = 0x42fe0000;                      // 127.0: v2
    F2 = F2 * F1;
    R0 = DM(DK_IN_W_VELOCITY, I4);
    F0 = FLOAT R0;
    R1 = 0x3b800000;                      // 1 / 256: v1
    F0 = F0 * F1;
    F0 = F2 - F0;
    R1 = 0x3d57fa62;                      // log2(10) / 63
    F0 = F0 * F1;
    R1 = 0x40800000;                      // 4.0: at most 16
    F0 = MIN(F0, F1);
    R1 = 0xc2000000;                      // -32.0
    F0 = MAX(F0, F1);
    CALL _dv_exp2;                        // (R0 to R3)
    F2 = PASS F0;
_xfade_n2_gain:
    DM(XFADE_N2_TGT, I3) = F2;
    R0 = DM(0, I2);                       // the generation
    R1 = DM(XFADE_N2_GEN, I3);
    COMP(R0, R1);
    IF EQ JUMP _xfade_n2_cur;
    DM(XFADE_N2_GEN, I3) = R0;
    // A new note: the playhead that sounds fades out in this block, the other one starts.
    R1 = DM(XFADE_N2_CUR, I3);
    R5 = XFADE_ST_BYTES;
    R6 = XFADE_ST_BYTES2;
    R1 = PASS R1;
    IF NE R5 = PASS R6;
    R4 = I3;
    R4 = R4 + R5;
    I1 = R4;                              // the playhead that sounds
    R2 = R1 + 1;
    NOP; NOP;
    R3 = DM(XFADE_ST_N2_LIVE, I1);
    R3 = PASS R3;
    IF EQ R2 = PASS R3;
    DM(XFADE_N2_FADE, I3) = R2;           // 0, or the playhead that fades out + 1
    R2 = 1;
    R1 = R1 XOR R2;
    DM(XFADE_N2_CUR, I3) = R1;
    R5 = XFADE_ST_BYTES;
    R1 = PASS R1;
    IF NE R5 = PASS R6;
    R4 = I3;
    R4 = R4 + R5;                         // the new playhead's state: cleared, then the note-on of the first note's sample
    I1 = R4;
    R0 = 0;
    NOP; NOP;
    LCNTR = XFADE_ST_WORDS, DO _xfade_n2_clr UNTIL LCE;
_xfade_n2_clr: DM(I1, M6) = R0;
    R8 = DM(XFADE_ST_SV_IN, I3);
    R12 = DM(XFADE_ST_SV_PAR, I3);
    I13 = _xfade_n2_onback;
    JUMP _xfade_note_on;
_xfade_n2_onback:
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    NOP; NOP; NOP;
    R1 = DM(XFADE_N2_CUR, I3);
    CALL _xfade_n2_ptr;                   // I1 = the playhead's state
    R0 = 1;
    DM(XFADE_ST_SHADOW, I1) = R0;
    R0 = DM(XFADE_ST_DONE, I1);           // 0 playing, 1 the note-on found nothing to play
    R2 = 1;
    R0 = R0 XOR R2;
    DM(XFADE_ST_N2_LIVE, I1) = R0;
    R0 = 0;
    DM(XFADE_ST_N2_GAIN, I1) = R0;
_xfade_n2_cur:
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    NOP; NOP; NOP;
    R1 = DM(XFADE_N2_CUR, I3);
    R2 = DM(XFADE_N2_TGT, I3);
    CALL _xfade_n2_play;
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    NOP; NOP; NOP;
    R1 = DM(XFADE_N2_FADE, I3);
    R1 = PASS R1;
    IF EQ JUMP _xfade_n2_out;
    R0 = 0;
    DM(XFADE_N2_FADE, I3) = R0;
    R1 = R1 - 1;
    R2 = 0;                               // the replaced playhead: to 0 over this block
    CALL _xfade_n2_play;                  // (a playhead whose gain reaches 0 is silent from then on)
_xfade_n2_out:
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    NOP; NOP; NOP;
    I13 = DM(XFADE_N2_RET, I3);
    R0 = 0;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// R1 = a playhead (0, 1): I1 = its state (the voice state in _xfade_n2cx), ready to use. Clobbers R0, R4, R5, R6.
_xfade_n2_ptr:
    R5 = XFADE_ST_BYTES;
    R6 = XFADE_ST_BYTES2;
    R1 = PASS R1;
    IF NE R5 = PASS R6;
    R4 = DM(_xfade_n2cx);
    R4 = R4 + R5;
    I1 = R4;
    NOP; NOP; NOP;
    RTS;

// One playhead of the second note: R1 = the playhead (0, 1), F2 = its gain at the end of this block. A playhead that sounds renders 32
// samples into the scratch pair and adds them to the voice's out and out_r, the gain ramping from its last value. Clobbers everything
// but the pinned registers.
_xfade_n2_play:
    DM(_xfade_n2cx + 4) = R1;
    DM(_xfade_n2cx + 8) = R2;
    CALL _xfade_n2_ptr;
    R0 = DM(XFADE_ST_N2_LIVE, I1);
    R0 = PASS R0;
    IF EQ RTS;
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    NOP; NOP; NOP;
    R0 = DM(XFADE_ST_SV_IN, I3);          // the voice input of the block, with the note's pitch and the scratch outputs
    I0 = R0;
    I5 = _xfade_in2;
    NOP; NOP; NOP;
    LCNTR = DK_IN_WORDS, DO _xfade_n2_in UNTIL LCE;
        R0 = DM(I0, M6);
_xfade_n2_in: DM(I5, M6) = R0;
    R0 = DM(XFADE_N2_PITCH, I3);
    DM(_xfade_in2 + DK_IN_PITCH) = R0;
    R0 = _xfade_n2buf;
    DM(_xfade_in2 + DK_IN_OUT) = R0;
    R1 = 128;
    R0 = R0 + R1;
    DM(_xfade_in2 + DK_IN_OUT_R) = R0;
    R12 = DM(XFADE_ST_SV_PAR, I3);
    R8 = _xfade_in2;
    R4 = I1;
    I13 = _xfade_n2_back;
    JUMP _xfade_render;
_xfade_n2_back:
    R1 = DM(_xfade_n2cx + 4);
    R3 = PASS R0;                         // the playhead's status
    CALL _xfade_n2_ptr;
    R0 = DM(_xfade_n2cx);
    I3 = R0;
    R1 = DK_DONE;
    R3 = R3 AND R1;
    IF EQ JUMP _xfade_n2_alive;
    R1 = 0;
    DM(XFADE_ST_N2_LIVE, I1) = R1;        // ended (its end ramp faded this block): silent from the next block
_xfade_n2_alive:
    F8 = DM(XFADE_ST_N2_GAIN, I1);
    F9 = DM(_xfade_n2cx + 8);
    DM(XFADE_ST_N2_GAIN, I1) = F9;
    F9 = PASS F9;
    IF NE JUMP _xfade_n2_ramp;
    R1 = 0;
    DM(XFADE_ST_N2_LIVE, I1) = R1;        // faded out in this block (the note's last, or the one it replaced)
_xfade_n2_ramp:
    F9 = F9 - F8;
    R10 = 0x3d000000;                     // 1 / 32
    F9 = F9 * F10;                        // the gain's step
    R0 = DM(XFADE_ST_SV_IN, I3);
    I2 = R0;
    I5 = _xfade_n2buf;
    I1 = _xfade_n2buf + 128;
    NOP; NOP;
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    I4 = R0;
    NOP; NOP; NOP;
    LCNTR = 32, DO _xfade_n2_mix UNTIL LCE;
        F8 = F8 + F9;
        F4 = DM(I5, M6);
        F4 = F4 * F8;
        F6 = DM(0, I0);
        F6 = F6 + F4;
        DM(I0, M6) = F6;
        F4 = DM(I1, M6);
        F4 = F4 * F8;
        F6 = DM(0, I4);
        F6 = F6 + F4;
_xfade_n2_mix: DM(I4, M6) = F6;
    RTS;

.SECTION/DM seg_dmda;
// The pool table (<dk/sample/pool.h>): the runtime fills the records and moves the control words; the module only reads them.
.PKDATA _xfade_sample_rec, 512;                 // 16 dk_sample_pool_entry records of 8 words, one for each pool index
.PKDATA _xfade_sample_ctl, 256;                 // 16 control sets of 4 words: closed, count, fault, reserved
// PARA scratch, written and read inside one call of `_xfade_note2`: the playhead's output pair, its dk_voice_in, 0 the voice state,
// 1 the playhead, 2 its gain target.
.PKBSS _xfade_n2buf, 256;
.PKBSS _xfade_in2, DK_IN_BYTES;
.PKBSS _xfade_n2cx, 16;
// dk_machine_desc: magic, contract (machine contract 1.2: stereo), n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _xfade_desc;
.VAR _xfade_desc = DK_MAGIC;
.VAR _xfade_desc1 = 257;                  // DK_MACHINE_V1 | DK_MACHINE_STEREO (an expression is not accepted here)
.VAR _xfade_desc2 = XFADE_P_COUNT;
.VAR _xfade_desc3 = DK_MAX_VOICES;
.VAR _xfade_desc4 = XFADE_VOICE_BYTES;          // the first note and the second note's two playheads (PARA)
.VAR _xfade_desc5 = XFADE_ST_BYTES;             // a note-on clears the first note's block
.VAR _xfade_desc6 = 3;
.VAR _xfade_desc7 = 192;
