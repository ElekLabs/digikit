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
// 26 .. 40, 44 .. 68 and 76 .. 113 the stretch; 41 .. 43 the loop cycle: the mode it latched, the wrap target taken, a wrap since it started): the word indices are the XFADE_ST_* defines below. Words 0 .. 5 are the cursor of the kernel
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
#include "speed.inc"
#include "env.inc"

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
// the stretch (words 21 to 23 are the crossfade pass's and 42 and 43 the loop cycle's when not stretching: a cycle starts over after a stretch)
#define XFADE_ST_CLS 21
#define XFADE_ST_HP0 22
#define XFADE_ST_WMODE 23
#define XFADE_ST_ENVP 42
#define XFADE_ST_ENVAP 43
#define XFADE_ST_L1 45
#define XFADE_ST_INVL 46
#define XFADE_ST_LIFT 47
#define XFADE_ST_ADD 48
#define XFADE_ST_SCAN 49
#define XFADE_ST_VALID 50
#define XFADE_ST_REFR 51
#define XFADE_ST_ENV 52
#define XFADE_ST_ENVA 53
#define XFADE_ST_EPREV 54
#define XFADE_ST_APREV 55
#define XFADE_ST_QN 56
#define XFADE_ST_Q0 57
#define XFADE_ST_Q1 58
#define XFADE_ST_Q2 59
#define XFADE_ST_Q3 60
#define XFADE_ST_P 61
#define XFADE_ST_HOLD 62
#define XFADE_ST_STAGE 63
#define XFADE_ST_WSYNC 64
#define XFADE_ST_CB 65
#define XFADE_ST_CMIN 66
#define XFADE_ST_CMAX 67
#define XFADE_ST_TS 68
#define XFADE_ST_SHADOW 69
#define XFADE_ST_SV_IN 70
#define XFADE_ST_SV_PAR 71
#define XFADE_ST_N2_GAIN 72
#define XFADE_ST_N2_LIVE 73
#define XFADE_ST_STOCK 74
// the detector's ring (the last 8 hops' own sums) and the slow detector; the reversed one-shot's end; the wait after a search that found the head
#define XFADE_ST_HC 76
#define XFADE_ST_S8E 77
#define XFADE_ST_S8A 78
#define XFADE_ST_SDE 79
#define XFADE_ST_SDA 80
#define XFADE_ST_SE0 81
#define XFADE_ST_SA0 82
#define XFADE_ST_SE1 83
#define XFADE_ST_SA1 84
#define XFADE_ST_ENDM 85
#define XFADE_ST_SWAIT 86
#define XFADE_ST_PERC 87
#define XFADE_ST_RING 88
// the onset map (see _xfade_map): the note's sample slot, the directory word the voice last saw, 1 while the onsets come from the map,
// the feeder's cursor into the list and the SCAN (and direction) it belongs to, 1 for a queue that starts over; the wait at a sync
// point: 1 while the head waits, the output's level (0 full, 1 half, 2 silent) at the end and at the start of the block
#define XFADE_ST_SLOT 104
#define XFADE_ST_MAPW 105
#define XFADE_ST_MAPPED 106
#define XFADE_ST_MI 107
#define XFADE_ST_MSCAN 108
#define XFADE_ST_RST 109
#define XFADE_ST_PARK 110
#define XFADE_ST_DK 111
#define XFADE_ST_DK0 112
// Byte offsets of the state words that the kernels take as pointers (4 bytes for each word).
#define XFADE_ST_BASE_L_BYTES 28
#define XFADE_ST_GAIN_START_BYTES 36
#define XFADE_ST_OUT_L_BYTES 64
#ifndef XFADE_ENV
#define XFADE_ST_WORDS 114
#define XFADE_ST_BYTES 456
#define XFADE_ST_BYTES2 912
#endif
#ifdef XFADE_ENV
// The envelope gain (src/dsp/env.inc; the model's `env`): three level windows of 27 words (the next hop's frame, the hops, their sum,
// 24 slots) for the head, the grid and a splice's t; the gain - 1 at the block's end and at its start; the last onset the gain
// saw; not 0 when a splice ended (t's window is the head's); the hops t's window still fills.
#define XFADE_ST_EV_H 114
#define XFADE_ST_EV_HC 115
#define XFADE_ST_EV_HS 116
#define XFADE_ST_EV_G 141
#define XFADE_ST_EV_GC 142
#define XFADE_ST_EV_GS 143
#define XFADE_ST_EV_T 168
#define XFADE_ST_EV_TC 169
#define XFADE_ST_EV_TS 170
#define XFADE_ST_EV_EG 195
#define XFADE_ST_EV_EG0 196
#define XFADE_ST_EV_P 197
#define XFADE_ST_EV_MOVE 198
#define XFADE_ST_EV_FILL 199
#define XFADE_EV_WIN 27
#define XFADE_EV_RING 24
#define XFADE_EV_RING2 48
#define XFADE_EV_HOP 64
#define XFADE_EV_PTS 8
#define XFADE_EV_GAP 8
#define XFADE_EV_HOPS 3
#define XFADE_EV_FILLS 8
#define XFADE_EV_JUMP 512
#define XFADE_EV_NEAR 128
#define XFADE_EV_FULL 256
#define XFADE_ST_WORDS 200
#define XFADE_ST_BYTES 800
#define XFADE_ST_BYTES2 1600
#endif

// PARA (core/voice-pool, the device-test build: sdk/dsp/contract/dk_para.inc). A voice's state is three blocks of XFADE_ST_BYTES (the
// first note, then two playheads of the second note: one sounds, the other fades out in the block a new second note takes its place),
// then the control words XFADE_N2_* (word indices from the voice's state). Only the first block is cleared at a note-on. Words 69 .. 73
// of a block: 69 = 1 in a second note's playhead (no playhead store, no offer), 70 and 71 the dk_voice_in and the parameter words of the
// block (the second note reads them: the dispatch calls it right after the render), 72 the playhead's gain at the end of the last block,
// 73 = 1 while it sounds.
#ifndef XFADE_ENV
#define XFADE_N2_CTL 342
#define XFADE_N2_GEN 342
#define XFADE_N2_CUR 343
#define XFADE_N2_FADE 344
#define XFADE_N2_CALLED 345
#define XFADE_N2_PREV 346
#define XFADE_N2_RET 347
#define XFADE_N2_TGT 348
#define XFADE_N2_PITCH 349
#define XFADE_N2_LIVE0 187
#define XFADE_N2_LIVE1 301
#define XFADE_VOICE_BYTES 1400
#endif
#ifdef XFADE_ENV
#define XFADE_N2_CTL 600
#define XFADE_N2_GEN 600
#define XFADE_N2_CUR 601
#define XFADE_N2_FADE 602
#define XFADE_N2_CALLED 603
#define XFADE_N2_PREV 604
#define XFADE_N2_RET 605
#define XFADE_N2_TGT 606
#define XFADE_N2_PITCH 607
#define XFADE_N2_LIVE0 273
#define XFADE_N2_LIVE1 473
#define XFADE_VOICE_BYTES 2432
#endif

// Time stretch (SPEED not 0; README "Time stretch", the model is tests/xfade_model.py `stretch`, which this follows step by step). The grid
// cursor and the read head that splices back to it are after capicola's Granule (github.com/heavylight-industries/capicola, lib/Granule.h,
// AGPL-3.0). A grid cursor g runs at the sample's own speed times 2^(SPEED / 32) and is the time; a read head h runs at the pitched rate and plays. A splice
// fades a new head t in over L samples with the raised cosine w = (1 - cos(pi x)) / 2 while h fades out, then h = t. Three things start one:
//   an onset (a detector reads hops of both planes ahead of the cursors and queues the starts of sudden rises, and of slower ones
//     that last: a soft note start under ringing notes; forward, a sudden rise is placed at its first loud point, 4 frames apart):
//     when the grid is 64 to 96 samples before it, t starts as many samples of head frames before it (64 at least), so every hit
//     plays once, from its attack, on time. In reverse (REV, REV.L) the detector finds where the level
//     drops as it scans down (an attack's first frame), and t starts 768 samples of head frames above it when the grid is 768
//     samples before it, over 256 samples: the hit's body plays to its cut in one piece, and the cut is on time;
//   a loop's wrap: the same to the loop's entry, over 256, 512 or 1024 samples by XFD, when the loop starts on an attack, else the
//     search below around the grid one loop back, which joins the loop's end to its start in phase. XFADE_ST_WSYNC follows it, so that
//     a wrap is spliced once whatever SPEED does meanwhile: 0 none, 1 spliced and the grid still before the bound (a grid that is
//     not at the bound when the head reaches the entry slowed down: it wraps there, with the head), 2 the grid has wrapped (0 once it
//     is clear of the bound; a search's wrap starts here), 3 the grid wrapped with no splice (another one ran while it sped up): the
//     wrap's splice starts at once. A wrap that is late for its splice waits and takes an onset's, 64 samples;
//   a head too far from the grid (or about to pass the next onset or the region's end before the grid): a search over two blocks picks
//     the start near the grid whose audio correlates best with what the head plays next (coarse: XFADE_CO_N starts 16 frames apart,
//     XFADE_CO_PTS points 16 frames apart, normalised by a running energy; fine: 17 starts a frame apart), inside the window between the
//     last onset and the next one, and the third block starts a splice of 256, 512 or 1024 samples by the correlation (class 0 .. 3),
//     with the power lift 1 + lift (1 - w) w of that class. The searches read the mean of the two planes. A search that finds the
//     head itself starts no splice.
// The work words of one block (not kept between blocks) are in _xfade_wv and _xfade_ws.
//
// XFADE_ENV (src/dsp/env.inc; off in the main build, which is the same bytes as without it): the envelope gain. The head's level
// follows the level at the grid, so a tail fades over the stretched time instead of in steps at the splices. It changes the
// character (tails scale with time; a slowed sample's room is lifted up to 12 dB). Forward only. See _xfade_st_go; the gain is
// a ramp in the block's gain ramp (_xfade_render_unforced). A voice's state grows by 86 words a block.
//
// The onset map (tests/xfade_map.py is the scan, src/map_scan.c runs it on the ColdFire; the model's `map`). `_xfade_map` is the
// module's first bss: 1024 directory words, one for each sample slot (0: the pool's entry 0, the rig's), then XFADE_MAP_HEAP heap
// words. The ColdFire writes a slot's list into the heap and its directory word last. A directory word is
// 0x5a << 24 | generation << 14 | the heap word of the list (no other top byte is a map), and the directory is read only once the
// ColdFire has cleared it and says so in page word XFADE_PW_MAPS of the track (bss holds anything before the first write); the list is: the frames it covers, the number of onsets, the onsets (frame | strength << 28), ascending. Every block a
// voice reads its slot's word: while it is a map and the head and the grid are inside the covered frames, the queue is fed from the
// list (_xfade_fd) and the detector does not run; a change either way starts the queue over from the cursors. With the map an
// onset is taken 64 + 48 samples before it (the attack is on the grid whatever the hop), a head that reaches the next sync point
// long before the grid waits there in silence (_xfade_st_parkq: a close pair keeps its second hit on the grid; not in the
// XFADE_ENV build), a head past the next onset makes it the last one, and a search with no room between two onsets does not start.
#define XFADE_DRIFT 1024
#define XFADE_HOLD 64
#define XFADE_GUARD 512
#define XFADE_TOL 64
#define XFADE_HOP 64
#define XFADE_HOPS 4
#define XFADE_REFR 16
#define XFADE_FLOOR 2048
#define XFADE_SELFWAIT 8
#define XFADE_CO_PTS 32
#define XFADE_CO_N 61
#define XFADE_CO_BUF 92
#define XFADE_CO_OFF 496
#define XFADE_CO_LAST 497
#define XFADE_FI_OFF 248
#define XFADE_FI_LAST 249
// byte offsets in _xfade_wv
#define XW_ARH 0
#define XW_ARG 4
#define XW_HI 8
#define XW_GI 12
#define XW_ENTRY 16
#define XW_BOUND 20
#define XW_COARSE 24
#define XW_LW 28
#define XW_LWSH 32
#define XW_LWINV 36
#define XW_ET 40
#define XW_T0 44
#define XW_T1 48
#define XW_T2 52
#define XW_OWED 56
#define XW_HOP 60
#define XW_E1 64
#define XW_A1 68
#define XW_ATT 72
#define XW_BUSY 76
#define XW_RTI 80
#define XW_MOFF 84
#define XW_WASPK 88
#define XFADE_MAP_DIR 1024
#define XFADE_MAP_HEAP 16384
#define XFADE_MAP_MAGIC 0x5a
#define XFADE_MAP_LEAD 8192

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
    R1 = XFADE_SPEED_SYNC * 256;
    COMP(R9, R1);
    IF GE JUMP _xfade_render_synced;      // a bar length (src/dsp/speed.inc)
    R1 = 0x4000;
    R9 = R9 - R1;
    R0 = 0;
    R1 = 1;
    R2 = 0x80;
    R2 = R9 + R2;
    R2 = ASHIFT R2 BY -8;                 // the shown unit: 0 is -0x80 .. 0x7f
    R2 = PASS R2;
    IF NE R0 = PASS R1;                   // shown 0 (within half a unit): no stretch
    DM(XFADE_ST_STRETCH, I3) = R0;
    R0 = PASS R0;
    IF EQ JUMP _xfade_render_unstretched;  // no stretch: the grid rate is not used
    F0 = FLOAT R9;
    R1 = 0x39000000;                      // 1 / 8192: v / 32
    F0 = F0 * F1;
    CALL _dv_exp2;
    JUMP _xfade_render_unstretched;
_xfade_render_synced:
    XFADE_SPEED_SYNCED;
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
    CALL _xfade_st_reset;                 // the stretch starts at the cursor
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
    // The stretch reader (see XFADE_DRIFT): 32 samples of [out, out_r] from the grid g (R10, R11), the head h (R1, R2) and, while splicing,
    // t (state words 28, 29). Fractions run in the high half of a register (the kernel's split step). SPL (word 30) is 0, or n while the
    // n-th sample of a splice of L samples is due (word 45 = L + 1, 46 = 1 / L, 47 = the lift, 48 = 1: t at full level).
    // Keeps I1, I2, I3, I5; leaves R5 = 0 (the voice was playing before the block) and R9 = 0 (no forced end).
    R0 = DM(XFADE_ST_DONE, I3);
    R1 = 1;
    R0 = R0 AND R1;
    DM(XFADE_ST_DONE, I3) = R0;            // without the loop bit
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
    // ---- The block's decisions. R15 = the head's rate (its sign is the direction d), R14 = |it|, R13 = |the grid's rate|, R1 = the head's
    // index, R10 = the grid's; from the sync point on R7 = the sync point, R8 = its kind (0 an onset, 1 a loop's bound, 2 a one-shot's
    // end), R9 = its distance from the grid in the direction of play.
    R15 = DM(XFADE_ST_RATE, I3);
    R14 = ABS R15;
    R13 = DM(XFADE_ST_RATE_G, I3);
    R13 = ABS R13;
    DM(_xfade_wv + XW_ARH) = R14;
    DM(_xfade_wv + XW_ARG) = R13;
    // a wrap's splice from the XFD word: 256 samples at 0, 512 below 64, else 1024 (its shift 16 - log2 and its 1 / L)
    R0 = DM(XFADE_P_XFD, I4);
    R1 = 256;
    R2 = 8;
    R3 = 0x3b800000;
    COMP(R0, R1);
    IF LT JUMP _xfade_st_lw;
    R1 = 512;
    R2 = 7;
    R3 = 0x3b000000;
    R4 = 16384;
    COMP(R0, R4);
    IF LT JUMP _xfade_st_lw;
    R1 = 1024;
    R2 = 6;
    R3 = 0x3a800000;
_xfade_st_lw:
    DM(_xfade_wv + XW_LW) = R1;
    DM(_xfade_wv + XW_LWSH) = R2;
    DM(_xfade_wv + XW_LWINV) = R3;
    R1 = DM(XFADE_ST_INDEX, I3);
    XFADE_ST_CLAMP(R1);
    DM(_xfade_wv + XW_HI) = R1;
    R10 = DM(XFADE_ST_G_IDX, I3);
    DM(_xfade_wv + XW_GI) = R10;
    // the loop's entry and the first index past the region
    R11 = DM(XFADE_ST_LO, I3);
    R12 = DM(XFADE_ST_HI, I3);
    R2 = PASS R11;
    R3 = PASS R12;
    R15 = PASS R15;
    IF GE JUMP _xfade_st_fwd;
    R2 = R12 - 1;
    R3 = R11 - 1;
_xfade_st_fwd:
    DM(_xfade_wv + XW_ENTRY) = R2;
    DM(_xfade_wv + XW_BOUND) = R3;
    R0 = 0;
    DM(_xfade_wv + XW_COARSE) = R0;
    DM(_xfade_wv + XW_OWED) = R0;
    DM(_xfade_wv + XW_BUSY) = R0;
    // ---- the map: the slot's directory word; mapped (R7) while it is a map and both cursors are inside the frames it covers
    // (page word XFADE_PW_MAPS of the track says that the ColdFire has written the directory: until then `_xfade_map` is not read)
    R0 = DM(DK_IN_W_TRACK, I2);
    R0 = LSHIFT R0 BY 3;
    R4 = _dk_page_word;
    R4 = LSHIFT R4 BY -2;
    R0 = R0 + R4;
    I0 = R0;
    R7 = 0;
    R8 = 0;
    R4 = 0;
    R6 = XFADE_MAPS_ON;
    R0 = DM(XFADE_PW_MAPS, I0);
    COMP(R0, R6);
    IF NE JUMP _xfade_mp_word;
    R0 = DM(XFADE_ST_SLOT, I3);
    R4 = _xfade_map;
    R4 = LSHIFT R4 BY -2;
    I0 = R4;
    M4 = R0;
    NOP;
    NOP;
    R4 = DM(M4, I0);
_xfade_mp_word:
    R6 = DM(XFADE_ST_MAPW, I3);
    COMP(R4, R6);
    IF NE R8 = R8 + 1;                    // another list
    DM(XFADE_ST_MAPW, I3) = R4;
    R0 = LSHIFT R4 BY -24;
    R6 = XFADE_MAP_MAGIC;
    COMP(R0, R6);
    IF NE JUMP _xfade_mp_set;
    R0 = 0x3fff;
    R0 = R4 AND R0;
    R6 = XFADE_MAP_DIR;
    R0 = R0 + R6;
    DM(_xfade_wv + XW_MOFF) = R0;         // the list's word in _xfade_map
    M4 = R0;
    R0 = MAX(R1, R10);
    R6 = DM(M4, I0);                      // the frames it covers
    COMP(R0, R6);
    IF GE JUMP _xfade_mp_set;
    R7 = 1;
_xfade_mp_set:
    R6 = DM(XFADE_ST_MAPPED, I3);
    DM(XFADE_ST_MAPPED, I3) = R7;
    COMP(R6, R7);
    IF NE JUMP _xfade_mp_restart;
    R0 = R7 AND R8;
    R0 = PASS R0;
    IF EQ JUMP _xfade_mp_kept;
_xfade_mp_restart:
    R0 = 0;                               // the queue starts over from the cursors (the feeder or the detector)
    DM(XFADE_ST_QN, I3) = R0;
    R0 = 1;
    DM(XFADE_ST_RST, I3) = R0;
_xfade_mp_kept:
#ifndef XFADE_ENV
    // the wait at a sync point ends when its onset is gone; the output's level moves half a block's way down while the head waits, up
    // when it does not
    R0 = DM(XFADE_ST_PARK, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dk_step;
    R7 = PASS R7;
    IF EQ JUMP _xfade_dk_un;
    R0 = DM(XFADE_ST_QN, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dk_un;
    R4 = DM(XFADE_ST_Q0, I3);
    R4 = R4 - R3;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF LT JUMP _xfade_dk_step;
_xfade_dk_un:
    R0 = 0;
    DM(XFADE_ST_PARK, I3) = R0;
_xfade_dk_step:
    R4 = DM(XFADE_ST_DK, I3);
    DM(XFADE_ST_DK0, I3) = R4;
    R6 = R4 + 1;
    R8 = R4 - 1;
    R0 = DM(XFADE_ST_PARK, I3);
    R0 = PASS R0;
    IF EQ R6 = PASS R8;
    R0 = 0;
    R6 = MAX(R6, R0);
    R0 = 2;
    R6 = MIN(R6, R0);
    DM(XFADE_ST_DK, I3) = R6;
#endif
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_detect;          // a splice runs: no decision
    // the sync point: the first onset of the queue before the bound, else the bound
_xfade_st_qpop:
    R0 = DM(XFADE_ST_QN, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_sp_bound;
    R7 = DM(XFADE_ST_Q0, I3);
    R4 = R7 - R3;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF LT JUMP _xfade_st_sp_onset;
    CALL _xfade_q_pop;
    JUMP _xfade_st_qpop;
_xfade_st_sp_bound:
    R7 = PASS R3;
    R8 = 2;
    R4 = DM(XFADE_ST_LENW, I3);
    R4 = PASS R4;
    IF NE R8 = R8 - 1;
    JUMP _xfade_st_sp;
_xfade_st_sp_onset:
    // with the map, a head past the next onset (not one that waits for it) makes it the last onset
    R0 = DM(XFADE_ST_MAPPED, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_sp_on;
    R0 = DM(XFADE_ST_PARK, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_sp_on;
    R4 = R1 - R7;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF LT JUMP _xfade_st_sp_on;
    DM(XFADE_ST_P, I3) = R7;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
    CALL _xfade_q_pop;
    JUMP _xfade_st_qpop;
_xfade_st_sp_on:
    R8 = 0;
    R15 = PASS R15;
    IF GE JUMP _xfade_st_sp;
    // In reverse the queue holds attacks, and the sync point is 768 samples before one: of grid frames for the grid's distance, of
    // head frames for the head (R7)
    DM(_xfade_wv + XW_ATT) = R7;
    R9 = R10 - R7;
    R4 = LSHIFT R13 BY -8;
    R9 = R9 - R4;
    R4 = LSHIFT R4 BY 1;
    R9 = R9 - R4;
    R4 = LSHIFT R14 BY -8;
    R7 = R7 + R4;
    R4 = LSHIFT R4 BY 1;
    R7 = R7 + R4;
    JUMP _xfade_st_spd;
_xfade_st_sp:
    R9 = R7 - R10;
    R15 = PASS R15;
    IF LT R9 = -R9;
_xfade_st_spd:
    // the wrap's splice is done once the grid has wrapped (2) and is far from the bound again
    R0 = DM(XFADE_ST_WSYNC, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_kind;
    R4 = 2;
    COMP(R0, R4);
    IF GT JUMP _xfade_st_owed;
    IF LT JUMP _xfade_st_slowed;
    R4 = DM(_xfade_wv + XW_LWSH);
    R4 = -R4;
    R6 = LSHIFT R13 BY R4;
    R4 = LSHIFT R13 BY -11;
    R6 = R6 + R4;
    COMP(R9, R6);
    IF LE JUMP _xfade_st_kind;
    R0 = 0;
    DM(XFADE_ST_WSYNC, I3) = R0;
    JUMP _xfade_st_kind;
_xfade_st_slowed:
    // spliced, the head is at the entry and the grid more than 64 samples before the bound: it slowed under the splice, and wraps here
    R4 = LSHIFT R13 BY -10;
    COMP(R9, R4);
    IF LE JUMP _xfade_st_kind;
    R10 = PASS R2;
    DM(XFADE_ST_G_IDX, I3) = R10;
    DM(_xfade_wv + XW_GI) = R10;
    R0 = 0;
    DM(XFADE_ST_G_FRAC, I3) = R0;
    DM(XFADE_ST_WSYNC, I3) = R0;
    R9 = R7 - R10;
    R15 = PASS R15;
    IF LT R9 = -R9;
    JUMP _xfade_st_kind;
_xfade_st_owed:
    // the grid wrapped with no splice: the wrap's is due now, whatever the queue holds
    R0 = 0;
    DM(XFADE_ST_WSYNC, I3) = R0;
    R4 = DM(XFADE_ST_LENW, I3);
    R4 = PASS R4;
    IF EQ JUMP _xfade_st_kind;            // no loop any more
    R0 = 1;
    DM(_xfade_wv + XW_OWED) = R0;
    R7 = PASS R3;
    R8 = 1;
    R9 = 0;
_xfade_st_kind:
    R8 = PASS R8;
    IF NE JUMP _xfade_st_bound;
    R15 = PASS R15;
    IF GE JUMP _xfade_st_parkq;
    // reverse: where the head starts its run-in, not above the attack before
    R0 = DM(_xfade_wv + XW_ATT);
    R12 = PASS R7;
    R4 = DM(XFADE_ST_P, I3);
    COMP(R4, R0);
    IF LE JUMP _xfade_st_rti;
    R6 = 64;
    R4 = R4 - R6;
    R5 = R0 + R6;
    R4 = MAX(R4, R5);
    R12 = MIN(R12, R4);
_xfade_st_rti:
    DM(_xfade_wv + XW_RTI) = R12;
_xfade_st_parkq:
#ifndef XFADE_ENV
    // ---- The wait at a sync point (with the map). A head that reaches the next onset's sync point long before the grid waits there:
    // forward within 192 samples of its frames of the onset with the grid more than 256 samples from it, in reverse (not while it
    // runs in to the last attack) within 64 samples of the run-in's start with the grid more than 128 samples from its turn. The
    // output fades out (DK), and once it is silent the head is held 128 samples of its frames before the onset (reverse: at the
    // run-in's start). Nothing else is decided while it waits (XW_BUSY); the onset's own branch below ends the wait.
    R0 = DM(XFADE_ST_MAPPED, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_parked;
    R0 = DM(XFADE_ST_PARK, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_pk_try;
    R0 = 1;
    DM(_xfade_wv + XW_BUSY) = R0;
    R0 = DM(XFADE_ST_DK0, I3);
    R4 = 2;
    COMP(R0, R4);
    IF NE JUMP _xfade_st_parked;
    R4 = LSHIFT R14 BY -9;
    R12 = R7 - R4;
    R15 = PASS R15;
    IF GE JUMP _xfade_pk_at;
    R12 = DM(_xfade_wv + XW_RTI);         // (reverse only: forward never wrote it)
_xfade_pk_at:
    XFADE_ST_CLAMP(R12);
    R1 = PASS R12;
    DM(XFADE_ST_INDEX, I3) = R1;
    DM(_xfade_wv + XW_HI) = R1;
    R0 = 0;
    DM(XFADE_ST_FRAC, I3) = R0;
    JUMP _xfade_st_parked;
_xfade_pk_try:
    R15 = PASS R15;
    IF GE JUMP _xfade_pk_fwd;
    R4 = DM(XFADE_ST_P, I3);
    COMP(R1, R4);
    IF GT JUMP _xfade_st_parked;
    R0 = DM(_xfade_wv + XW_RTI);
    R0 = R1 - R0;
    R4 = LSHIFT R14 BY -10;
    COMP(R0, R4);
    IF GT JUMP _xfade_st_parked;
    R4 = LSHIFT R13 BY -9;
    COMP(R9, R4);
    IF LE JUMP _xfade_st_parked;
    R0 = DM(_xfade_wv + XW_ATT);
    COMP(R1, R0);
    IF LE JUMP _xfade_st_parked;
    JUMP _xfade_pk_on;
_xfade_pk_fwd:
    R0 = R7 - R1;
    R4 = LSHIFT R14 BY -9;
    R6 = LSHIFT R14 BY -10;
    R4 = R4 + R6;
    COMP(R0, R4);
    IF GT JUMP _xfade_st_parked;
    R4 = LSHIFT R13 BY -8;
    COMP(R9, R4);
    IF LE JUMP _xfade_st_parked;
_xfade_pk_on:
    R0 = 1;
    DM(XFADE_ST_PARK, I3) = R0;
    DM(_xfade_wv + XW_BUSY) = R0;
    R0 = DM(XFADE_ST_DK0, I3);
    R0 = R0 + 1;
    R4 = 2;
    R0 = MIN(R0, R4);
    DM(XFADE_ST_DK, I3) = R0;
_xfade_st_parked:
#endif
    R15 = PASS R15;
    IF LT JUMP _xfade_st_ronset;
    R0 = DM(XFADE_ST_MAPPED, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_fonset;
    // The map's onset is taken when the grid is 64 + 48 + 16 samples of its frames before it: t starts 64 + 48 samples of head frames
    // before it (a head at the grid, or past the onset, plays on); a head that waited in silence starts there itself, with no splice.
    R4 = LSHIFT R13 BY -9;
    COMP(R9, R4);
    IF GT JUMP _xfade_st_stage;
    CALL _xfade_q_pop;
    DM(XFADE_ST_P, I3) = R7;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
    R0 = -R15;
    R4 = 112;
    R0 = R0 * R4 (SSI);
    R12 = ASHIFT R0 BY -16;
    R12 = R7 + R12;
    R0 = LSHIFT R0 BY 16;
    XFADE_ST_CLAMP(R12);
#ifndef XFADE_ENV
    R4 = DM(XFADE_ST_PARK, I3);
    R4 = PASS R4;
    IF EQ JUMP _xfade_mo_live;
    R4 = 0;
    DM(XFADE_ST_PARK, I3) = R4;
    R6 = DM(XFADE_ST_DK0, I3);
    R5 = R6 - 1;
    R5 = MAX(R5, R4);
    DM(XFADE_ST_DK, I3) = R5;
    R4 = 2;
    COMP(R6, R4);
    IF NE JUMP _xfade_mo_live;
    R1 = PASS R12;
    DM(XFADE_ST_INDEX, I3) = R1;
    DM(_xfade_wv + XW_HI) = R1;
    R4 = LSHIFT R0 BY -16;                // (the head's fraction is kept in the low half)
    DM(XFADE_ST_FRAC, I3) = R4;
    JUMP _xfade_st_hold;
_xfade_mo_live:
#endif
    R4 = R1 - R10;
    R4 = ABS R4;
    R6 = XFADE_TOL;
    COMP(R4, R6);
    IF LE JUMP _xfade_st_hold;            // the head is at the grid: it plays on
    R4 = R7 - R1;
    R4 = PASS R4;
    IF LE JUMP _xfade_st_hold;            // or past the onset
    DM(XFADE_ST_T_FRAC, I3) = R0;
    DM(XFADE_ST_T_IDX, I3) = R12;
    R0 = 65;
    R4 = 0x3c800000;                      // 1 / 64
    R6 = 0;
    R12 = 0;
    JUMP _xfade_st_start;
_xfade_st_fonset:
    // an onset at most 64 + 32 samples of grid frames away is taken
    R4 = LSHIFT R13 BY -10;
    R6 = LSHIFT R13 BY -11;
    R4 = R4 + R6;
    COMP(R9, R4);
    IF GT JUMP _xfade_st_stage;
    CALL _xfade_q_pop;
    DM(XFADE_ST_P, I3) = R7;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
    R4 = R1 - R10;
    R4 = ABS R4;
    R6 = XFADE_TOL;
    COMP(R4, R6);
    IF LE JUMP _xfade_st_hold;            // the head is at the grid: it plays on
    R4 = R7 - R1;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF LE JUMP _xfade_st_hold;            // or past the onset
    // t: as many samples of head frames before the onset as the grid is from it, in whole frames (the head's own
    // fraction would soften the attack), 64 samples at least: R9 |rh| / R13 frames. 1 / R13 as _xfade_ev_div has it (the model's ev_recip).
    F12 = FLOAT R13;
    R4 = 0x007fffff;
    R12 = R12 AND R4;
    R4 = 0x3f800000;
    R12 = R12 OR R4;                      // the mantissa m
    R4 = 0x3ef0f0f1;                      // 8 / 17
    F6 = F12 * F4;
    R4 = 0x3fb4b4b5;                      // 24 / 17
    F6 = F4 - F6;
    R0 = 0x40000000;
    F4 = F12 * F6;
    F4 = F0 - F4;
    F6 = F6 * F4;
    F4 = F12 * F6;
    F4 = F0 - F4;
    F6 = F6 * F4;
    F12 = FLOAT R13;
    R12 = LSHIFT R12 BY -23;
    R4 = 254;
    R12 = R4 - R12;
    R12 = LSHIFT R12 BY 23;
    F6 = F6 * F12;                        // 1 / R13
    R12 = DM(_xfade_wv + XW_ARH);
    F4 = FLOAT R9;
    F0 = FLOAT R12;
    F4 = F4 * F0;
    F4 = F4 * F6;
    R4 = TRUNC F4;
    R4 = LSHIFT R4 BY 16;
    R0 = LSHIFT R12 BY 6;
    R4 = MAX(R4, R0);
    R0 = -R4;
    R15 = PASS R15;
    IF LT R0 = PASS R4;
    R4 = ASHIFT R0 BY -16;
    R12 = R7 + R4;
    R0 = LSHIFT R0 BY 16;
    DM(XFADE_ST_T_FRAC, I3) = R0;
    XFADE_ST_CLAMP(R12);
    DM(XFADE_ST_T_IDX, I3) = R12;
    R0 = 65;
    R4 = 0x3c800000;                      // 1 / 64
    R6 = 0;
    R12 = 0;
    JUMP _xfade_st_start;
_xfade_st_ronset:
    // A reverse onset: when the grid is 768 samples before the attack the head starts 768 samples of its frames above it, over 256
    // samples, so it plays the hit's body to its cut in one piece and reaches the attack with the grid. Not from above the attack
    // before (which it must not replay); a head that still runs in to that one waits.
    R4 = DM(XFADE_ST_P, I3);
    COMP(R1, R4);
    IF GT JUMP _xfade_st_stage;
    R4 = LSHIFT R13 BY -11;
    COMP(R9, R4);
    IF GT JUMP _xfade_st_stage;
    CALL _xfade_q_pop;
#ifndef XFADE_ENV
    R6 = DM(XFADE_ST_PARK, I3);           // the wait ends
    DM(_xfade_wv + XW_WASPK) = R6;
    R6 = PASS R6;
    IF EQ JUMP _xfade_ro_np;
    R4 = 0;
    DM(XFADE_ST_PARK, I3) = R4;
    R6 = DM(XFADE_ST_DK0, I3);
    R6 = R6 - 1;
    R6 = MAX(R6, R4);
    DM(XFADE_ST_DK, I3) = R6;
_xfade_ro_np:
#endif
    R0 = DM(_xfade_wv + XW_ATT);
    COMP(R10, R0);
    IF LE JUMP _xfade_st_stage;           // the grid is past the attack
    COMP(R1, R0);
    IF LE JUMP _xfade_st_stage;           // or the head
    R12 = DM(_xfade_wv + XW_RTI);
    DM(XFADE_ST_P, I3) = R0;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
#ifndef XFADE_ENV
    R4 = DM(_xfade_wv + XW_WASPK);        // a head that waited in silence starts there itself, with no splice
    R4 = PASS R4;
    IF EQ JUMP _xfade_ro_live;
    R4 = DM(XFADE_ST_DK0, I3);
    R6 = 2;
    COMP(R4, R6);
    IF NE JUMP _xfade_ro_live;
    XFADE_ST_CLAMP(R12);
    R1 = PASS R12;
    DM(XFADE_ST_INDEX, I3) = R1;
    DM(_xfade_wv + XW_HI) = R1;
    DM(XFADE_ST_FRAC, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_ro_live:
#endif
    R4 = R1 - R12;
    R4 = ABS R4;
    R6 = 16;
    COMP(R4, R6);
    IF LE JUMP _xfade_st_hold;            // the head is there
    DM(XFADE_ST_T_FRAC, I3) = R0;
    XFADE_ST_CLAMP(R12);
    DM(XFADE_ST_T_IDX, I3) = R12;
    R0 = 257;
    R4 = 0x3b800000;                      // 1 / 256
    R6 = 0x3fb851ec;                      // the lift of two grains that do not correlate, 1.44
    R12 = 0;
    JUMP _xfade_st_start;
_xfade_st_bound:
    R0 = 1;
    COMP(R8, R0);
    IF NE JUMP _xfade_st_stage;           // a one-shot's end: no splice
    R0 = DM(XFADE_ST_WSYNC, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_stage;
    R4 = DM(XFADE_ST_CLO, I3);
    R4 = R2 - R4;
    R6 = DM(XFADE_ST_CHI, I3);
    R6 = R6 - R2;
    R15 = PASS R15;
    IF LT R4 = PASS R6;                   // the audio before the entry
    R6 = DM(_xfade_wv + XW_LWSH);
    R6 = -R6;
    R0 = LSHIFT R14 BY R6;
    COMP(R4, R0);
    IF LE JUMP _xfade_st_wrap_add;
    R0 = LSHIFT R13 BY R6;
    R4 = LSHIFT R13 BY -11;
    R11 = R0 - R4;
    COMP(R9, R11);
    IF GE JUMP _xfade_st_wrap_due;
    // late for the splice (another one ran, or the grid sped up): the wrap waits for an onset's splice, 64 samples
    R6 = -10;
    R0 = LSHIFT R13 BY R6;
    R0 = R0 + R4;
    COMP(R9, R0);
    IF GT JUMP _xfade_st_wtrig;
    R0 = 64;
    DM(_xfade_wv + XW_LW) = R0;
    R0 = 0x3c800000;                      // 1 / 64
    DM(_xfade_wv + XW_LWINV) = R0;
    JUMP _xfade_st_wrap_t;
_xfade_st_wrap_due:
    R0 = R0 + R4;
    COMP(R9, R0);
    IF GT JUMP _xfade_st_wtrig;
_xfade_st_wrap_t:
    R0 = -R15;
    R4 = ASHIFT R0 BY R6;
    R12 = R2 + R4;                        // t: L samples of head frames before the entry
    R4 = 32;
    R4 = R4 + R6;
    R0 = LSHIFT R0 BY R4;
    DM(XFADE_ST_T_FRAC, I3) = R0;
    XFADE_ST_CLAMP(R12);
    DM(XFADE_ST_T_IDX, I3) = R12;
    R12 = 0;
    R11 = 0x3f947ae1;                     // the wrap's lift, 1.16
    JUMP _xfade_st_wrapped;
_xfade_st_wrap_add:
    // no audio before the entry: t starts at the entry in the block of the wrap, at full level, while the head fades out
    R0 = LSHIFT R13 BY -11;
    COMP(R9, R0);
    IF GT JUMP _xfade_st_wtrig;
    DM(XFADE_ST_T_IDX, I3) = R2;
    R0 = 0;
    DM(XFADE_ST_T_FRAC, I3) = R0;
    R12 = 1;
    R11 = 0;
_xfade_st_wrapped:
    CALL _xfade_wrap_reset;
    R0 = DM(_xfade_wv + XW_OWED);         // 1: spliced before the grid's wrap, 2: after it (an owed one)
    R0 = R0 + 1;
    DM(XFADE_ST_WSYNC, I3) = R0;
    R0 = DM(_xfade_wv + XW_LW);
    R0 = R0 + 1;
    R4 = DM(_xfade_wv + XW_LWINV);
    R6 = PASS R11;
_xfade_st_start:
    // a splice starts: R0 = L + 1, R4 = 1 / L, R6 = the lift, R12 = 1 for t at full level (T_IDX and T_FRAC are set)
    DM(XFADE_ST_L1, I3) = R0;
    DM(XFADE_ST_INVL, I3) = R4;
    DM(XFADE_ST_LIFT, I3) = R6;
    DM(XFADE_ST_ADD, I3) = R12;
    R0 = 1;
    DM(XFADE_ST_SPL, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_st_wtrig:
    // Three blocks before the wrap's splice is due (no search running): a loop that does not start on an attack (the hop from its entry
    // is not XFADE_FLOOR above 4 times the loop's last hop, the detector's sums) starts a search around the grid one loop back instead.
    // Its splice joins the loop's end to its start in phase. The entry is looked at once a wrap, a block before (PERC: 1 an attack,
    // 2 none, 0 not looked at), and nothing else is decided in that block.
    R0 = DM(XFADE_ST_STAGE, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_stage;
    R6 = DM(_xfade_wv + XW_LWSH);
    R6 = -R6;
    R0 = LSHIFT R13 BY R6;
    R4 = LSHIFT R13 BY -9;
    R0 = R0 + R4;
    R4 = DM(XFADE_ST_PERC, I3);
    R4 = PASS R4;
    IF EQ JUMP _xfade_st_wlook;
    R6 = 2;
    COMP(R4, R6);
    IF NE JUMP _xfade_st_stage;
    COMP(R9, R0);
    IF GT JUMP _xfade_st_stage;
    R0 = 1;
    DM(XFADE_ST_WMODE, I3) = R0;
    JUMP _xfade_st_coarse;
_xfade_st_wlook:
    R4 = LSHIFT R13 BY -11;
    R0 = R0 + R4;
    R0 = R0 + 1;
    COMP(R9, R0);
    IF GT JUMP _xfade_st_stage;
    R0 = 1;
    DM(XFADE_ST_PERC, I3) = R0;
    R4 = DM(XFADE_ST_HI, I3);
    R6 = DM(XFADE_ST_LO, I3);
    R0 = R4 - R6;
    R12 = 128;
    COMP(R0, R12);
    IF LE JUMP _xfade_st_hold;            // a loop of two hops or less
    R0 = DM(XFADE_ST_MAPPED, I3);         // with the map, forward: an attack when an onset is within 96 frames of the entry
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_wsums;
    R15 = PASS R15;
    IF LT JUMP _xfade_st_wsums;
    CALL _xfade_map_open;
    R5 = 96;
    R5 = R6 - R5;
    CALL _xfade_map_lb;
    COMP(R9, R12);
    IF GE JUMP _xfade_st_wnone;
    R0 = R11 + R9;
    M4 = R0;
    R0 = DM(M4, I0);
    R0 = R0 AND R13;
    R4 = DM(XFADE_ST_LO, I3);
    R6 = 96;
    R4 = R4 + R6;
    COMP(R0, R4);
    IF LE JUMP _xfade_st_hold;
_xfade_st_wnone:
    R0 = 2;
    DM(XFADE_ST_PERC, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_st_wsums:
    R4 = DM(XFADE_ST_HI, I3);
    R6 = DM(XFADE_ST_LO, I3);
    R0 = 65;
    R12 = R4 - R0;                        // the loop's last hop, and the hop from its entry (reverse: the first, and the last)
    R15 = PASS R15;
    IF GE JUMP _xfade_st_wfwd;
    R4 = PASS R12;
    R12 = PASS R6;
    R6 = PASS R4;
_xfade_st_wfwd:
    DM(_xfade_wv + XW_T0) = R6;
    CALL _xfade_hop;
    DM(_xfade_wv + XW_T1) = R0;
    DM(_xfade_wv + XW_T2) = R5;
    R12 = DM(_xfade_wv + XW_T0);
    CALL _xfade_hop;
    R6 = XFADE_FLOOR;
    R4 = R0 - R6;
    R0 = DM(_xfade_wv + XW_T1);
    R0 = LSHIFT R0 BY 2;
    COMP(R4, R0);
    IF GT JUMP _xfade_st_hold;
    R4 = R5 - R6;
    R0 = DM(_xfade_wv + XW_T2);
    R0 = LSHIFT R0 BY 2;
    COMP(R4, R0);
    IF GT JUMP _xfade_st_hold;
    R0 = 2;
    DM(XFADE_ST_PERC, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_st_stage:
    R0 = DM(_xfade_wv + XW_BUSY);         // a head that waits decides nothing else
    R0 = PASS R0;
    IF NE JUMP _xfade_st_hold;
    R0 = DM(XFADE_ST_STAGE, I3);
    R4 = 3;
    COMP(R0, R4);
    IF EQ JUMP _xfade_st_splice;
    R4 = 2;
    COMP(R0, R4);
    IF EQ JUMP _xfade_st_fine;
    // A search starts when the head is within reach of the sync point ((1024 + 128) samples of head frames + 128), out of the region, or
    // (not while HOLD runs) more than XFADE_DRIFT frames off the grid.
    R4 = R7 - R1;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R0 = LSHIFT R14 BY -6;
    R6 = LSHIFT R14 BY -9;
    R0 = R0 + R6;
    R6 = 128;
    R0 = R0 + R6;
    COMP(R4, R0);
    IF GT JUMP _xfade_st_far;
    R6 = DM(XFADE_ST_SWAIT, I3);          // (not for XFADE_SELFWAIT blocks after a search that found the head itself)
    R6 = PASS R6;
    IF EQ JUMP _xfade_st_trig;
_xfade_st_far:
    R4 = DM(XFADE_ST_LO, I3);
    COMP(R1, R4);
    IF LT JUMP _xfade_st_trig;
    R4 = DM(XFADE_ST_HI, I3);
    COMP(R1, R4);
    IF GE JUMP _xfade_st_trig;
    R0 = DM(XFADE_ST_HOLD, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_hold;
    R4 = R1 - R10;
    R4 = ABS R4;
    R6 = XFADE_DRIFT;
    COMP(R4, R6);
    IF LE JUMP _xfade_st_hold;
_xfade_st_trig:
    // not while a reversed head runs in to the last attack
    R15 = PASS R15;
    IF GE JUMP _xfade_st_trig_on;
    R4 = DM(XFADE_ST_P, I3);
    COMP(R1, R4);
    IF GT JUMP _xfade_st_hold;
_xfade_st_trig_on:
    // not when the sync point's own splice is due within 480 samples
    R0 = 2;
    COMP(R8, R0);
    IF EQ JUMP _xfade_st_search;
    R0 = LSHIFT R13 BY -8;
    R4 = LSHIFT R13 BY -9;
    R0 = R0 + R4;
    R4 = LSHIFT R13 BY -10;
    R0 = R0 + R4;
    R4 = LSHIFT R13 BY -11;
    R0 = R0 + R4;
    COMP(R9, R0);
    IF LT JUMP _xfade_st_hold;
_xfade_st_search:
    R0 = 0;
    DM(XFADE_ST_WMODE, I3) = R0;
_xfade_st_coarse:
    // ---- The coarse search. The window [CMIN, CMAX] of t's start: from XFADE_GUARD frames after the last onset to 128 frames + 576
    // samples of head frames before the sync point (a one-shot's end: 1 + 288 samples); empty: the region less 288 samples at its far
    // end, or the grid alone. Around the grid two blocks on (R11), clamped into it.
    R0 = 1;
    DM(_xfade_wv + XW_COARSE) = R0;
    R0 = 2;
    DM(XFADE_ST_STAGE, I3) = R0;
    R0 = LSHIFT R15 BY 5;
    R4 = DM(XFADE_ST_FRAC, I3);
    R0 = R0 + R4;
    R0 = ASHIFT R0 BY -16;
    R12 = R1 + R0;
    XFADE_ST_CLAMP(R12);
    DM(XFADE_ST_HP0, I3) = R12;            // the head a block on
    R0 = DM(XFADE_ST_RATE_G, I3);
    R0 = LSHIFT R0 BY 6;
    R4 = DM(XFADE_ST_G_FRAC, I3);
    R0 = R0 + R4;
    R0 = ASHIFT R0 BY -16;
    R11 = R10 + R0;
    R0 = DM(XFADE_ST_WMODE, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_co_window;
    R0 = DM(XFADE_ST_LENW, I3);           // a wrap's search: around the grid one loop back, anywhere in the sample
    R15 = PASS R15;
    IF LT R0 = -R0;
    R11 = R11 - R0;
    R2 = DM(XFADE_ST_CLO, I3);
    R3 = DM(XFADE_ST_CHI, I3);
    JUMP _xfade_co_clip;
_xfade_co_window:
    R2 = DM(XFADE_ST_P, I3);
    R0 = XFADE_GUARD;
    R15 = PASS R15;
    IF LT R0 = -R0;
    R2 = R2 + R0;
    R0 = LSHIFT R14 BY -7;
    R4 = LSHIFT R14 BY -10;
    R0 = R0 + R4;
    R4 = 128;
    R0 = R0 + R4;
    R4 = 2;
    COMP(R8, R4);
    IF NE JUMP _xfade_co_far;
    R0 = LSHIFT R14 BY -8;
    R4 = LSHIFT R14 BY -11;
    R0 = R0 + R4;
    R0 = R0 + 1;
_xfade_co_far:
    R15 = PASS R15;
    IF LT R0 = -R0;
    R3 = R7 - R0;
    R15 = PASS R15;
    IF GE JUMP _xfade_co_win;
    R0 = PASS R2;
    R2 = PASS R3;
    R3 = PASS R0;
_xfade_co_win:
    COMP(R2, R3);
    IF LE JUMP _xfade_co_clip;
    // with the map: no room between the last onset's guard and the next onset, no search (a head inside the region)
    R0 = DM(XFADE_ST_MAPPED, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_co_empty;
    R4 = DM(XFADE_ST_LO, I3);
    COMP(R1, R4);
    IF LT JUMP _xfade_co_empty;
    R4 = DM(XFADE_ST_HI, I3);
    COMP(R1, R4);
    IF GE JUMP _xfade_co_empty;
    R0 = 0;
    DM(_xfade_wv + XW_COARSE) = R0;
    DM(XFADE_ST_STAGE, I3) = R0;
    R0 = XFADE_SELFWAIT;
    DM(XFADE_ST_SWAIT, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_co_empty:
    R0 = LSHIFT R14 BY -8;
    R4 = LSHIFT R14 BY -11;
    R0 = R0 + R4;
    R2 = DM(XFADE_ST_LO, I3);
    R3 = DM(XFADE_ST_HI, I3);
    R3 = R3 - 1;
    R15 = PASS R15;
    IF GE R3 = R3 - R0;
    R15 = PASS R15;
    IF LT R2 = R2 + R0;
    COMP(R2, R3);
    IF LE JUMP _xfade_co_clip;
    R4 = DM(XFADE_ST_LO, I3);
    R2 = MAX(R11, R4);
    R4 = DM(XFADE_ST_HI, I3);
    R4 = R4 - 1;
    R2 = MIN(R2, R4);
    R3 = PASS R2;
_xfade_co_clip:
    R4 = DM(XFADE_ST_CLO, I3);
    R2 = MAX(R2, R4);
    R4 = DM(XFADE_ST_CHI, I3);
    R3 = MIN(R3, R4);
    DM(XFADE_ST_CMIN, I3) = R2;
    DM(XFADE_ST_CMAX, I3) = R3;
    R11 = MAX(R11, R2);
    R11 = MIN(R11, R3);                   // C
    DM(XFADE_ST_CB, I3) = R11;
    R5 = 0;
    R4 = XFADE_CO_OFF;
    R15 = PASS R15;
    IF LT R5 = PASS R4;                   // in reverse the segments end at the cursors
    R9 = DM(XFADE_ST_FRAMES, I3);
    R4 = XFADE_CO_LAST;
    R9 = R9 - R4;                         // the last segment start in the sample
    IF LT JUMP _xfade_st_hold;            // a sample shorter than a segment: t = C
    // the head's segment (32 points 16 frames apart) and the 92 points of the 61 starts from C - 480, as floats
    R12 = DM(XFADE_ST_HP0, I3);
    R12 = R12 - R5;
    R0 = 0;
    R12 = MAX(R12, R0);
    R12 = MIN(R12, R9);
    I0 = _xfade_ws;
    R6 = 16;
    R1 = DM(XFADE_ST_FRAMES, I3);
    R1 = R1 - 1;
    R10 = -1;                             // the searches read the mean of the two planes
    LCNTR = XFADE_CO_PTS, DO _xfade_co_ref UNTIL LCE;
        M4 = R12;
        R4 = DM(M4, I1) (SWSE);
        R8 = DM(M4, I5) (SWSE);
        R4 = R4 + R8;
        F4 = FLOAT R4 BY R10;
        DM(I0, M6) = F4;
_xfade_co_ref: R12 = R12 + R6;
    R7 = R11 - R5;
    R4 = 480;
    R7 = R7 - R4;                         // the first segment start
    R12 = PASS R7;
    LCNTR = XFADE_CO_BUF, DO _xfade_co_buf UNTIL LCE;
        R4 = MAX(R12, R0);
        R4 = MIN(R4, R1);
        M4 = R4;
        R4 = DM(M4, I1) (SWSE);
        R8 = DM(M4, I5) (SWSE);
        R4 = R4 + R8;
        F4 = FLOAT R4 BY R10;
        DM(I0, M6) = F4;
_xfade_co_buf: R12 = R12 + R6;
    // the starts inside the window and the sample: R2 .. R3 of 0 .. XFADE_CO_N - 1 (none: t = C)
    R2 = R2 - R5;
    R2 = MAX(R2, R0);
    R3 = R3 - R5;
    R3 = MIN(R3, R9);
    R2 = R2 - R7;
    R4 = 15;
    R2 = R2 + R4;
    R2 = ASHIFT R2 BY -4;
    R2 = MAX(R2, R0);
    R3 = R3 - R7;
    R3 = ASHIFT R3 BY -4;
    R4 = 60;
    R3 = MIN(R3, R4);
    R13 = R3 - R2;
    IF LT JUMP _xfade_st_hold;
    R13 = R13 + 1;
    R4 = LSHIFT R2 BY 4;
    R7 = R7 + R4;                         // the first start
    R4 = LSHIFT R2 BY 2;
    R0 = _xfade_ws;
    R1 = 128;
    R0 = R0 + R1;
    R0 = R0 + R4;
    I4 = R0;                              // its points
    I0 = _xfade_ws;
    R8 = 0;                               // the energy of the segment at I4
    R14 = 0x4a800000;                     // 2^22, added to an energy
    NOP;
    LCNTR = XFADE_CO_PTS, DO _xfade_co_e0 UNTIL LCE;
        F4 = DM(I4, M6);
        F4 = F4 * F4;
_xfade_co_e0: F8 = F8 + F4;
    MODIFY(I4, -XFADE_CO_PTS) (NW);
    R9 = 0;                               // the best: its product squared (F9) and its energy (F10)
    R10 = 0x3f800000;
    NOP;
_xfade_co_lag:
    R12 = 0;
    R11 = 0;
    F0 = DM(I0, M6);
    LCNTR = XFADE_CO_PTS, DO _xfade_co_mac UNTIL LCE;
        F4 = DM(I4, M6);
_xfade_co_mac: F11 = F0 * F4, F12 = F11 + F12, F0 = DM(I0, M6);
    MODIFY(I4, -XFADE_CO_PTS) (NW);
    F12 = F11 + F12;
    MODIFY(I0, -33) (NW);
    F12 = PASS F12;
    IF LE JUMP _xfade_co_next;
    F0 = F12 * F12;
    F4 = F8 + F14;
    F12 = F0 * F10;
    F11 = F9 * F4;
    COMP(F12, F11);
    IF LE JUMP _xfade_co_next;            // product^2 / energy: not above the best
    F9 = PASS F0;
    F10 = PASS F4;
    R0 = R7 + R5;
    DM(XFADE_ST_CB, I3) = R0;
_xfade_co_next:
    F4 = DM(0, I4);                       // the next start's energy: less its first point, plus its last
    F4 = F4 * F4;
    F8 = F8 - F4;
    F4 = DM(XFADE_CO_PTS, I4);
    F4 = F4 * F4;
    F8 = F8 + F4;
    MODIFY(I4, 1) (NW);
    R7 = R7 + R6;
    R13 = R13 - 1;
    IF NE JUMP _xfade_co_lag;
    JUMP _xfade_st_hold;
_xfade_st_fine:
    // ---- The fine search, a block after the coarse one: the 17 starts a frame apart around CB (moved with the head), 32 points 8 frames
    // apart, the best by product^2 / energy (TS), and the class of its correlation rho^2 = product^2 / (its energy * the head's).
    R0 = 1;
    DM(_xfade_wv + XW_COARSE) = R0;        // no detector in this block either
    R0 = 3;
    DM(XFADE_ST_STAGE, I3) = R0;
    DM(XFADE_ST_CLS, I3) = R0;
    R0 = LSHIFT R15 BY 5;
    R4 = DM(XFADE_ST_FRAC, I3);
    R0 = R0 + R4;
    R0 = ASHIFT R0 BY -16;
    R12 = R1 + R0;
    XFADE_ST_CLAMP(R12);                  // the head a block on
    R0 = DM(XFADE_ST_HP0, I3);
    R0 = R12 - R0;
    R11 = DM(XFADE_ST_CB, I3);
    R11 = R11 + R0;
    DM(XFADE_ST_CB, I3) = R11;
    R2 = DM(XFADE_ST_CMIN, I3);
    R3 = DM(XFADE_ST_CMAX, I3);
    R0 = MAX(R11, R2);
    R0 = MIN(R0, R3);
    DM(XFADE_ST_TS, I3) = R0;
    R5 = 0;
    R4 = XFADE_FI_OFF;
    R15 = PASS R15;
    IF LT R5 = PASS R4;
    R1 = DM(XFADE_ST_FRAMES, I3);
    R4 = XFADE_FI_LAST;
    R1 = R1 - R4;
    IF LT JUMP _xfade_st_hold;
    R12 = R12 - R5;
    R0 = 0;
    R12 = MAX(R12, R0);
    R12 = MIN(R12, R1);
    I0 = _xfade_ws;
    R6 = 8;
    R8 = 0;
    R14 = 0x4a800000;
    R10 = -1;
    LCNTR = 32, DO _xfade_fi_ref UNTIL LCE;
        M4 = R12;
        R4 = DM(M4, I1) (SWSE);
        R7 = DM(M4, I5) (SWSE);
        R4 = R4 + R7;
        F4 = FLOAT R4 BY R10;
        DM(I0, M6) = F4;
        F4 = F4 * F4;
        F8 = F8 + F4;
_xfade_fi_ref: R12 = R12 + R6;
    MODIFY(I0, -32) (NW);
    F8 = F8 + F14;
    DM(_xfade_wv + XW_ET) = F8;           // the head's energy
    R9 = 0;
    R10 = 0x3f800000;
    R4 = 8;
    R7 = R11 - R4;
    R13 = 17;
_xfade_fi_lag:
    COMP(R7, R2);
    IF LT JUMP _xfade_fi_next;
    COMP(R7, R3);
    IF GT JUMP _xfade_fi_next;
    R15 = R7 - R5;
    IF LT JUMP _xfade_fi_next;
    COMP(R15, R1);
    IF GT JUMP _xfade_fi_next;
    R12 = 0;
    R11 = 0;
    R8 = 0;
    R14 = -1;
    LCNTR = 32, DO _xfade_fi_mac UNTIL LCE;
        M4 = R15;
        R4 = DM(M4, I1) (SWSE);
        R0 = DM(M4, I5) (SWSE);
        R4 = R4 + R0;
        F4 = FLOAT R4 BY R14, F0 = DM(I0, M6);
        F11 = F0 * F4, F12 = F11 + F12;
        F4 = F4 * F4;
        F8 = F8 + F4;
_xfade_fi_mac: R15 = R15 + R6;
    R14 = 0x4a800000;
    F12 = F11 + F12;
    MODIFY(I0, -32) (NW);
    F12 = PASS F12;
    IF LE JUMP _xfade_fi_next;
    F8 = F8 + F14;
    F0 = F12 * F12;
    F12 = F0 * F10;
    F11 = F9 * F8;
    COMP(F12, F11);
    IF LE JUMP _xfade_fi_next;
    F9 = PASS F0;
    F10 = PASS F8;
    DM(XFADE_ST_TS, I3) = R7;
_xfade_fi_next:
    R7 = R7 + 1;
    R13 = R13 - 1;
    IF NE JUMP _xfade_fi_lag;
    F9 = PASS F9;
    IF EQ JUMP _xfade_st_hold;            // no start with a positive product: class 3
    F0 = DM(_xfade_wv + XW_ET);
    F0 = F0 * F10;
    R6 = 0;
    R4 = 0x3f4f5c29;                      // rho^2 0.81
    F4 = F4 * F0;
    COMP(F9, F4);
    IF GE JUMP _xfade_fi_cls;
    R6 = 1;
    R4 = 0x3eb851ec;                      // 0.36
    F4 = F4 * F0;
    COMP(F9, F4);
    IF GE JUMP _xfade_fi_cls;
    R6 = 2;
    R4 = 0x3db851ec;                      // 0.09
    F4 = F4 * F0;
    COMP(F9, F4);
    IF GE JUMP _xfade_fi_cls;
    R6 = 3;
_xfade_fi_cls:
    DM(XFADE_ST_CLS, I3) = R6;
    JUMP _xfade_st_hold;
_xfade_st_splice:
    // ---- The splice of the search starts: 256, 512, 1024, 1024 samples by the class (R6 = 16 - log2 of them, R11 = the lift), shortened
    // so that it ends 128 samples before the sync point's own splice is due (none if 256 do not fit), t has room before the sync point
    // (128 frames and 320 more samples; a one-shot's end: 1 frame) and the old head fades out 32 frames before it (down to 64 samples).
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
    R6 = 8;
    R11 = 0;
    R0 = DM(XFADE_ST_CLS, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_sp_len;
    R6 = 7;
    R11 = 0x3e8f5c29;                     // 0.28
    R4 = 1;
    COMP(R0, R4);
    IF EQ JUMP _xfade_sp_len;
    R6 = 6;
    R11 = 0x3f428f5c;                     // 0.76
    R4 = 2;
    COMP(R0, R4);
    IF EQ JUMP _xfade_sp_len;
    R11 = 0x3fb851ec;                     // 1.44
_xfade_sp_len:
    R0 = DM(XFADE_ST_WMODE, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_sp_fit;
    // a wrap's search: at least the XFD splice, the old head fades out 32 frames before the cursors' bound
    R0 = 1;
    COMP(R8, R0);
    IF NE JUMP _xfade_st_hold;            // no wrap any more: no splice
    R0 = DM(_xfade_wv + XW_LWSH);
    R6 = MIN(R6, R0);
    R2 = DM(XFADE_ST_CHI, I3);
    R2 = R2 - R1;
    R0 = DM(XFADE_ST_CLO, I3);
    R0 = R1 - R0;
    R15 = PASS R15;
    IF LT R2 = PASS R0;
    CALL _xfade_wrap_reset;
    R10 = DM(XFADE_ST_TS, I3);
    JUMP _xfade_sp_chain;
_xfade_sp_fit:
    // a search that found the head itself (within a frame) starts no splice, and the head near the sync point no search for a while
    R0 = DM(XFADE_ST_TS, I3);
    R0 = R0 - R1;
    R0 = ABS R0;
    R4 = 1;
    COMP(R0, R4);
    IF GT JUMP _xfade_sp_other;
    R0 = XFADE_SELFWAIT;
    DM(XFADE_ST_SWAIT, I3) = R0;
    JUMP _xfade_st_hold;
_xfade_sp_other:
    R12 = 2;
    R3 = 8;
    COMP(R8, R12);
    IF EQ JUMP _xfade_sp_room;
    R2 = LSHIFT R13 BY -9;
    COMP(R6, R3);
    IF GE JUMP _xfade_sp_timed;
    R4 = -R6;
    R0 = LSHIFT R13 BY R4;
    R0 = R0 + R2;
    COMP(R9, R0);
    IF GE JUMP _xfade_sp_timed;
    R6 = R6 + 1;
    COMP(R6, R3);
    IF GE JUMP _xfade_sp_timed;
    R4 = -R6;
    R0 = LSHIFT R13 BY R4;
    R0 = R0 + R2;
    COMP(R9, R0);
    IF GE JUMP _xfade_sp_timed;
    R6 = R6 + 1;
_xfade_sp_timed:
    R0 = LSHIFT R13 BY -8;
    R0 = R0 + R2;
    COMP(R9, R0);
    IF LT JUMP _xfade_st_hold;
_xfade_sp_room:
    R10 = DM(XFADE_ST_TS, I3);
    R2 = R7 - R10;
    R15 = PASS R15;
    IF LT R2 = -R2;
    R0 = 128;
    R9 = LSHIFT R14 BY -8;
    R4 = LSHIFT R14 BY -10;
    R9 = R9 + R4;
    COMP(R8, R12);
    IF NE JUMP _xfade_sp_roomy;
    R0 = 1;
    R9 = 0;
_xfade_sp_roomy:
    R2 = R2 - R0;
    COMP(R6, R3);
    IF GE JUMP _xfade_sp_head;
    R4 = -R6;
    R0 = LSHIFT R14 BY R4;
    R0 = R0 + R9;
    COMP(R2, R0);
    IF GE JUMP _xfade_sp_head;
    R6 = R6 + 1;
    COMP(R6, R3);
    IF GE JUMP _xfade_sp_head;
    R4 = -R6;
    R0 = LSHIFT R14 BY R4;
    R0 = R0 + R9;
    COMP(R2, R0);
    IF GE JUMP _xfade_sp_head;
    R6 = R6 + 1;
_xfade_sp_head:
    R2 = R7 - R1;
    R15 = PASS R15;
    IF LT R2 = -R2;
_xfade_sp_chain:
    R3 = 32;
    R4 = 6;
    COMP(R6, R4);
    IF NE JUMP _xfade_sp_h7;
    R0 = LSHIFT R14 BY -6;
    R0 = R0 + R3;
    COMP(R2, R0);
    IF GE JUMP _xfade_sp_go;
    R6 = 7;
_xfade_sp_h7:
    R4 = 7;
    COMP(R6, R4);
    IF NE JUMP _xfade_sp_h8;
    R0 = LSHIFT R14 BY -7;
    R0 = R0 + R3;
    COMP(R2, R0);
    IF GE JUMP _xfade_sp_go;
    R6 = 8;
_xfade_sp_h8:
    R4 = 8;
    COMP(R6, R4);
    IF NE JUMP _xfade_sp_go;
    R0 = LSHIFT R14 BY -8;
    R0 = R0 + R3;
    COMP(R2, R0);
    IF GE JUMP _xfade_sp_go;
    R6 = 10;
_xfade_sp_go:
    R4 = DM(XFADE_ST_CLO, I3);
    R10 = MAX(R10, R4);
    R4 = DM(XFADE_ST_CHI, I3);
    R10 = MIN(R10, R4);
    DM(XFADE_ST_T_IDX, I3) = R10;
    R0 = DM(XFADE_ST_FRAC, I3);
    R0 = LSHIFT R0 BY 16;
    DM(XFADE_ST_T_FRAC, I3) = R0;          // the head's fraction: t - h is whole frames
    R4 = 16;
    R4 = R4 - R6;
    R0 = 1;
    R0 = LSHIFT R0 BY R4;
    R0 = R0 + 1;                          // L + 1
    R4 = 111;
    R4 = R4 + R6;
    R4 = LSHIFT R4 BY 23;                 // 1 / L = 2^(R6 - 16)
    R6 = PASS R11;
    R12 = 0;
    JUMP _xfade_st_start;
_xfade_st_hold:
    R0 = DM(XFADE_ST_SWAIT, I3);
    R4 = R0 - 1;
    R0 = PASS R0;
    IF NE R0 = PASS R4;
    DM(XFADE_ST_SWAIT, I3) = R0;
    R0 = DM(XFADE_ST_HOLD, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_detect;
    R0 = R0 - 1;
    DM(XFADE_ST_HOLD, I3) = R0;
_xfade_st_detect:
    // ---- The detector (not in a search's two blocks or between a wrap's splice and the wrap): up to XFADE_HOPS hops of XFADE_HOP frames from
    // SCAN (R7) until it leads the further cursor (R2) by 2560 samples of the faster rate (R3). A hop's sums over 16 points 4 frames
    // apart of |x[p + 4] - x[p]| (R8) and |x[p]| (R9), each added to the hop before's, are an onset when either is more than
    // XFADE_FLOOR above 4 times its envelope of the hop before (an envelope: the largest sum, falling 1/16 a hop), XFADE_REFR hops
    // after the last onset, the note's start, a wrap or the detector's restart at the earliest. An onset drops a search.
    // (under a wrap's splice it runs again once the grid has wrapped, from the entry: t is the head there)
    R1 = DM(_xfade_wv + XW_HI);
    R0 = DM(XFADE_ST_WSYNC, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_on;
    R4 = 2;
    COMP(R0, R4);
    IF NE JUMP _xfade_st_go;
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_go;
    R1 = DM(XFADE_ST_T_IDX, I3);
_xfade_dt_on:
    R0 = DM(XFADE_ST_MAPPED, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_fd;
    R0 = DM(_xfade_wv + XW_COARSE);
    R0 = PASS R0;
    IF NE JUMP _xfade_st_go;
    R15 = DM(XFADE_ST_RATE, I3);
    R14 = DM(_xfade_wv + XW_ARH);
    R13 = DM(_xfade_wv + XW_ARG);
    R10 = DM(_xfade_wv + XW_GI);
    R2 = MAX(R1, R10);
    R4 = MIN(R1, R10);
    R15 = PASS R15;
    IF LT R2 = PASS R4;
    R14 = MAX(R14, R13);
    R3 = LSHIFT R14 BY -5;
    R4 = LSHIFT R14 BY -7;
    R3 = R3 + R4;
    R7 = DM(XFADE_ST_SCAN, I3);
    R0 = DM(XFADE_ST_RST, I3);            // the queue starts over (the map came or went)
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_reset;
    R4 = R2 - R7;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF GT JUMP _xfade_dt_reset;           // behind the cursors
    R4 = -R4;
    R6 = 4096;
    R6 = R6 + R3;
    COMP(R4, R6);
    IF LE JUMP _xfade_dt_hops;            // or far ahead of them (a cursor jumped): from the front again
_xfade_dt_reset:
    R7 = PASS R2;
    R0 = 0;
    DM(XFADE_ST_RST, I3) = R0;
    DM(XFADE_ST_VALID, I3) = R0;
    DM(XFADE_ST_QN, I3) = R0;
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
_xfade_dt_hops:
    R13 = XFADE_HOPS;
_xfade_dt_hop:
    R4 = R7 - R2;
    R15 = PASS R15;
    IF LT R4 = -R4;
    COMP(R4, R3);
    IF GE JUMP _xfade_dt_done;
    R15 = PASS R15;
    IF LT JUMP _xfade_dt_rev;
    R4 = XFADE_HOP;
    R4 = R7 + R4;
    R6 = DM(XFADE_ST_HI, I3);
    COMP(R4, R6);
    IF GE JUMP _xfade_dt_done;
    R12 = PASS R7;
    JUMP _xfade_dt_sum;
_xfade_dt_rev:
    R12 = XFADE_HOP;
    R12 = R7 - R12;
    R6 = DM(XFADE_ST_LO, I3);
    COMP(R12, R6);
    IF LT JUMP _xfade_dt_endm;
_xfade_dt_sum:
    CALL _xfade_hop;
    DM(_xfade_wv + XW_E1) = R0;
    DM(_xfade_wv + XW_A1) = R5;
    R8 = PASS R0;
    R9 = PASS R5;
    R4 = DM(XFADE_ST_EPREV, I3);
    DM(XFADE_ST_EPREV, I3) = R8;
    R8 = R8 + R4;
    R4 = DM(XFADE_ST_APREV, I3);
    DM(XFADE_ST_APREV, I3) = R9;
    R9 = R9 + R4;
    // The ring: the last 8 hops' own sums (2 words a hop, slot HC & 7; HC counts the hops, 8 .. 15 once 8 are in) and their totals
    R0 = DM(XFADE_ST_VALID, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_ring;
    DM(XFADE_ST_HC, I3) = R0;
    DM(XFADE_ST_S8E, I3) = R0;
    DM(XFADE_ST_S8A, I3) = R0;
    DM(XFADE_ST_SDE, I3) = R0;
    DM(XFADE_ST_SDA, I3) = R0;
    DM(XFADE_ST_SE0, I3) = R0;
    DM(XFADE_ST_SA0, I3) = R0;
    DM(XFADE_ST_SE1, I3) = R0;
    DM(XFADE_ST_SA1, I3) = R0;
_xfade_dt_ring:
    R1 = DM(XFADE_ST_HC, I3);
    R4 = 7;
    R4 = R1 AND R4;
    R4 = LSHIFT R4 BY 1;
    R6 = XFADE_ST_RING;
    R14 = R4 + R6;                        // the slot's first word
    R10 = DM(XFADE_ST_S8E, I3);
    R11 = DM(XFADE_ST_S8A, I3);
    R6 = 8;
    COMP(R1, R6);
    IF LT JUMP _xfade_dt_push;
    M4 = R14;                             // the hop that leaves
    R0 = DM(M4, I3);
    R10 = R10 - R0;
    R4 = R14 + 1;
    M4 = R4;
    R0 = DM(M4, I3);
    R11 = R11 - R0;
_xfade_dt_push:
    R0 = DM(_xfade_wv + XW_E1);
    R10 = R10 + R0;
    M4 = R14;
    DM(M4, I3) = R0;
    R0 = DM(_xfade_wv + XW_A1);
    R11 = R11 + R0;
    R4 = R14 + 1;
    M4 = R4;
    DM(M4, I3) = R0;
    DM(XFADE_ST_S8E, I3) = R10;
    DM(XFADE_ST_S8A, I3) = R11;
    R1 = R1 + 1;
    R4 = 8;
    R6 = 16;
    COMP(R1, R6);
    IF GE R1 = PASS R4;
    DM(XFADE_ST_HC, I3) = R1;
    R15 = PASS R15;
    IF GE JUMP _xfade_dt_slow;
    // ---- Reverse: an attack where two hops, less XFADE_FLOOR, are more than 4 times the two hops below them (either sum); its first
    // frame is the loud hops' low edge. XFADE_REFR hops after the last one.
    R0 = DM(XFADE_ST_VALID, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_rrefr;
    R0 = 1;
    DM(XFADE_ST_VALID, I3) = R0;
    JUMP _xfade_dt_adv;
_xfade_dt_rrefr:
    R0 = DM(XFADE_ST_REFR, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_rtest;
    R0 = R0 - 1;
    DM(XFADE_ST_REFR, I3) = R0;
    JUMP _xfade_dt_adv;
_xfade_dt_rtest:
    R4 = 4;
    COMP(R1, R4);
    IF LT JUMP _xfade_dt_adv;
    R0 = DM(XFADE_ST_QN, I3);
    COMP(R0, R4);
    IF GE JUMP _xfade_dt_adv;
    R6 = XFADE_ST_RING;
    R1 = R14 - R6;                        // twice this hop's slot
    R12 = 14;
    R14 = 2;
    R0 = R1 - R14;
    R0 = R0 AND R12;
    CALL _xfade_ring_at;
    R8 = DM(_xfade_wv + XW_E1);
    R8 = R8 + R4;
    R9 = DM(_xfade_wv + XW_A1);
    R9 = R9 + R5;                         // this hop and the one above it
    R1 = R1 - R14;
    R0 = R1 - R14;
    R0 = R0 AND R12;
    CALL _xfade_ring_at;
    R10 = PASS R4;
    R11 = PASS R5;
    R1 = R1 - R14;
    R0 = R1 - R14;
    R0 = R0 AND R12;
    CALL _xfade_ring_at;
    R10 = R10 + R4;
    R11 = R11 + R5;                       // the two hops above those
    R6 = XFADE_FLOOR;
    R10 = R10 - R6;
    R8 = LSHIFT R8 BY 2;
    COMP(R10, R8);
    IF GT JUMP _xfade_dt_rhit;
    R11 = R11 - R6;
    R9 = LSHIFT R9 BY 2;
    COMP(R11, R9);
    IF LE JUMP _xfade_dt_adv;
_xfade_dt_rhit:
    R10 = XFADE_HOP;
    R10 = R7 + R10;
    COMP(R10, R2);
    IF GE JUMP _xfade_dt_rset;            // not ahead of the cursors
    CALL _xfade_q_push;
_xfade_dt_rset:
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
    JUMP _xfade_dt_adv;
_xfade_dt_slow:
    // ---- The slow detector (soft note starts under ringing notes): the 8 hops' totals, less 4 XFADE_FLOOR, against 1.5 times their
    // envelope of 8 to 16 hops before (SE1, SA1: the envelope SDE, SDA falls 1/64 a hop and is copied every 8 hops; after an onset
    // it is the hit's own level until XFADE_REFR ends). The onset is the first of the 8 hops that is as loud by itself.
    R4 = 8;
    COMP(R1, R4);
    IF LT JUMP _xfade_dt_fast;
    R0 = DM(XFADE_ST_VALID, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_senv;
    R0 = DM(XFADE_ST_REFR, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_senv;
    R0 = DM(XFADE_ST_QN, I3);
    R4 = 4;
    COMP(R0, R4);
    IF GE JUMP _xfade_dt_senv;
    R0 = DM(XFADE_ST_SE1, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_senv;
    R12 = R0 + R0;
    R12 = R12 + R0;                       // 3 SE1
    R0 = DM(XFADE_ST_SA1, I3);
    R5 = R0 + R0;
    R5 = R5 + R0;                         // 3 SA1
    R6 = 8192;
    R4 = R10 - R6;
    R4 = ASHIFT R4 BY 1;
    COMP(R4, R12);
    IF GT JUMP _xfade_dt_shit;
    R4 = R11 - R6;
    R4 = ASHIFT R4 BY 1;
    COMP(R4, R5);
    IF LE JUMP _xfade_dt_senv;
_xfade_dt_shit:
    R10 = PASS R5;
    R6 = XFADE_ST_RING;
    R11 = R14 - R6;
    R4 = 2;
    R11 = R11 + R4;
    R4 = 14;
    R11 = R11 AND R4;                     // twice the oldest hop's slot
    R1 = 0;
_xfade_dt_sj:
    R0 = PASS R11;
    CALL _xfade_ring_at;
    R4 = LSHIFT R4 BY 4;
    COMP(R4, R12);
    IF GT JUMP _xfade_dt_sat;
    R5 = LSHIFT R5 BY 4;
    COMP(R5, R10);
    IF GT JUMP _xfade_dt_sat;
    R4 = 2;
    R11 = R11 + R4;
    R4 = 14;
    R11 = R11 AND R4;
    R1 = R1 + 1;
    R4 = 7;
    COMP(R1, R4);
    IF LT JUMP _xfade_dt_sj;
_xfade_dt_sat:
    R4 = 7;
    R4 = R4 - R1;
    R4 = LSHIFT R4 BY 6;
    R10 = R7 - R4;
    COMP(R10, R2);
    IF LE JUMP _xfade_dt_senv;            // not ahead of the cursors
    CALL _xfade_q_push;
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
_xfade_dt_senv:
    R10 = DM(XFADE_ST_S8E, I3);
    R0 = DM(XFADE_ST_SDE, I3);
    R4 = LSHIFT R0 BY -6;
    R0 = R0 - R4;
    R0 = MAX(R0, R10);
    DM(XFADE_ST_SDE, I3) = R0;
    R11 = DM(XFADE_ST_S8A, I3);
    R5 = DM(XFADE_ST_SDA, I3);
    R4 = LSHIFT R5 BY -6;
    R5 = R5 - R4;
    R5 = MAX(R5, R11);
    DM(XFADE_ST_SDA, I3) = R5;
    R4 = DM(XFADE_ST_REFR, I3);
    R4 = PASS R4;
    IF EQ JUMP _xfade_dt_snap;
    DM(XFADE_ST_SE1, I3) = R0;
    DM(XFADE_ST_SE0, I3) = R0;
    DM(XFADE_ST_SA1, I3) = R5;
    DM(XFADE_ST_SA0, I3) = R5;
    JUMP _xfade_dt_fast;
_xfade_dt_snap:
    R1 = DM(XFADE_ST_HC, I3);
    R4 = 7;
    R4 = R1 AND R4;
    IF NE JUMP _xfade_dt_fast;
    R4 = DM(XFADE_ST_SE0, I3);
    DM(XFADE_ST_SE1, I3) = R4;
    DM(XFADE_ST_SE0, I3) = R0;
    R4 = DM(XFADE_ST_SA0, I3);
    DM(XFADE_ST_SA1, I3) = R4;
    DM(XFADE_ST_SA0, I3) = R5;
_xfade_dt_fast:
    R0 = DM(XFADE_ST_VALID, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_valid;
    DM(XFADE_ST_ENV, I3) = R8;             // the first hop sets the envelopes
    DM(XFADE_ST_ENVA, I3) = R9;
    DM(XFADE_ST_ENVP, I3) = R8;
    DM(XFADE_ST_ENVAP, I3) = R9;
    R0 = 1;
    DM(XFADE_ST_VALID, I3) = R0;
    JUMP _xfade_dt_adv;
_xfade_dt_valid:
    R11 = DM(XFADE_ST_ENV, I3);
    R12 = DM(XFADE_ST_ENVA, I3);
    R0 = DM(XFADE_ST_REFR, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_test;
    R0 = R0 - 1;
    DM(XFADE_ST_REFR, I3) = R0;
    JUMP _xfade_dt_env;
_xfade_dt_test:
    R6 = XFADE_FLOOR;
    R4 = R8 - R6;
    R0 = DM(XFADE_ST_ENVP, I3);
    R0 = LSHIFT R0 BY 2;
    COMP(R4, R0);
    IF GT JUMP _xfade_dt_hit;
    R4 = R9 - R6;
    R0 = DM(XFADE_ST_ENVAP, I3);
    R0 = LSHIFT R0 BY 2;
    COMP(R4, R0);
    IF LE JUMP _xfade_dt_env;
_xfade_dt_hit:
    R0 = DM(XFADE_ST_QN, I3);
    R4 = 4;
    COMP(R0, R4);
    IF GE JUMP _xfade_dt_env;             // the queue is full
    // the onset is in this hop, or from the hop before's start when its own sums (the sums less this hop's) were above the envelopes
    R10 = PASS R7;
    R4 = DM(XFADE_ST_EPREV, I3);
    R4 = R8 - R4;
    R4 = R4 - R6;
    R0 = DM(XFADE_ST_ENVP, I3);
    COMP(R4, R0);
    IF GT JUMP _xfade_dt_early;
    R4 = DM(XFADE_ST_APREV, I3);
    R4 = R9 - R4;
    R4 = R4 - R6;
    R0 = DM(XFADE_ST_ENVAP, I3);
    COMP(R4, R0);
    IF LE JUMP _xfade_dt_queue;
_xfade_dt_early:
    R4 = XFADE_HOP;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R10 = R7 - R4;
_xfade_dt_queue:
    // Forward, the attack's point in the hops from R10 to this hop's end: the first point p, 4 frames apart, where |x[p + 4] - x[p]|
    // or |x[p + 4]| of the planes (their sum) is above 1/32 of the detector's bound (XFADE_FLOOR + 4 times the envelope), one point's
    // share; R10 when none is. (R11, R12 are the envelopes again after it.)
    R15 = PASS R15;
    IF LT JUMP _xfade_dt_qput;
    R6 = XFADE_FLOOR;
    R4 = DM(XFADE_ST_ENVAP, I3);
    R4 = LSHIFT R4 BY 2;
    R4 = R4 + R6;
    R4 = LSHIFT R4 BY -4;
    DM(_xfade_wv + XW_A1) = R4;           // |x| bound (XW_A1 is free once the ring has it)
    R11 = DM(XFADE_ST_ENVP, I3);
    R11 = LSHIFT R11 BY 2;
    R11 = R11 + R6;
    R11 = LSHIFT R11 BY -4;               // the step bound
    R14 = XFADE_HOP;
    R14 = R7 + R14;
    R5 = 4;
    R12 = PASS R10;
_xfade_dt_pt:
    COMP(R12, R14);
    IF GE JUMP _xfade_dt_qenv;
    M4 = R12;
    R0 = DM(M4, I1) (SWSE);
    R1 = DM(M4, I5) (SWSE);
    R12 = R12 + R5;
    M4 = R12;
    R4 = DM(M4, I1) (SWSE);
    R6 = DM(M4, I5) (SWSE);
    R0 = R4 - R0;
    R0 = ABS R0;
    R1 = R6 - R1;
    R1 = ABS R1;
    R0 = R0 + R1;
    COMP(R0, R11);
    IF GT JUMP _xfade_dt_ptat;
    R4 = ABS R4;
    R6 = ABS R6;
    R4 = R4 + R6;
    R1 = DM(_xfade_wv + XW_A1);
    COMP(R4, R1);
    IF LE JUMP _xfade_dt_pt;
_xfade_dt_ptat:
    R10 = R12 - R5;
_xfade_dt_qenv:
    R11 = DM(XFADE_ST_ENV, I3);
    R12 = DM(XFADE_ST_ENVA, I3);
_xfade_dt_qput:
    R0 = DM(XFADE_ST_QN, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_q1;
    DM(XFADE_ST_Q0, I3) = R10;
    JUMP _xfade_dt_queued;
_xfade_dt_q1:
    R4 = 1;
    COMP(R0, R4);
    IF NE JUMP _xfade_dt_q2;
    DM(XFADE_ST_Q1, I3) = R10;
    JUMP _xfade_dt_queued;
_xfade_dt_q2:
    R4 = 2;
    COMP(R0, R4);
    IF NE JUMP _xfade_dt_q3;
    DM(XFADE_ST_Q2, I3) = R10;
    JUMP _xfade_dt_queued;
_xfade_dt_q3:
    DM(XFADE_ST_Q3, I3) = R10;
_xfade_dt_queued:
    R0 = R0 + 1;
    DM(XFADE_ST_QN, I3) = R0;
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;
_xfade_dt_env:
    DM(XFADE_ST_ENVP, I3) = R11;
    DM(XFADE_ST_ENVAP, I3) = R12;
    R4 = LSHIFT R11 BY -4;
    R11 = R11 - R4;
    R11 = MAX(R11, R8);
    DM(XFADE_ST_ENV, I3) = R11;
    R4 = LSHIFT R12 BY -4;
    R12 = R12 - R4;
    R12 = MAX(R12, R9);
    DM(XFADE_ST_ENVA, I3) = R12;
_xfade_dt_adv:
    R4 = XFADE_HOP;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R7 = R7 + R4;
    R13 = R13 - 1;
    IF NE JUMP _xfade_dt_hop;
    JUMP _xfade_dt_done;
_xfade_dt_endm:
    // A reversed one-shot whose first frames are loud (its last two hops' |x| sums above 8 XFADE_FLOOR) ends on an attack: its
    // first frame, queued once.
    R0 = DM(XFADE_ST_LENW, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_done;
    R0 = DM(XFADE_ST_ENDM, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_dt_done;
    R0 = DM(XFADE_ST_VALID, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_dt_done;
    R1 = DM(XFADE_ST_HC, I3);
    R4 = 2;
    COMP(R1, R4);
    IF LT JUMP _xfade_dt_done;
    R0 = 1;
    DM(XFADE_ST_ENDM, I3) = R0;
    R12 = 7;
    R1 = R1 - 1;
    R0 = R1 AND R12;
    R0 = LSHIFT R0 BY 1;
    CALL _xfade_ring_at;
    R10 = PASS R5;
    R1 = R1 - 1;
    R0 = R1 AND R12;
    R0 = LSHIFT R0 BY 1;
    CALL _xfade_ring_at;
    R10 = R10 + R5;
    R4 = 16384;
    COMP(R10, R4);
    IF LE JUMP _xfade_dt_done;
    R10 = DM(XFADE_ST_LO, I3);
    COMP(R10, R2);
    IF GE JUMP _xfade_dt_done;
    R0 = DM(XFADE_ST_QN, I3);
    R4 = 4;
    COMP(R0, R4);
    IF GE JUMP _xfade_dt_done;
    CALL _xfade_q_push;
_xfade_dt_done:
    DM(XFADE_ST_SCAN, I3) = R7;
    JUMP _xfade_st_go;
_xfade_fd:
    // ---- The map's feeder (instead of the detector; also in a search's blocks): the list's onsets from SCAN (R7) to the further
    // cursor's (R2) lead (the detector's + XFADE_MAP_LEAD frames, inside the region: R8) join the queue in the order of play while it
    // has room; SCAN is the last one queued, or the lead's end when none is left before it. R9 is the cursor into the list (the next
    // onset in the order of play), kept while SCAN and the direction are what the feeder left (XFADE_ST_MSCAN), else looked up.
    R15 = DM(XFADE_ST_RATE, I3);
    R14 = DM(_xfade_wv + XW_ARH);
    R13 = DM(_xfade_wv + XW_ARG);
    R10 = DM(_xfade_wv + XW_GI);
    R2 = MAX(R1, R10);
    R4 = MIN(R1, R10);
    R15 = PASS R15;
    IF LT R2 = PASS R4;
    R14 = MAX(R14, R13);
    R3 = LSHIFT R14 BY -5;
    R4 = LSHIFT R14 BY -7;
    R3 = R3 + R4;
    R4 = XFADE_MAP_LEAD;
    R3 = R3 + R4;
    CALL _xfade_map_open;
    R7 = DM(XFADE_ST_SCAN, I3);
    R0 = DM(XFADE_ST_RST, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_fd_reset;
    R4 = R2 - R7;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF GT JUMP _xfade_fd_reset;           // behind the cursors
    R4 = -R4;
    R6 = 4096;
    R6 = R6 + R3;
    COMP(R4, R6);
    IF LE JUMP _xfade_fd_to;              // or far ahead of them: from the front again
_xfade_fd_reset:
    R7 = PASS R2;
    R0 = 0;
    DM(XFADE_ST_RST, I3) = R0;
    DM(XFADE_ST_QN, I3) = R0;
    R0 = -1;
    DM(XFADE_ST_MSCAN, I3) = R0;           // (no SCAN: the cursor is looked up)
_xfade_fd_to:
    R8 = R2 + R3;
    R6 = DM(XFADE_ST_HI, I3);
    R6 = R6 - 1;
    R8 = MIN(R8, R6);
    R15 = PASS R15;
    IF GE JUMP _xfade_fd_key;
    R8 = R2 - R3;
    R6 = DM(XFADE_ST_LO, I3);
    R8 = MAX(R8, R6);
_xfade_fd_key:
    R6 = LSHIFT R7 BY 1;                  // SCAN and the direction, as MSCAN holds them
    R15 = PASS R15;
    IF LT R6 = R6 + 1;
    R9 = DM(XFADE_ST_MI, I3);
    R0 = DM(XFADE_ST_MSCAN, I3);
    COMP(R0, R6);
    IF EQ JUMP _xfade_fd_feed;
    // forward: the first onset above SCAN; reverse: the last one below it
    R5 = PASS R7;
    R15 = PASS R15;
    IF GE R5 = R5 + 1;
    CALL _xfade_map_lb;
    R15 = PASS R15;
    IF LT R9 = R9 - 1;
_xfade_fd_feed:
    R9 = PASS R9;
    IF LT JUMP _xfade_fd_none;
    COMP(R9, R12);
    IF GE JUMP _xfade_fd_none;
    R0 = R11 + R9;
    M4 = R0;
    R10 = DM(M4, I0);
    R10 = R10 AND R13;
    R4 = R8 - R10;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF LT JUMP _xfade_fd_none;            // past the lead
    R0 = DM(XFADE_ST_QN, I3);
    R4 = 4;
    COMP(R0, R4);
    IF GE JUMP _xfade_fd_done;            // the queue is full: SCAN stays
    CALL _xfade_q_push;
    R7 = PASS R10;
    R0 = 0;
    DM(XFADE_ST_STAGE, I3) = R0;           // an onset drops a search
    R4 = 1;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R9 = R9 + R4;
    JUMP _xfade_fd_feed;
_xfade_fd_none:
    R4 = R8 - R7;
    R15 = PASS R15;
    IF LT R4 = -R4;
    R4 = PASS R4;
    IF GT R7 = PASS R8;
_xfade_fd_done:
    DM(XFADE_ST_SCAN, I3) = R7;
    DM(XFADE_ST_MI, I3) = R9;
    R6 = LSHIFT R7 BY 1;
    R15 = PASS R15;
    IF LT R6 = R6 + 1;
    DM(XFADE_ST_MSCAN, I3) = R6;
_xfade_st_go:
#ifdef XFADE_ENV
    // ---- The envelope gain (the model's `env`), forward only, not in a search's block (the gain holds). The head, the grid and a
    // splice's t each keep a level window: the sums of |x| of the last 24 hops of 64 frames behind the cursor. Level = the
    // window's mean + 32 a point. The gain's target is grid level / head level (the head's fading to t's with the splice's
    // samples), within 1/4 .. 4, 1 inside 0.89 .. 1.12, scaled by the cursors' distance (none within 128 frames, all from 384) and
    // one-sided: a head ahead of the grid is only lifted, one behind only lowered. 1 during a wrap, an onset's splice or with an
    // empty window. The gain moves half way to the target a block; to 1 at once in the block a sync point is taken (P moved).
    R12 = 0;
    R15 = DM(XFADE_ST_RATE, I3);
    R15 = PASS R15;
    IF LT JUMP _xfade_ev_set;
    R0 = DM(_xfade_wv + XW_COARSE);
    R0 = PASS R0;
    IF NE JUMP _xfade_ev_out;
    R0 = DM(XFADE_ST_EV_MOVE, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_ev_kept;
    DM(XFADE_ST_EV_MOVE, I3) = R12;        // a splice ended: t's window is the head's
    DM(XFADE_ST_EV_FILL, I3) = R12;
    R4 = XFADE_ST_EV_T;
    R6 = XFADE_ST_EV_H;
    R13 = XFADE_EV_WIN;
_xfade_ev_copy:
    M4 = R4;
    R0 = DM(M4, I3);
    M4 = R6;
    DM(M4, I3) = R0;
    R4 = R4 + 1;
    R6 = R6 + 1;
    R13 = R13 - 1;
    IF NE JUMP _xfade_ev_copy;
_xfade_ev_kept:
    R8 = DM(XFADE_ST_P, I3);
    R10 = DM(XFADE_ST_T_IDX, I3);
    R13 = 2;                              // the windows that follow: the head's, the grid's
    R0 = DM(XFADE_ST_SPL, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_ev_follow;
    R13 = 3;                              // and t's
    R4 = 1;
    COMP(R0, R4);
    IF NE JUMP _xfade_ev_filling;
    // a splice starts: t's window is the hops behind t, 24 at most, back to the last onset and the sample's start
    R0 = 0;
    DM(XFADE_ST_EV_T, I3) = R10;
    DM(XFADE_ST_EV_TC, I3) = R0;
    DM(XFADE_ST_EV_TS, I3) = R0;
    R3 = LSHIFT R10 BY -6;
    R6 = XFADE_EV_RING;
    R3 = MIN(R3, R6);
    R0 = R10 - R8;
    R6 = LSHIFT R0 BY -6;
    R0 = PASS R0;
    IF LT R6 = PASS R3;
    R3 = MIN(R3, R6);
    DM(XFADE_ST_EV_FILL, I3) = R3;
_xfade_ev_filling:
    // the oldest first, 8 a block; the window follows t once they are in
    R3 = DM(XFADE_ST_EV_FILL, I3);
    R3 = PASS R3;
    IF EQ JUMP _xfade_ev_follow;
    R13 = 2;
    R0 = LSHIFT R3 BY 6;
    R7 = DM(XFADE_ST_EV_T, I3);
    R7 = R7 - R0;
    R2 = XFADE_EV_FILLS;
    R2 = MIN(R2, R3);
    R3 = R3 - R2;
    DM(XFADE_ST_EV_FILL, I3) = R3;
    R3 = PASS R2;
    R14 = XFADE_ST_EV_T;
_xfade_ev_fill:
    R12 = PASS R7;
    CALL _xfade_ev_hop;
    R4 = XFADE_EV_HOP;
    R7 = R7 + R4;
    R3 = R3 - 1;
    IF NE JUMP _xfade_ev_fill;
_xfade_ev_follow:
    R14 = XFADE_ST_EV_H;
    R7 = DM(_xfade_wv + XW_HI);
    R9 = DM(_xfade_wv + XW_GI);
_xfade_ev_win:
    // the window R14 follows its cursor R7 by whole hops, 3 a block; a cursor that jumped (behind the window, or 512 frames
    // on) starts it over, and so does the hop that holds the last onset
    M4 = R14;
    R2 = DM(M4, I3);
    R4 = R7 - R2;
    IF LT JUMP _xfade_ev_jump;
    R6 = XFADE_EV_JUMP;
    COMP(R4, R6);
    IF LT JUMP _xfade_ev_hops;
_xfade_ev_jump:
    R0 = 0;
    M4 = R14;
    DM(M4, I3) = R7;
    R4 = R14 + 1;
    M4 = R4;
    DM(M4, I3) = R0;
    R4 = R4 + 1;
    M4 = R4;
    DM(M4, I3) = R0;
    JUMP _xfade_ev_next;
_xfade_ev_hops:
    R3 = XFADE_EV_HOPS;
_xfade_ev_more:
    R4 = R7 - R2;
    R6 = XFADE_EV_HOP;
    COMP(R4, R6);
    IF LT JUMP _xfade_ev_next;
    R12 = PASS R2;
    R2 = R2 + R6;
    M4 = R14;
    DM(M4, I3) = R2;
    R4 = R8 - R12;
    IF LT JUMP _xfade_ev_sum;
    COMP(R4, R6);
    IF GE JUMP _xfade_ev_sum;
    R0 = 0;
    R4 = R14 + 1;
    M4 = R4;
    DM(M4, I3) = R0;
    R4 = R4 + 1;
    M4 = R4;
    DM(M4, I3) = R0;
_xfade_ev_sum:
    CALL _xfade_ev_hop;
    R3 = R3 - 1;
    IF NE JUMP _xfade_ev_more;
_xfade_ev_next:
    R4 = XFADE_EV_WIN;
    R14 = R14 + R4;
    R7 = PASS R9;
    R9 = PASS R10;
    R13 = R13 - 1;
    IF NE JUMP _xfade_ev_win;
    // the target - 1 (F12)
    R12 = 0;
    R0 = DM(XFADE_ST_P, I3);
    R4 = DM(XFADE_ST_EV_P, I3);
    DM(XFADE_ST_EV_P, I3) = R0;
    COMP(R0, R4);
    IF NE JUMP _xfade_ev_set;             // a sync point was taken: 1 at once
    R0 = DM(XFADE_ST_WSYNC, I3);
    R0 = PASS R0;
    IF NE JUMP _xfade_ev_slew;
    R1 = DM(XFADE_ST_EV_HC, I3);
    R1 = PASS R1;
    IF EQ JUMP _xfade_ev_slew;
    R2 = DM(XFADE_ST_EV_GC, I3);
    R2 = PASS R2;
    IF EQ JUMP _xfade_ev_slew;
    R7 = DM(XFADE_ST_SPL, I3);
    R7 = PASS R7;
    IF EQ JUMP _xfade_ev_lv;
    R0 = DM(XFADE_ST_L1, I3);
    R4 = 65;
    COMP(R0, R4);
    IF LE JUMP _xfade_ev_slew;            // an onset's splice
_xfade_ev_lv:
    // a window's level times its hops: its sum + 256 a hop (F8 the grid's, F9 the head's, F11 t's; F1, F2, F3 their hops)
    R6 = XFADE_EV_RING;
    R1 = MIN(R1, R6);
    R2 = MIN(R2, R6);
    R0 = DM(XFADE_ST_EV_GS, I3);
    R4 = LSHIFT R2 BY 8;
    R0 = R0 + R4;
    F8 = FLOAT R0;
    R0 = DM(XFADE_ST_EV_HS, I3);
    R4 = LSHIFT R1 BY 8;
    R0 = R0 + R4;
    F9 = FLOAT R0;
    F1 = FLOAT R1;
    F2 = FLOAT R2;
    F8 = F8 * F1;                         // the target's numerator
    F10 = F9 * F2;                        // and denominator
    R7 = PASS R7;
    IF EQ JUMP _xfade_ev_div;
    R3 = DM(XFADE_ST_EV_TC, I3);
    R3 = PASS R3;
    IF EQ JUMP _xfade_ev_div;
    R3 = MIN(R3, R6);                     // a splice: the head's level fades to t's with its samples (n / L)
    R0 = DM(XFADE_ST_EV_TS, I3);
    R4 = LSHIFT R3 BY 8;
    R0 = R0 + R4;
    F11 = FLOAT R0;
    F3 = FLOAT R3;
    F8 = F8 * F3;
    F9 = F9 * F3;
    F11 = F11 * F1;
    F11 = F11 - F9;
    F7 = FLOAT R7;
    F4 = DM(XFADE_ST_INVL, I3);
    F7 = F7 * F4;
    F11 = F11 * F7;
    F9 = F9 + F11;
    F10 = F9 * F2;
_xfade_ev_div:
    // 1 / F10 without the hardware seed (the model follows it bit for bit): the mantissa m in [1, 2), y = 24/17 - 8/17 m, two
    // Newton steps (error 1e-5), times 2^-exponent
    R0 = LSHIFT R10 BY -23;
    R4 = 0x007fffff;
    R10 = R10 AND R4;
    R4 = 0x3f800000;
    R10 = R10 OR R4;
    R4 = 0x3ef0f0f1;                      // 8 / 17
    F5 = F10 * F4;
    R4 = 0x3fb4b4b5;                      // 24 / 17
    F5 = F4 - F5;
    R6 = 0x40000000;
    F4 = F10 * F5;
    F4 = F6 - F4;
    F5 = F5 * F4;
    F4 = F10 * F5;
    F4 = F6 - F4;
    F5 = F5 * F4;
    R4 = 254;
    R0 = R4 - R0;
    R0 = LSHIFT R0 BY 23;
    F5 = F5 * F0;
    F8 = F8 * F5;                         // grid level / head level
    R4 = 0x3e800000;
    F8 = MAX(F8, F4);
    R4 = 0x40800000;
    F8 = MIN(F8, F4);
    R4 = 0x3f800000;
    F12 = F8 - F4;
    R4 = 0x3f63d70a;                      // 0.89
    COMP(F8, F4);
    IF LE JUMP _xfade_ev_band;
    R4 = 0x3f8f5c29;                      // 1.12
    COMP(F8, F4);
    IF GE JUMP _xfade_ev_band;
    R12 = 0;
_xfade_ev_band:
    // the head's frames ahead of the grid (R0; in a loop the short way round) scale it and choose its side
    R0 = DM(_xfade_wv + XW_HI);
    R4 = DM(_xfade_wv + XW_GI);
    R0 = R0 - R4;
    R4 = DM(XFADE_ST_LENW, I3);
    R6 = LSHIFT R4 BY -1;
    COMP(R0, R6);
    IF GT R0 = R0 - R4;
    R6 = -R6;
    COMP(R0, R6);
    IF LT R0 = R0 + R4;
    R4 = ABS R0;
    R6 = XFADE_EV_NEAR;
    R4 = R4 - R6;
    R6 = 0;
    R4 = MAX(R4, R6);
    R6 = XFADE_EV_FULL;
    R4 = MIN(R4, R6);
    R6 = -8;
    F4 = FLOAT R4 BY R6;
    F12 = F12 * F4;
    R4 = 0;
    R0 = PASS R0;
    IF GT JUMP _xfade_ev_lift;
    F12 = MIN(F12, F4);
    JUMP _xfade_ev_slew;
_xfade_ev_lift:
    F12 = MAX(F12, F4);
_xfade_ev_slew:
    F0 = DM(XFADE_ST_EV_EG, I3);
    F12 = F12 - F0;
    R4 = 0x3f000000;
    F12 = F12 * F4;
    F12 = F0 + F12;
_xfade_ev_set:
    DM(XFADE_ST_EV_EG, I3) = F12;
_xfade_ev_out:
#endif
    // ---- 32 samples
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = DM(DK_IN_W_OUT_R, I2);
    I4 = R0;
    R3 = -15;
    R15 = -16;
    R1 = DM(_xfade_wv + XW_HI);
    R2 = DM(XFADE_ST_FRAC, I3);
    R2 = LSHIFT R2 BY 16;
    R10 = DM(XFADE_ST_G_IDX, I3);
    R11 = DM(XFADE_ST_G_FRAC, I3);
    R11 = LSHIFT R11 BY 16;
    R8 = 32;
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
    // w = (1 - cos(pi x)) / 2, x = (n - 1) / L, as 1/2 + y (b1 + y2 (b3 + y2 (b5 + y2 b7))), y = x - 1/2 (sin to degree 7: error 8e-5)
    R0 = R0 - 1;
    F0 = FLOAT R0;
    F4 = DM(XFADE_ST_INVL, I3);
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
    R4 = 0x3f800000;
    F9 = F4 - F0;
    F9 = F9 * F0;
    F4 = DM(XFADE_ST_LIFT, I3);
    F9 = F9 * F4;                         // u = (1 - w) w lift: the two grains' power where they do not correlate
    R7 = DM(XFADE_ST_T_IDX, I3);
    R14 = DM(XFADE_ST_T_FRAC, I3);
    XFADE_ST_AT(R14);
    R5 = DM(XFADE_ST_ADD, I3);
    R5 = PASS R5;
    IF NE JUMP _xfade_st_add;
    XFADE_ST_READ_L;
    F6 = DM(0, I0);
    F4 = F4 - F6;
    F4 = F4 * F0;
    F4 = F4 + F6;                         // h + w (t - h), left
    F6 = F4 * F9;
    F4 = F6 + F4;
    DM(0, I0) = F4;
    XFADE_ST_READ_R;
    F6 = DM(0, I4);
    F4 = F4 - F6;
    F4 = F4 * F0;
    F4 = F4 + F6;
    F6 = F4 * F9;
    F4 = F6 + F4;
    DM(0, I4) = F4;                       // right
    JUMP _xfade_st_adv_t;
_xfade_st_add:
    XFADE_ST_READ_L;
    F6 = DM(0, I0);
    F14 = F6 * F0;
    F6 = F6 - F14;
    F4 = F6 + F4;                         // h - w h + t, left
    DM(0, I0) = F4;
    XFADE_ST_READ_R;
    F6 = DM(0, I4);
    F14 = F6 * F0;
    F6 = F6 - F14;
    F4 = F6 + F4;
    DM(0, I4) = F4;                       // right
_xfade_st_adv_t:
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
    R4 = DM(XFADE_ST_L1, I3);
    COMP(R0, R4);
    IF LT JUMP _xfade_st_spl_on;
    R1 = PASS R7;                         // the splice is complete: the head is t
    R2 = PASS R14;
    R0 = 0;
    DM(XFADE_ST_SPL, I3) = R0;
#ifdef XFADE_ENV
    DM(XFADE_ST_EV_MOVE, I3) = R4;         // (L + 1: not 0) t's level window is the head's
#endif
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
    // a loop's grid that ends the block behind where it started has wrapped: the wrap's splice is done (1 to 2), or owed when there
    // was none and the grid started inside the region (3; a turn of START or LEN that moved the region off the grid owes none)
    R0 = DM(XFADE_ST_LENW, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_stored;
    R4 = DM(_xfade_wv + XW_GI);
    R0 = R10 - R4;
    R6 = DM(XFADE_ST_RATE, I3);
    R6 = PASS R6;
    IF LT R0 = -R0;
    R0 = PASS R0;
    IF GE JUMP _xfade_st_stored;
    R6 = 2;
    R0 = DM(XFADE_ST_WSYNC, I3);
    R0 = PASS R0;
    IF EQ JUMP _xfade_st_unspliced;
    R12 = 1;
    COMP(R0, R12);
    IF NE JUMP _xfade_st_stored;
    JUMP _xfade_st_wsync;
_xfade_st_unspliced:
    R0 = DM(XFADE_ST_LO, I3);
    COMP(R4, R0);
    IF LT JUMP _xfade_st_stored;
    R0 = DM(XFADE_ST_HI, I3);
    COMP(R4, R0);
    IF GE JUMP _xfade_st_stored;
    R6 = 3;
_xfade_st_wsync:
    DM(XFADE_ST_WSYNC, I3) = R6;
_xfade_st_stored:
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
    R5 = 0;
    R9 = 0;
    NOP;
    JUMP _xfade_xf_done;

// A hop's sums from frame R12 (17 points 4 frames apart): R0 = the sum of |x[p + 4] - x[p]|, R5 = of |x[p]| over the first 16; of a
// stereo sample the mean of the two planes' sums (a sound on one side counts; a mono sample reads its plane once). Clobbers R4, R6, R11, R12.
_xfade_hop:
    DM(_xfade_wv + XW_HOP) = R12;
    R0 = 0;
    R5 = 0;
    M4 = R12;
    R11 = DM(M4, I1) (SWSE);
    R6 = 4;
    LCNTR = 16, DO _xfade_hop_pt UNTIL LCE;
        R12 = R12 + R6;
        R4 = ABS R11;
        R5 = R5 + R4;
        M4 = R12;
        R4 = DM(M4, I1) (SWSE);
        R11 = R4 - R11;
        R11 = ABS R11;
        R0 = R0 + R11;
_xfade_hop_pt: R11 = PASS R4;
    R4 = I1;
    R6 = I5;
    COMP(R4, R6);
    IF EQ JUMP _xfade_hop_out;
    R12 = DM(_xfade_wv + XW_HOP);
    M4 = R12;
    R11 = DM(M4, I5) (SWSE);
    R6 = 4;
    LCNTR = 16, DO _xfade_hop_ptr UNTIL LCE;
        R12 = R12 + R6;
        R4 = ABS R11;
        R5 = R5 + R4;
        M4 = R12;
        R4 = DM(M4, I5) (SWSE);
        R11 = R4 - R11;
        R11 = ABS R11;
        R0 = R0 + R11;
_xfade_hop_ptr: R11 = PASS R4;
    R0 = LSHIFT R0 BY -1;
    R5 = LSHIFT R5 BY -1;
_xfade_hop_out:
    RTS;

#ifdef XFADE_ENV
// The hop from frame R12 joins the level window whose first state word is R14 (the next hop's frame, the hops, their sum, 24 slots):
// the sum of |x| over 8 points 8 frames apart, of a stereo sample the mean of the planes' sums. The window is the last 24 hops (the
// hops count 24 .. 47 once 24 are in; the slot is the count modulo 24). Clobbers R0, R4, R5, R6, R11, R12.
_xfade_ev_hop:
    R5 = 0;
    R11 = PASS R12;
    R6 = XFADE_EV_GAP;
    LCNTR = XFADE_EV_PTS, DO _xfade_ev_pt UNTIL LCE;
        M4 = R12;
        R4 = DM(M4, I1) (SWSE);
        R4 = ABS R4;
        R12 = R12 + R6;
_xfade_ev_pt: R5 = R5 + R4;
    R4 = I1;
    R0 = I5;
    COMP(R4, R0);
    IF EQ JUMP _xfade_ev_push;
    R12 = PASS R11;
    LCNTR = XFADE_EV_PTS, DO _xfade_ev_ptr UNTIL LCE;
        M4 = R12;
        R4 = DM(M4, I5) (SWSE);
        R4 = ABS R4;
        R12 = R12 + R6;
_xfade_ev_ptr: R5 = R5 + R4;
    R5 = LSHIFT R5 BY -1;
_xfade_ev_push:
    R0 = R14 + 1;
    M4 = R0;
    R11 = DM(M4, I3);                     // the hops
    R0 = R0 + 1;
    M4 = R0;
    R12 = DM(M4, I3);                     // the sum
    R4 = R0 + 1;
    R4 = R4 + R11;                        // the slot's word
    R6 = XFADE_EV_RING;
    COMP(R11, R6);
    IF LT JUMP _xfade_ev_new;
    R4 = R4 - R6;
    M4 = R4;
    R6 = DM(M4, I3);                      // the hop that leaves
    R12 = R12 - R6;
_xfade_ev_new:
    M4 = R4;
    DM(M4, I3) = R5;
    R12 = R12 + R5;
    M4 = R0;
    DM(M4, I3) = R12;
    R11 = R11 + 1;
    R6 = XFADE_EV_RING2;
    COMP(R11, R6);
    IF LT JUMP _xfade_ev_cnt;
    R11 = XFADE_EV_RING;
_xfade_ev_cnt:
    R0 = R0 - 1;
    M4 = R0;
    DM(M4, I3) = R11;
    RTS;
#endif

// The sums of the ring slot whose number, doubled, is R0: R4 = of |x[p + 4] - x[p]|, R5 = of |x[p]|. Clobbers R6.
_xfade_ring_at:
    R6 = XFADE_ST_RING;
    R6 = R6 + R0;
    M4 = R6;
    R4 = DM(M4, I3);
    R6 = R6 + 1;
    M4 = R6;
    R5 = DM(M4, I3);
    RTS;

// The voice's list in _xfade_map (XW_MOFF is set: the voice is mapped): I0 = _xfade_map, R11 = the word of its first onset, R12 = the
// number of onsets, R13 = the mask of an onset's frame. Clobbers R0, M4.
_xfade_map_open:
    R0 = _xfade_map;
    R0 = LSHIFT R0 BY -2;
    I0 = R0;
    R11 = DM(_xfade_wv + XW_MOFF);
    R11 = R11 + 1;
    M4 = R11;
    R13 = 0x0fffffff;
    R11 = R11 + 1;
    R12 = DM(M4, I0);
    R0 = 256;                             // (the scan's cap: a list never holds more)
    R12 = MIN(R12, R0);
    RTS;

// R9 = the first onset of the list (after _xfade_map_open) whose frame is R5 or more, R12 when none is. Clobbers R0, R4, R6, M4.
_xfade_map_lb:
    R9 = 0;
    R6 = PASS R12;
_xfade_map_lbs:
    COMP(R9, R6);
    IF GE JUMP _xfade_map_lbd;
    R4 = R9 + R6;
    R4 = LSHIFT R4 BY -1;
    R0 = R11 + R4;
    M4 = R0;
    R0 = DM(M4, I0);
    R0 = R0 AND R13;
    COMP(R0, R5);
    IF GE JUMP _xfade_map_lbh;
    R9 = R4 + 1;
    JUMP _xfade_map_lbs;
_xfade_map_lbh:
    R6 = PASS R4;
    JUMP _xfade_map_lbs;
_xfade_map_lbd:
    RTS;

// R10 joins the queue (the caller has checked that it holds fewer than 4). Clobbers R0, R4.
_xfade_q_push:
    R0 = DM(XFADE_ST_QN, I3);
    R4 = XFADE_ST_Q0;
    R4 = R4 + R0;
    M4 = R4;
    DM(M4, I3) = R10;
    R0 = R0 + 1;
    DM(XFADE_ST_QN, I3) = R0;
    RTS;

// A loop's wrap is spliced: the detector starts over at the entry, which counts as the last onset; HOLD runs, and no other wrap splice
// starts until the grid is clear of the bound (WSYNC 2: a search's wrap; the timed one sets its own). Clobbers R0.
_xfade_wrap_reset:
    R0 = DM(_xfade_wv + XW_ENTRY);
    DM(XFADE_ST_SCAN, I3) = R0;
    DM(XFADE_ST_P, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_VALID, I3) = R0;
    DM(XFADE_ST_QN, I3) = R0;
    DM(XFADE_ST_STAGE, I3) = R0;
    DM(XFADE_ST_PERC, I3) = R0;
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
    R0 = 2;
    DM(XFADE_ST_WSYNC, I3) = R0;
    RTS;

// The queue's first onset leaves it. Clobbers R0.
_xfade_q_pop:
    R0 = DM(XFADE_ST_Q1, I3);
    DM(XFADE_ST_Q0, I3) = R0;
    R0 = DM(XFADE_ST_Q2, I3);
    DM(XFADE_ST_Q1, I3) = R0;
    R0 = DM(XFADE_ST_Q3, I3);
    DM(XFADE_ST_Q2, I3) = R0;
    R0 = DM(XFADE_ST_QN, I3);
    R0 = R0 - 1;
    DM(XFADE_ST_QN, I3) = R0;
    RTS;

// The stretch's state at the cursor (a note-on, and every block that does not stretch): no splice or search, the detector and the last
// onset at the cursor, HOLD running. Clobbers R0.
_xfade_st_reset:
    R0 = DM(XFADE_ST_INDEX, I3);
    DM(XFADE_ST_SCAN, I3) = R0;
    DM(XFADE_ST_P, I3) = R0;
    R0 = 0;
    DM(XFADE_ST_VALID, I3) = R0;
    DM(XFADE_ST_QN, I3) = R0;
    DM(XFADE_ST_STAGE, I3) = R0;
    DM(XFADE_ST_WSYNC, I3) = R0;
    DM(XFADE_ST_ENDM, I3) = R0;
    DM(XFADE_ST_SWAIT, I3) = R0;
    DM(XFADE_ST_PERC, I3) = R0;
    DM(XFADE_ST_MAPPED, I3) = R0;          // the map is looked at again (the queue starts over)
    DM(XFADE_ST_PARK, I3) = R0;
    DM(XFADE_ST_DK, I3) = R0;
    DM(XFADE_ST_DK0, I3) = R0;
#ifdef XFADE_ENV
    DM(XFADE_ST_EV_EG, I3) = R0;           // no envelope gain: a block's ramp back to 1
#endif
    R0 = XFADE_REFR;
    DM(XFADE_ST_REFR, I3) = R0;
    R0 = XFADE_HOLD;
    DM(XFADE_ST_HOLD, I3) = R0;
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
#ifndef XFADE_ENV
    R1 = DM(XFADE_ST_DONE, I3);            // done now
    R2 = 0x3c55c8e7;                      // G / 31 = 0.4045 / 31 = 0.013048387 (float32)
    R0 = 0;                               // step 0: a constant gain
    R1 = PASS R1;
    IF NE R0 = PASS R2;                   // the ending block: the end ramp
    R1 = DK_SAMPLE_STOCK_GAIN;
    // the wait at a sync point (the stretch with the map): the level l = 1 - DK / 2 moves from the last block's to this block's over the
    // block: start G l0, step G (l0 - l1) / 32; the end ramp from G l0. With no wait these are the values above, bit for bit.
    R4 = DM(XFADE_ST_DK0, I3);
    R6 = DM(XFADE_ST_DK, I3);
    R3 = R4 OR R6;
    R3 = PASS R3;
    IF EQ JUMP _xfade_gain_set;
    F8 = FLOAT R4;
    R2 = 0x3f000000;
    F8 = F8 * F2;
    R2 = 0x3f800000;
    F8 = F2 - F8;                         // l0
    F1 = F1 * F8;
    R0 = PASS R0;
    IF NE JUMP _xfade_gain_end;
    R4 = R6 - R4;
    F4 = FLOAT R4;
    R2 = 0x3bcf1aa0;                      // G / 64
    F0 = F4 * F2;
    JUMP _xfade_gain_set;
_xfade_gain_end:
    F0 = F0 * F8;
_xfade_gain_set:
#endif
#ifdef XFADE_ENV
    // the same times the envelope gain e (state: e - 1), which moves from the last block's to this block's over the block: start
    // G e0, step G (e0 - e1) / 32; the end ramp from G e0. With e = 1 these are the values above, bit for bit.
    F4 = DM(XFADE_ST_EV_EG0, I3);
    F6 = DM(XFADE_ST_EV_EG, I3);
    DM(XFADE_ST_EV_EG0, I3) = F6;
    F0 = F4 - F6;
    R2 = 0x3c4f1aa0;                      // G / 32
    F0 = F0 * F2;
    R2 = 0x3f800000;
    F4 = F4 + F2;                         // e0
    R2 = 0x3c55c8e7;                      // G / 31
    F2 = F2 * F4;
    R1 = DM(XFADE_ST_DONE, I3);
    R1 = PASS R1;
    IF NE R0 = PASS R2;                   // the ending block: the end ramp
    R1 = DK_SAMPLE_STOCK_GAIN;
    F1 = F1 * F4;
#endif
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
    DM(XFADE_ST_SLOT, I3) = R0;            // its onset map (0: the pool's entry 0)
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
    CALL _xfade_st_reset;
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
//        2 the gain (float32, velocity / 32512; 0 in the note's last block: it fades out), 3 the level of the note's own amp envelope
//        at the end of this block (the gain ramps to gain x level), 4 unused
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
    F1 = DM(3, I2);                       // the note's own amp envelope level at the end of this block
    F2 = F2 * F1;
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
// The stretch's work words of one block: _xfade_ws 0 .. 31 a search's reference segment, 32 .. 124 the coarse search's points; _xfade_wv
// the block's values (the XW_* offsets).
.PKBSS _xfade_map, 69632;                        // (the first bss: src/map.c writes it by its offset, 0) the onset maps: see XFADE_MAP_DIR
.PKBSS _xfade_ws, 512;
.PKBSS _xfade_wv, 128;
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
