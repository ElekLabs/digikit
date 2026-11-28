// jrs/wave: a wavetable oscillator, a mono machine of the SDK contract (<dk/gen/machine.h>). The adapter of core/dsp-voice calls
// `_wave_note_on` once per note and `_wave_render` once per block with R4 = this voice's state, R8 = the `dk_voice_in` (pitch in
// semitones << 8 with the stock TUNE folded in, velocity, the output block), R12 = the six parameter words POS A, POS B, BLND, WARP, DET,
// TBL (unit << 8: 0 .. 0x7f00 = UI 0 .. 127; TBL is 0 .. 7).
//
// Tables. A table is an entry of the module's sample pool (<dk/sample/pool.h>; the records are in `_wave_sample_rec`, the control sets
// in `_wave_sample_ctl`), read as packed PCM16 (left plane). TBL picks a pair: table A is entry 2 * TBL, table B entry 2 * TBL + 1; with
// no usable table B both oscillators read table A. An entry of n * WAVE_MIP_FRAME frames (n 1 .. 64) is a table with mips (wave_params.h):
// level k of frame j starts at n * cum(k) + j * size(k), size(k) = 2048 for k < 5, else 32768 >> k, cum(k) = 2048 k for k < 5, else
// 12288 - (65536 >> k). Any other entry is a raw table of frames / 2048 frames (64 at most) of 2048 samples without mips: it plays
// level 0 at every pitch, so it aliases above the lowest notes. `note_on` latches the pair (the epochs of both entries); every block
// checks the admission and the epochs, acquires the entries, reads and releases them, as XFADE and SHOT do. A refused admission or a
// stale token (the entry was loaded again) makes the block silent and ends the voice with DK_DONE.
//
// One oscillator is two table readers, A and B, mixed by BLND. A reader: a 32-bit phase runs at the note's frequency (B: times the DET
// ratio); the phase q = phase / 2^32 - 1/2 is bent by WARP into g = q (c1 + c3 q^2) with c1 = 1 - a / 2, c3 = 2 a (a = 2 w for
// WARP w in 0 .. 1, a = w for -1 .. 0: g(-1/2) = -1/2, g(1/2) = 1/2, the slope is the same at both ends, so the bend has no kink);
// the read position is (g + 1/2) size in the frames j and j + 1 of the level that holds no harmonic above half the sample rate at the
// steepest slope of g: four reads (two frames times two neighbours) and a linear interpolation in both directions. The level is
// k = floor(log2(2048 f s / 48000)) + 1 clamped to 0 .. 10, f the reader's frequency, s the largest slope of g in the block.
// POS runs over the frames 0 .. n - 1. BLND, WARP, the frame weight and the gain ramp per sample over the block; a reader moves at most
// one frame per block and its frame pair is fixed within a block, so a jump of POS glides over the frames between (0.67 ms each).
// A reader whose BLND weight is 0 over the whole block is not rendered.
//
// The second note (PARA): `_wave_note2` adds a second oscillator to a block that `_wave_render` wrote for the same voice state, with its
// own pitch, gain and POS offsets (the interface is at the routine). The upstream build never calls it; the device-test build offers it to
// core/voice-pool (sdk/dsp/contract/dk_para.inc).
//
// State per voice (WV_ST_WORDS words, all cleared at note-on): the WV_ST_* words below. The block values (BLND and WARP start and step,
// the DET ratio, the slope, the POS targets) are written by `_wave_render` for the oscillators of the block.
// Module scratch (`_wave_cx`, `_wave_buf`): written and read inside one call, shared by all voices.

#include "dk_machine.inc"
#include "dsp/sample/bank.inc"
#include "dsp/sample/pool.inc"
#include "dk_page_word.inc"
#include "dk_para.inc"
#include "wave_params.h"

#define WV_ST_RUN 0
#define WV_ST_EPOCH_A 1
#define WV_ST_EPOCH_B 2
#define WV_ST_SLOT_A 3
#define WV_ST_SLOT_B 4
#define WV_ST_N_A 5
#define WV_ST_MIP_A 6
#define WV_ST_BASE_A 7
#define WV_ST_N_B 8
#define WV_ST_MIP_B 9
#define WV_ST_BASE_B 10
#define WV_ST_SNAP 11
#define WV_ST_RET 12
#define WV_ST_BLND 13
#define WV_ST_WARP 14
#define WV_ST_BL0 15
#define WV_ST_DBL 16
#define WV_ST_WA0 17
#define WV_ST_DWA 18
#define WV_ST_RATIO 19
#define WV_ST_SLOPE 20
#define WV_ST_POS_A 21
#define WV_ST_POS_B 22
#define WV_ST_MODE 23
#define WV_ST_OSC1 24
#define WV_ST_OSC2 30
// The envelope: its level 0 .. 1, its stage (0 attack, 1 decay and sustain), and what it adds to the targets of this block.
#define WV_ST_ENV 36
#define WV_ST_ENV_STAGE 37
#define WV_ST_MOD_POS_A 38
#define WV_ST_MOD_POS_B 39
#define WV_ST_MOD_BLND 40
#define WV_ST_MOD_WARP 41
#define WV_ST_WORDS 42
#define WV_ST_BYTES 168
// The page words of a track (`_dk_page_word` of core/dsp-link, sdk/dsp/contract/dk_page_word.inc, 8 words a track, knob units << 8 like the parameter words): ATK, DEC, SUS, REL, AMT
// (bipolar, 64 << 8 is 0) and DEST (0 off, 1 POS A, 2 POS B, 3 BLND, 4 WARP).
#define WV_PW_ATK 0
#define WV_PW_DEC 1
#define WV_PW_SUS 2
#define WV_PW_REL 3
#define WV_PW_AMT 4
#define WV_PW_DEST 5
// Byte offsets of the oscillators' words: the state pointer is a byte address.
#define WV_ST_OSC1_BYTES 96
#define WV_ST_OSC2_BYTES 120
// An oscillator's words: the phases of A and B, the frame positions of A and B, the gain, the generation (second note only).
#define WV_OSC_PH_A 0
#define WV_OSC_PH_B 1
#define WV_OSC_POS_A 2
#define WV_OSC_POS_B 3
#define WV_OSC_GAIN 4
#define WV_OSC_GEN 5

// The scratch words of `_wave_cx` (DM(n, I4) with I4 = the scratch).
// oscillator arguments
#define CX_FINC 0
#define CX_GAIN 1
#define CX_POSA 2
#define CX_POSB 3
#define CX_OUT 4
#define CX_ADD 5
#define CX_SNAP 6
// reader arguments
#define CX_FREQ 7
#define CX_POS_T 8
#define CX_N 9
#define CX_MIP 10
#define CX_BASE 11
#define CX_PH 12
#define CX_POS 13
#define CX_DST 14
// per-sample steps of the reader loop and the mix loop
#define CX_DC1 15
#define CX_DC3 16
#define CX_DW 17
#define CX_G0 18
#define CX_DG 19
#define CX_NEED 20
#define CX_OSC 21
#define CX_WORDS 22
#define CX_BYTES 88

// I5 = the record and I1 = the control set of the pool entry in R0 (normal-word addresses). Clobbers R1, R2.
#define WV_POOL_PTRS \
    R1 = _wave_sample_rec; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 3; \
    R1 = R1 + R2; \
    I5 = R1; \
    R1 = _wave_sample_ctl; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 2; \
    R1 = R1 + R2; \
    I1 = R1

// I4 = the scratch. Clobbers R0.
#define WV_CX_PTR \
    R0 = _wave_cx; \
    R0 = LSHIFT R0 BY -2; \
    I4 = R0

.SECTION/PM seg_pmco;
.GLOBAL _wave_render;
.GLOBAL _wave_note_on;
.GLOBAL _wave_note2;
.EXTERN _dv_exp2;

// ---- render ---------------------------------------------------------------------------------------------------------------------
_wave_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I4 = R12;                             // the parameter words
    R0 = I13;
    NOP; NOP;
    DM(WV_ST_RET, I3) = R0;
    R0 = MODE1;                           // the phases wrap: ALU saturation off for the call (the context may have it on)
    DM(WV_ST_MODE, I3) = R0;
    BIT CLR MODE1 0x2000;
    NOP; NOP;
    R0 = DM(WV_ST_RUN, I3);
    R0 = PASS R0;
    IF EQ JUMP _wave_silent;              // no table was latched at the note-on
    CALL _wave_acquire;
    R0 = PASS R0;
    IF NE JUMP _wave_silent;
    CALL _wave_env;                       // what the envelope adds to the targets of this block
    R15 = DM(WV_ST_SNAP, I3);             // 1 in the first block of a note: the ramps start at their targets
    // BLND: 0 .. 1, ramped over the block.
    R0 = DM(WAVE_P_BLND, I4);
    F0 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F0 = F0 * F1;
    F1 = DM(WV_ST_MOD_BLND, I3);
    F0 = F0 + F1;
    R1 = 0;
    F0 = MAX(F0, F1);
    R1 = 0x3f800000;
    F0 = MIN(F0, F1);                     // the target
    F2 = DM(WV_ST_BLND, I3);
    R15 = PASS R15;
    IF NE F2 = PASS F0;
    F3 = F0 - F2;
    R1 = 0x3d000000;                      // 1 / 32
    F3 = F3 * F1;
    DM(WV_ST_BL0, I3) = F2;
    DM(WV_ST_DBL, I3) = F3;
    DM(WV_ST_BLND, I3) = F0;
    // WARP: w = -1 .. 1 around unit 64; a = 2 w above 0, w below. The slope bound of the block is max(1 + amax, 1 - amin / 2).
    R0 = DM(WAVE_P_WARP, I4);
    R1 = 16384;
    R0 = R0 - R1;
    F0 = FLOAT R0;
    R1 = 0x38820821;                      // 1 / 16128
    R2 = 0x38800000;                      // 1 / 16384
    R0 = PASS R0;
    IF LT R1 = PASS R2;
    F0 = F0 * F1;                         // w
    F1 = DM(WV_ST_MOD_WARP, I3);
    F0 = F0 + F1;
    R1 = 0x3f800000;
    F0 = CLIP F0 BY F1;
    F1 = F0 + F0;
    F0 = PASS F0;
    IF GT F0 = PASS F1;                   // the target a
    F2 = DM(WV_ST_WARP, I3);
    R15 = PASS R15;
    IF NE F2 = PASS F0;
    F3 = F0 - F2;
    R1 = 0x3d000000;
    F3 = F3 * F1;
    DM(WV_ST_WA0, I3) = F2;
    DM(WV_ST_DWA, I3) = F3;
    DM(WV_ST_WARP, I3) = F0;
    F3 = MAX(F0, F2);                     // amax
    F5 = MIN(F0, F2);                     // amin
    R1 = 0x3f800000;                      // 1.0
    F3 = F3 + F1;
    R2 = 0x3f000000;                      // 0.5
    F5 = F5 * F2;
    F5 = F1 - F5;
    F3 = MAX(F3, F5);
    DM(WV_ST_SLOPE, I3) = F3;
    // POS targets, 0 .. 1.
    R4 = 0;
    R5 = 0x3f800000;
    R0 = DM(WAVE_P_POSA, I4);
    F0 = FLOAT R0;
    R1 = 0x38010204;
    F0 = F0 * F1;
    F2 = DM(WV_ST_MOD_POS_A, I3);
    F0 = F0 + F2;
    F0 = MAX(F0, F4);
    F0 = MIN(F0, F5);
    DM(WV_ST_POS_A, I3) = F0;
    R0 = DM(WAVE_P_POSB, I4);
    F0 = FLOAT R0;
    F0 = F0 * F1;
    F2 = DM(WV_ST_MOD_POS_B, I3);
    F0 = F0 + F2;
    F0 = MAX(F0, F4);
    F0 = MIN(F0, F5);
    DM(WV_ST_POS_B, I3) = F0;
    // DET: v = -63 .. 63 units around 64, the ratio of B is 2^(v |v| / 3969): an octave at both ends, fine around 0.
    R0 = DM(WAVE_P_DET, I4);
    R1 = 16384;
    R0 = R0 - R1;
    F0 = FLOAT R0;
    R1 = 0x3b800000;                      // 1 / 256
    F0 = F0 * F1;
    R1 = 0x427c0000;                      // 63.0
    F0 = CLIP F0 BY F1;
    F1 = ABS F0;
    F0 = F0 * F1;
    R1 = 0x39841883;                      // 1 / 3969
    F0 = F0 * F1;
    CALL _dv_exp2;
    DM(WV_ST_RATIO, I3) = F0;
    // The first oscillator: the note's pitch and velocity, the track's POS.
    R0 = DM(DK_IN_W_PITCH, I2);
    F0 = FLOAT R0;
    CALL _wave_finc;
    WV_CX_PTR;
    NOP; NOP; NOP;
    DM(CX_FINC, I4) = F6;
    R0 = DM(DK_IN_W_VELOCITY, I2);
    F0 = FLOAT R0;
    R1 = 0x30010204;                      // 0.5 / 32512 / 32768: velocity 127 is half scale, the tables are int16
    F0 = F0 * F1;
    DM(CX_GAIN, I4) = F0;
    R0 = DM(WV_ST_POS_A, I3);
    DM(CX_POSA, I4) = R0;
    R0 = DM(WV_ST_POS_B, I3);
    DM(CX_POSB, I4) = R0;
    R0 = DM(DK_IN_W_OUT, I2);
    DM(CX_OUT, I4) = R0;
    R0 = 0;
    DM(CX_ADD, I4) = R0;
    DM(CX_SNAP, I4) = R15;
    R0 = I3;
    R1 = WV_ST_OSC1_BYTES;
    R0 = R0 + R1;
    DM(CX_OSC, I4) = R0;
    CALL _wave_osc;
    R0 = 0;
    DM(WV_ST_SNAP, I3) = R0;
    CALL _wave_release;
    R1 = I3;                              // the second note's entry for core/voice-pool's PARA (sdk/dsp/contract/dk_para.inc)
    DK_PARA_OFFER(_wave_note2, R1, R0);
    R1 = DM(WV_ST_MODE, I3);
    MODE1 = R1;
    I13 = DM(WV_ST_RET, I3);
    R0 = DK_OK;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// The machine's own envelope, once a block: I3 = the state, I2 = the voice input. The track's page words give ATK, DEC, SUS, REL (a
// time word v is the step 2^(-v / 2432) of a block towards the stage's goal: 0.67 ms at 0, 7 s at 127), AMT and DEST. The level rises
// to 1 (attack), falls to SUS (decay, sustain) and, when the gate is off, to 0 (release); AMT times the level is added to DEST's
// target before the ramps of the block. Without a destination the four additions are 0. Clobbers R0 .. R7, I0.
_wave_env:
    R0 = 0;
    DM(WV_ST_MOD_POS_A, I3) = R0;
    DM(WV_ST_MOD_POS_B, I3) = R0;
    DM(WV_ST_MOD_BLND, I3) = R0;
    DM(WV_ST_MOD_WARP, I3) = R0;
    R0 = DM(DK_IN_W_TRACK, I2);
    R1 = 15;
    R2 = R0 AND R1;
    R2 = LSHIFT R2 BY 3;                  // 8 words a track
    R1 = _dk_page_word;
    R1 = LSHIFT R1 BY -2;
    R1 = R1 + R2;
    I0 = R1;
    NOP; NOP; NOP;
    R7 = DM(WV_PW_DEST, I0);
    R7 = LSHIFT R7 BY -8;
    R7 = PASS R7;
    IF EQ JUMP _wave_env_out;
    R1 = 4;
    COMP(R7, R1);
    IF GT JUMP _wave_env_out;             // not a destination (words nothing has written yet): off
    // The stage: its time word and its goal.
    R4 = DM(WV_PW_REL, I0);
    R5 = 0;                               // release: to 0
    R0 = DM(DK_IN_W_GATE, I2);
    R0 = PASS R0;
    IF EQ JUMP _wave_env_step;
    R4 = DM(WV_PW_ATK, I0);
    R5 = 0x3f866666;                      // attack: towards 1.05, held at 1
    R0 = DM(WV_ST_ENV_STAGE, I3);
    R0 = PASS R0;
    IF EQ JUMP _wave_env_step;
    R4 = DM(WV_PW_DEC, I0);
    R0 = DM(WV_PW_SUS, I0);
    F5 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F5 = F5 * F1;                         // decay: to SUS
_wave_env_step:
    F0 = FLOAT R4;
    R1 = 0xb9d79436;                      // -1 / 2432: 2^(-v / 9.5) for v knob units
    F0 = F0 * F1;
    CALL _dv_exp2;
    F6 = DM(WV_ST_ENV, I3);
    F1 = F5 - F6;
    F1 = F1 * F0;
    F6 = F6 + F1;
    R1 = 0x3f800000;
    COMP(F6, F1);
    IF LT JUMP _wave_env_level;
    F6 = PASS F1;                         // the top of the attack: the decay starts
    R0 = 1;
    DM(WV_ST_ENV_STAGE, I3) = R0;
_wave_env_level:
    DM(WV_ST_ENV, I3) = F6;
    // AMT: -1 .. 1 around unit 64.
    R0 = DM(WV_PW_AMT, I0);
    R1 = 16384;
    R0 = R0 - R1;
    F0 = FLOAT R0;
    R1 = 0x38820821;                      // 1 / 16128
    R2 = 0x38800000;                      // 1 / 16384
    R0 = PASS R0;
    IF LT R1 = PASS R2;
    F0 = F0 * F1;
    F0 = F0 * F6;
    R1 = 1;
    COMP(R7, R1);
    IF NE JUMP _wave_env_b;
    DM(WV_ST_MOD_POS_A, I3) = F0;
    JUMP _wave_env_out;
_wave_env_b:
    R1 = 2;
    COMP(R7, R1);
    IF NE JUMP _wave_env_c;
    DM(WV_ST_MOD_POS_B, I3) = F0;
    JUMP _wave_env_out;
_wave_env_c:
    R1 = 3;
    COMP(R7, R1);
    IF NE JUMP _wave_env_d;
    DM(WV_ST_MOD_BLND, I3) = F0;
    JUMP _wave_env_out;
_wave_env_d:
    DM(WV_ST_MOD_WARP, I3) = F0;
_wave_env_out:
    RTS;

// A silent block; the voice ends.
_wave_silent:
    R1 = DM(DK_IN_W_OUT, I2);
    I0 = R1;
    R0 = 0;
    DM(WV_ST_RUN, I3) = R0;
    NOP; NOP;
    LCNTR = 32, DO _wave_zero UNTIL LCE;
        NOP;
        NOP;
        NOP;
_wave_zero: DM(I0, M6) = R0;
    R1 = DM(WV_ST_MODE, I3);
    MODE1 = R1;
    I13 = DM(WV_ST_RET, I3);
    R0 = DK_DONE;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// F6 = the frequency in cycles per sample of the pitch F0 (semitones * 256): 440 / 48000 * 2^((p / 256 - 69) / 12), at most 0.45.
// Clobbers R0 .. R3.
_wave_finc:
    R1 = 0x47070000;                      // 34560.0 = note 135
    F0 = MIN(F0, F1);
    R1 = 0x39aaaaab;                      // 1 / (256 * 12)
    F0 = F0 * F1;
    CALL _dv_exp2;
    R1 = 0x39329a62;                      // 440 / 48000 * 2^(-69 / 12)
    F6 = F0 * F1;
    R1 = 0x3ee66666;                      // 0.45
    F6 = MIN(F6, F1);
    RTS;

// ---- the pool entries of the voice ------------------------------------------------------------------------------------------------
// Admission, epoch check and acquire of table A and, when it is another entry, table B (I3 = the state). R0 = 0: both are held;
// R0 = 1: nothing is held. Clobbers R1, R2, R13, I1, I5.
_wave_acquire:
    R0 = DM(WV_ST_SLOT_A, I3);
    WV_POOL_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _wave_acq_denied, _wave_acq_fault);
    DK_SAMPLE_POOL_CHECK_EPOCH(I5, I3, WV_ST_EPOCH_A, R0, R1, _wave_acq_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(WV_ST_SLOT_B, I3);
    R1 = DM(WV_ST_SLOT_A, I3);
    COMP(R0, R1);
    IF EQ JUMP _wave_acq_ok;
    WV_POOL_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _wave_acq_denied_b, _wave_acq_fault_b);
    DK_SAMPLE_POOL_CHECK_EPOCH(I5, I3, WV_ST_EPOCH_B, R0, R1, _wave_acq_denied_b);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
_wave_acq_ok:
    R0 = 0;
    RTS;
_wave_acq_fault_b:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_wave_acq_denied_b:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(WV_ST_SLOT_A, I3);            // table A is held: give it back
    CALL _wave_release_one;
    R0 = 1;
    RTS;
_wave_acq_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_wave_acq_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = 1;
    RTS;

// Release of table A and, when it is another entry, table B. Clobbers R0 .. R2, R13, I1, I5.
_wave_release:
    R0 = DM(WV_ST_SLOT_A, I3);
    CALL _wave_release_one;
    R0 = DM(WV_ST_SLOT_B, I3);
    R1 = DM(WV_ST_SLOT_A, I3);
    COMP(R0, R1);
    IF EQ JUMP _wave_rel_done;
    CALL _wave_release_one;
_wave_rel_done:
    RTS;

// Release of the pool entry R0.
_wave_release_one:
    WV_POOL_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _wave_rel_fault, _wave_rel_unlock);
_wave_rel_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_wave_rel_unlock:
    DK_SAMPLE_BANK_UNLOCK(R13);
    RTS;

// ---- one oscillator ---------------------------------------------------------------------------------------------------------------
// I3 = the state, with this block's values; the scratch holds CX_FINC (cycles per sample), CX_GAIN (the gain target), CX_POSA and
// CX_POSB (0 .. 1), CX_OUT (the block), CX_ADD (1: add to the block), CX_SNAP (1: the ramps start at their targets) and CX_OSC (the
// oscillator's words). Clobbers R0 .. R15, I0, I1, I2, I4, I5, M4.
_wave_osc:
    WV_CX_PTR;
    I2 = DM(CX_OSC, I4);
    NOP; NOP; NOP;
    // The gain ramp.
    F0 = DM(CX_GAIN, I4);
    F2 = DM(WV_OSC_GAIN, I2);
    R1 = DM(CX_SNAP, I4);
    R1 = PASS R1;
    IF NE F2 = PASS F0;
    F3 = F0 - F2;
    R1 = 0x3d000000;                      // 1 / 32
    F3 = F3 * F1;
    DM(CX_G0, I4) = F2;
    DM(CX_DG, I4) = F3;
    DM(WV_OSC_GAIN, I2) = F0;
    // Which readers the block needs: A unless BLND is 1 at both ends of the block, B unless it is 0 at both.
    F0 = DM(WV_ST_BL0, I3);
    F2 = DM(WV_ST_BLND, I3);
    F3 = MIN(F0, F2);
    F5 = MAX(F0, F2);
    R6 = 3;
    R1 = 0x3f800000;
    R2 = 2;
    COMP(F3, F1);
    IF GE R6 = PASS R2;                   // only B
    R2 = 1;
    F5 = PASS F5;
    IF LE R6 = PASS R2;                   // only A
    DM(CX_NEED, I4) = R6;
    BTST R6 BY 0;
    IF SZ JUMP _wave_osc_b;
    // Reader A.
    R0 = DM(CX_FINC, I4);
    DM(CX_FREQ, I4) = R0;
    R0 = DM(CX_POSA, I4);
    DM(CX_POS_T, I4) = R0;
    R0 = DM(WV_ST_N_A, I3);
    DM(CX_N, I4) = R0;
    R0 = DM(WV_ST_MIP_A, I3);
    DM(CX_MIP, I4) = R0;
    R0 = DM(WV_ST_BASE_A, I3);
    DM(CX_BASE, I4) = R0;
    R0 = DM(WV_OSC_PH_A, I2);
    DM(CX_PH, I4) = R0;
    R0 = DM(WV_OSC_POS_A, I2);
    DM(CX_POS, I4) = R0;
    R0 = _wave_buf;
    R0 = LSHIFT R0 BY -2;
    DM(CX_DST, I4) = R0;
    CALL _wave_reader;
    R0 = DM(CX_PH, I4);
    DM(WV_OSC_PH_A, I2) = R0;
    R0 = DM(CX_POS, I4);
    DM(WV_OSC_POS_A, I2) = R0;
    JUMP _wave_osc_a_done;
_wave_osc_b:
    // Reader A is not rendered: its phase runs on, so it is where it would be when BLND opens it again.
    F0 = DM(CX_FINC, I4);
    R1 = 32;
    R0 = TRUNC F0 BY R1;
    R0 = LSHIFT R0 BY 5;                  // 32 samples of the reader's increment
    R1 = DM(WV_OSC_PH_A, I2);
    R0 = R0 + R1;
    DM(WV_OSC_PH_A, I2) = R0;
_wave_osc_a_done:
    R6 = DM(CX_NEED, I4);
    BTST R6 BY 1;
    IF SZ JUMP _wave_osc_no_b;
    // Reader B: the detuned frequency.
    F0 = DM(CX_FINC, I4);
    F1 = DM(WV_ST_RATIO, I3);
    F0 = F0 * F1;
    R1 = 0x3ee66666;                      // 0.45
    F0 = MIN(F0, F1);
    DM(CX_FREQ, I4) = F0;
    R0 = DM(CX_POSB, I4);
    DM(CX_POS_T, I4) = R0;
    R0 = DM(WV_ST_N_B, I3);
    DM(CX_N, I4) = R0;
    R0 = DM(WV_ST_MIP_B, I3);
    DM(CX_MIP, I4) = R0;
    R0 = DM(WV_ST_BASE_B, I3);
    DM(CX_BASE, I4) = R0;
    R0 = DM(WV_OSC_PH_B, I2);
    DM(CX_PH, I4) = R0;
    R0 = DM(WV_OSC_POS_B, I2);
    DM(CX_POS, I4) = R0;
    R0 = _wave_buf;
    R0 = LSHIFT R0 BY -2;
    R1 = 32;
    R0 = R0 + R1;
    DM(CX_DST, I4) = R0;
    CALL _wave_reader;
    R0 = DM(CX_PH, I4);
    DM(WV_OSC_PH_B, I2) = R0;
    R0 = DM(CX_POS, I4);
    DM(WV_OSC_POS_B, I2) = R0;
    JUMP _wave_osc_mix;
_wave_osc_no_b:
    F0 = DM(CX_FINC, I4);
    F1 = DM(WV_ST_RATIO, I3);
    F0 = F0 * F1;
    R1 = 0x3ee66666;
    F0 = MIN(F0, F1);
    R1 = 32;
    R0 = TRUNC F0 BY R1;
    R0 = LSHIFT R0 BY 5;
    R1 = DM(WV_OSC_PH_B, I2);
    R0 = R0 + R1;
    DM(WV_OSC_PH_B, I2) = R0;
_wave_osc_mix:
    // out = (a + bl (b - a)) g. A reader that was not rendered reads the other one's block (its weight is 0).
    R0 = _wave_buf;
    R0 = LSHIFT R0 BY -2;
    R1 = 32;
    R2 = R0 + R1;
    R6 = DM(CX_NEED, I4);
    BTST R6 BY 0;
    IF SZ R0 = PASS R2;
    BTST R6 BY 1;
    IF SZ R2 = PASS R0;
    I1 = R0;
    I5 = R2;
    R0 = DM(CX_OUT, I4);
    I0 = R0;
    F5 = DM(WV_ST_BL0, I3);
    F6 = DM(WV_ST_DBL, I3);
    F8 = DM(CX_G0, I4);
    F12 = DM(CX_DG, I4);
    R0 = DM(CX_ADD, I4);
    R0 = PASS R0;
    IF NE JUMP _wave_mix_add;
    LCNTR = 32, DO _wave_mix UNTIL LCE;
        F0 = DM(I1, M6);
        F1 = DM(I5, M6);
        F1 = F1 - F0;
        F1 = F1 * F5;
        F0 = F0 + F1;
        F0 = F0 * F8;
        F8 = F8 + F12;
_wave_mix: F5 = F5 + F6, DM(I0, M6) = F0;
    RTS;
_wave_mix_add:
    LCNTR = 32, DO _wave_mix2 UNTIL LCE;
        F0 = DM(I1, M6);
        F1 = DM(I5, M6);
        F1 = F1 - F0;
        F1 = F1 * F5, F2 = DM(I0, M5);
        F0 = F0 + F1;
        F0 = F0 * F8;
        F0 = F0 + F2;
        F8 = F8 + F12;
_wave_mix2: F5 = F5 + F6, DM(I0, M6) = F0;
    RTS;

// ---- one table reader -------------------------------------------------------------------------------------------------------------
// 32 samples of one table into CX_DST (floats in int16 units). The scratch holds CX_FREQ (cycles per sample), CX_POS_T (0 .. 1), CX_N,
// CX_MIP, CX_BASE (the table), CX_PH and CX_POS (the reader's phase and frame position: read and written back), CX_SNAP; I3 = the state
// (the WARP start and step, the slope), I4 = the scratch. Clobbers R0 .. R15, I0, I1, I5, M4.
_wave_reader:
    // The level k (R9), its frame size (R10) and the offset of its first frame (R8).
    R9 = 0;
    R10 = WAVE_FRAME;
    R8 = 0;
    R0 = DM(CX_MIP, I4);
    R0 = PASS R0;
    IF EQ JUMP _wave_rd_level;
    F0 = DM(CX_FREQ, I4);
    F1 = DM(WV_ST_SLOPE, I3);
    F0 = F0 * F1;
    R1 = 0x45000000;                      // 2048.0
    F0 = F0 * F1;
    R9 = LOGB F0;
    R9 = R9 + 1;
    R0 = 0;
    R9 = MAX(R9, R0);
    R0 = 10;
    R9 = MIN(R9, R0);
    R0 = 5;
    COMP(R9, R0);
    IF GE JUMP _wave_rd_small;
    R8 = LSHIFT R9 BY 11;                 // cum = 2048 k
    JUMP _wave_rd_cum;
_wave_rd_small:
    R1 = -R9;
    R0 = 32768;
    R10 = LSHIFT R0 BY R1;                // size = 32768 >> k
    R0 = 65536;
    R0 = LSHIFT R0 BY R1;
    R2 = 12288;
    R8 = R2 - R0;                         // cum = 12288 - (65536 >> k)
_wave_rd_cum:
    R0 = DM(CX_N, I4);
    R8 = R8 * R0 (SSI);                   // n * cum
_wave_rd_level:
    // The frame pair j, j + 1 and the weight ramp of this block. The position is in frames, 0 .. n - 1.
    R0 = DM(CX_N, I4);
    R0 = R0 - 1;
    F1 = FLOAT R0;
    F2 = DM(CX_POS_T, I4);
    F2 = F2 * F1;                         // the target
    F3 = DM(CX_POS, I4);
    R4 = DM(CX_SNAP, I4);
    R4 = PASS R4;
    IF NE F3 = PASS F2;
    F3 = MIN(F3, F1);                     // a table with fewer frames than the last one
    R5 = TRUNC F3;                        // j
    R4 = R0 - 1;
    R5 = MIN(R5, R4);                     // at most n - 2
    R4 = 0;
    R5 = MAX(R5, R4);
    F6 = FLOAT R5;
    COMP(F2, F3);
    IF GE JUMP _wave_rd_pair;
    COMP(F6, F3);
    IF NE JUMP _wave_rd_pair;
    R4 = R5 - 1;                          // moving down from a whole frame: the pair below
    IF LT JUMP _wave_rd_pair;
    R5 = PASS R4;
    F6 = FLOAT R5;
_wave_rd_pair:
    R4 = 0x3f800000;
    F7 = F6 + F4;                         // j + 1
    F2 = MAX(F2, F6);
    F2 = MIN(F2, F7);                     // the block's end position
    R0 = PASS R0;
    IF EQ F2 = PASS F6;                   // one frame: no second frame
    DM(CX_POS, I4) = F2;
    F15 = F3 - F6;                        // w at the start
    F2 = F2 - F6;
    F2 = F2 - F15;
    R4 = 0x3d000000;
    F2 = F2 * F4;
    DM(CX_DW, I4) = F2;
    // The byte addresses of the two frames: base + 2 (n cum + j size), the next frame 2 size on (the same frame when n is 1).
    R4 = R5 * R10 (SSI);
    R4 = R4 + R8;
    R4 = LSHIFT R4 BY 1;
    R1 = DM(CX_BASE, I4);
    R4 = R4 + R1;
    I1 = R4;
    R1 = LSHIFT R10 BY 1;
    R0 = PASS R0;
    IF EQ R1 = R1 - R1;
    R4 = R4 + R1;
    I5 = R4;
    // The bend in table units: x = q' (c1' + c3' q'^2) + 1.5 size with q' = the phase as a signed integer (q 2^32), c1' = (1 - a / 2) S,
    // c3' = 2 a S 2^-64, S = size 2^-32.
    F0 = FLOAT R10;
    R1 = 0x3fc00000;                      // 1.5
    F12 = F0 * F1;                        // the bias: the position is positive before the truncation
    R1 = 0x2f800000;                      // 2^-32
    F0 = F0 * F1;                         // S
    F2 = DM(WV_ST_WA0, I3);
    F3 = DM(WV_ST_DWA, I3);
    R1 = 0x3f000000;                      // 0.5
    F4 = F2 * F1;
    R7 = 0x3f800000;
    F4 = F7 - F4;
    F6 = F4 * F0;                         // c1'
    F4 = F3 * F1;
    F4 = F4 * F0;
    F4 = -F4;
    DM(CX_DC1, I4) = F4;
    R7 = 0x20000000;                      // 2^-63: c3' = 2 a S 2^-64
    F4 = F2 * F0;
    F5 = F4 * F7;                         // c3'
    F4 = F3 * F0;
    F4 = F4 * F7;
    DM(CX_DC3, I4) = F4;
    // The loop. Registers: R2 the phase, R15 its increment, R3 the index mask, F14 the bias, F4 the frame weight, F5 c3', F6 c1';
    // F7 the fraction; the multifunction forms take the multiplier's inputs from F0-F3 x F4-F7 and the ALU's from F8-F11 x F12-F15.
    R3 = R10 - 1;
    F14 = PASS F12;
    F4 = PASS F15;
    R2 = DM(CX_PH, I4);
    F0 = DM(CX_FREQ, I4);
    R1 = 32;
    R15 = TRUNC F0 BY R1;                 // the phase increment
    R0 = DM(CX_DST, I4);
    I0 = R0;
    NOP; NOP;
    LCNTR = 32, DO _wave_rd_loop UNTIL LCE;
        R2 = R2 + R15;                    // the phase
        F8 = FLOAT R2;                    // q'
        F9 = F8 * F8;
        F9 = F9 * F5;
        F9 = F9 + F6;
        F9 = F8 * F9;
        F9 = F9 + F14;                    // the read position, size .. 2 size
        R10 = TRUNC F9;
        F11 = FLOAT R10;
        F7 = F9 - F11;                    // the fraction
        R10 = R10 AND R3;                 // the index
        R11 = R10 + 1, M4 = R10;
        R11 = R11 AND R3;                 // its neighbour, wrapped
        R12 = DM(M4, I1) (SWSE);          // a0: frame j at the index
        R8 = DM(M4, I5) (SWSE);           // b0: frame j + 1
        F12 = FLOAT R12, M4 = R11;
        R13 = DM(M4, I1) (SWSE);          // a1, b1: at the neighbour
        R9 = DM(M4, I5) (SWSE);
        F8 = FLOAT R8;
        F13 = FLOAT R13;
        F9 = FLOAT R9;
        F0 = F8 - F12;
        F10 = F0 * F4, F1 = F9 - F13;
        F11 = F1 * F4, F12 = F10 + F12;   // the frames mixed at the index
        F9 = F11 + F13, F1 = DM(CX_DC3, I4);     // and at its neighbour
        F0 = F9 - F12;
        F0 = F0 * F7;
        F5 = F5 + F1, F1 = DM(CX_DC1, I4);
        F6 = F6 + F1, F1 = DM(CX_DW, I4);
        F12 = F12 + F0;
_wave_rd_loop: F4 = F4 + F1, DM(I0, M6) = F12;
    DM(CX_PH, I4) = R2;
    RTS;

// ---- note-on ----------------------------------------------------------------------------------------------------------------------
// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
_wave_note_on:
    I3 = R4;                              // the state (cleared by the adapter)
    I2 = R8;
    I4 = R12;
    NOP; NOP; NOP;
    R0 = DM(WAVE_P_TBL, I4);              // TBL: the pair << 8 (the adapter keeps its trigger snapshot)
    R0 = LSHIFT R0 BY -8;
    R1 = 7;
    COMP(R0, R1);
    IF GT JUMP _wave_note_return;         // not a pair: RUN stays 0, render ends the voice
    R0 = LSHIFT R0 BY 1;                  // table A: entry 2 * pair
    DM(WV_ST_SLOT_A, I3) = R0;
    DM(WV_ST_SLOT_B, I3) = R0;
    WV_POOL_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _wave_note_denied, _wave_note_fault);
    DK_SAMPLE_POOL_LATCH_EPOCH(I5, I3, WV_ST_EPOCH_A, R0, R1, _wave_note_denied);
    DK_SAMPLE_BANK_UNLOCK(R13);
    CALL _wave_shape;
    R1 = PASS R1;
    IF EQ JUMP _wave_note_return;         // not a table
    DM(WV_ST_N_A, I3) = R1;
    DM(WV_ST_MIP_A, I3) = R2;
    DM(WV_ST_BASE_A, I3) = R9;
    DM(WV_ST_N_B, I3) = R1;               // until table B is found, B reads table A
    DM(WV_ST_MIP_B, I3) = R2;
    DM(WV_ST_BASE_B, I3) = R9;
    R0 = DM(WV_ST_SLOT_A, I3);
    R0 = R0 + 1;                          // table B: entry 2 * pair + 1
    R12 = R0;
    WV_POOL_PTRS;
    NOP; NOP; NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I5, I1, R0, R1, _wave_note_no_b, _wave_note_fault_b);
    DK_SAMPLE_POOL_LATCH_EPOCH(I5, I3, WV_ST_EPOCH_B, R0, R1, _wave_note_no_b);
    DK_SAMPLE_BANK_UNLOCK(R13);
    CALL _wave_shape;
    R1 = PASS R1;
    IF EQ JUMP _wave_note_run;
    DM(WV_ST_SLOT_B, I3) = R12;
    DM(WV_ST_N_B, I3) = R1;
    DM(WV_ST_MIP_B, I3) = R2;
    DM(WV_ST_BASE_B, I3) = R9;
    JUMP _wave_note_run;
_wave_note_fault_b:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_wave_note_no_b:
    DK_SAMPLE_BANK_UNLOCK(R13);
_wave_note_run:
    R0 = 1;
    DM(WV_ST_RUN, I3) = R0;
    DM(WV_ST_SNAP, I3) = R0;
    JUMP _wave_note_return;
_wave_note_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I5, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_wave_note_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
_wave_note_return:
    R0 = 0;
    NOP;
    JUMP (M13, I13);

// The table of the record I5: R1 = its frame count n (0: not a table), R2 = 1 with mips, R9 = the byte address of its left plane.
// The record's words are read outside the masked scope: the runtime writes a record only while it is not ready, and render checks the
// epoch before every read of the PCM. Clobbers R0, R4 .. R7, I0, M4.
_wave_shape:
    R1 = 0;
    R2 = 0;
    R0 = DM(DK_SAMPLE_POOL_W_FMT, I5);
    R4 = 1;                               // DK_SAMPLE_POOL_FMT_PCM16
    COMP(R0, R4);
    IF NE JUMP _wave_shape_done;
    // The plane base to a byte address as the SDK kernel does (pcm16_stereo.inc): the DDR alias 0x10000000 .. 0x17ffffff adds 0x40000000.
    R9 = DM(DK_SAMPLE_POOL_W_BASE_L, I5);
    R4 = 2;
    R6 = 0x40000000;
    R7 = LSHIFT R9 BY -27;
    R9 = LSHIFT R9 BY 2;
    COMP(R7, R4);
    IF EQ R9 = R9 + R6;
    // The base is the PCM's first sample: core/sample-pool's plane bases take the stock packet lead of 0x400 bytes (finding 81) in this
    // build, so the header search of the upstream machine (README.md "Table start") is gone: it read 1088 bytes before a base that is right.
_wave_shape_start:
    R0 = DM(DK_SAMPLE_POOL_W_FRAMES, I5);
    F4 = FLOAT R0;
    R5 = 0x38ab1cbe;                      // 1 / 12256
    F4 = F4 * F5;
    R5 = 0x3e800000;                      // 0.25
    F4 = F4 + F5;
    R1 = TRUNC F4;
    R6 = WAVE_MIP_FRAME;
    R7 = R1 * R6 (SSI);
    COMP(R7, R0);
    IF NE JUMP _wave_shape_raw;
    R6 = WAVE_MAX_FRAMES;
    COMP(R1, R6);
    IF GT JUMP _wave_shape_raw;
    R2 = 1;
    JUMP _wave_shape_done;
_wave_shape_raw:
    R1 = LSHIFT R0 BY -11;                // frames / 2048
    R6 = WAVE_MAX_FRAMES;
    R1 = MIN(R1, R6);
_wave_shape_done:
    RTS;

// ---- the second note of a voice (PARA) --------------------------------------------------------------------------------------------
// Adds a second oscillator to a block. Call it after `_wave_render` returned DK_OK for the same voice state, in the same block, the
// way the adapter calls render: I13 = the return address, JUMP to `_wave_note2`, M13 = 0; it returns with JUMP (M13, I13) and R0 = 0.
//   R4   the voice state that render got
//   R8   the note, five words: 0 the generation (not 0; a new value starts the note: phases at 0, the gain ramps up from 0),
//        1 the pitch (semitones << 8, as dk_voice_in.pitch), 2 the gain (float32; the first note's is velocity / 32512),
//        3 and 4 offsets added to the track's POS A and POS B (float32, 1.0 = the whole table; the sum is clamped to 0 .. 1)
//   R12  the block the first oscillator was written to (32 floats): the second one is added
// The second oscillator reads the voice's tables with the block's BLND, WARP and DET and keeps its own phases, positions and gain in
// the state (WV_ST_OSC2). A gain of 0 fades it out over the block. It writes only the block, the state and the module scratch.
// Registers: as render (the clobber class of sdk/dsp/REGISTERS.md).
_wave_note2:
    I3 = R4;
    I2 = R8;
    R0 = I13;
    NOP; NOP;
    DM(WV_ST_RET, I3) = R0;
    R0 = MODE1;                           // the phases wrap: ALU saturation off for the call (the context may have it on)
    DM(WV_ST_MODE, I3) = R0;
    BIT CLR MODE1 0x2000;
    NOP; NOP;
    R0 = DM(WV_ST_RUN, I3);
    R0 = PASS R0;
    IF EQ JUMP _wave_note2_out;
    R15 = R12;
    CALL _wave_acquire;
    R0 = PASS R0;
    IF NE JUMP _wave_note2_out;
    WV_CX_PTR;
    NOP; NOP; NOP;
    DM(CX_OUT, I4) = R15;
    R0 = 1;
    DM(CX_ADD, I4) = R0;
    R1 = 0;
    R2 = DM(0, I2);                       // the generation
    R3 = DM(WV_ST_OSC2 + WV_OSC_GEN, I3);
    DM(WV_ST_OSC2 + WV_OSC_GEN, I3) = R2;
    COMP(R2, R3);
    IF EQ JUMP _wave_note2_run;
    DM(WV_ST_OSC2 + WV_OSC_PH_A, I3) = R1;     // a new note: the phases and the gain start at 0, the positions at their targets
    DM(WV_ST_OSC2 + WV_OSC_PH_B, I3) = R1;
    DM(WV_ST_OSC2 + WV_OSC_GAIN, I3) = R1;
    R1 = 1;
_wave_note2_run:
    DM(CX_SNAP, I4) = R1;
    R12 = R1;
    R0 = DM(1, I2);
    F0 = FLOAT R0;
    CALL _wave_finc;
    DM(CX_FINC, I4) = F6;
    F0 = DM(2, I2);
    R1 = 0x38000000;                      // 2^-15: the tables are int16
    F0 = F0 * F1;
    R1 = 0x3f000000;                      // 0.5, as the first oscillator
    F0 = F0 * F1;
    DM(CX_GAIN, I4) = F0;
    R4 = 0;
    R5 = 0x3f800000;
    F0 = DM(3, I2);
    F1 = DM(WV_ST_POS_A, I3);
    F0 = F0 + F1;
    F0 = MAX(F0, F4);
    F0 = MIN(F0, F5);
    DM(CX_POSA, I4) = F0;
    F0 = DM(4, I2);
    F1 = DM(WV_ST_POS_B, I3);
    F0 = F0 + F1;
    F0 = MAX(F0, F4);
    F0 = MIN(F0, F5);
    DM(CX_POSB, I4) = F0;
    R0 = I3;
    R1 = WV_ST_OSC2_BYTES;
    R0 = R0 + R1;
    DM(CX_OSC, I4) = R0;
    // A new note snaps its positions but ramps its gain from 0: the gain word was cleared above and CX_SNAP would snap it too,
    // so the oscillator runs with SNAP for the positions and the gain start is put back.
    CALL _wave_osc2;
    CALL _wave_release;
_wave_note2_out:
    R1 = DM(WV_ST_MODE, I3);
    MODE1 = R1;
    I13 = DM(WV_ST_RET, I3);
    R0 = 0;
    NOP; NOP; NOP;
    JUMP (M13, I13);

// The second oscillator: as `_wave_osc`, but a new note's gain ramps up from 0 while its positions snap (R12 = 1: a new note).
_wave_osc2:
    R12 = PASS R12;
    IF EQ JUMP _wave_osc;
    R0 = 0;
    DM(CX_SNAP, I4) = R0;                 // the gain ramps from the cleared word
    // the positions snap: put the targets in the oscillator's words (in frames: target * (n - 1))
    R0 = DM(WV_ST_N_A, I3);
    R0 = R0 - 1;
    F0 = FLOAT R0;
    F1 = DM(CX_POSA, I4);
    F0 = F0 * F1;
    DM(WV_ST_OSC2 + WV_OSC_POS_A, I3) = F0;
    R0 = DM(WV_ST_N_B, I3);
    R0 = R0 - 1;
    F0 = FLOAT R0;
    F1 = DM(CX_POSB, I4);
    F0 = F0 * F1;
    DM(WV_ST_OSC2 + WV_OSC_POS_B, I3) = F0;
    JUMP _wave_osc;

.SECTION/DM seg_dmda;
// The pool table (<dk/sample/pool.h>): the runtime fills the records and moves the control words; the module only reads them.
.PKDATA _wave_sample_rec, 512;            // 16 dk_sample_pool_entry records of 8 words, one for each pool index
.PKDATA _wave_sample_ctl, 256;            // 16 control sets of 4 words: closed, count, fault, reserved
.PKBSS _wave_cx, CX_BYTES;                // the scratch words
.PKBSS _wave_buf, 256;                    // the blocks of reader A and reader B, 32 floats each
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _wave_desc;
.VAR _wave_desc = DK_MAGIC;
.VAR _wave_desc1 = 513;                   // DK_MACHINE_V1 | DK_MACHINE_GATE (an expression is not accepted here)
.VAR _wave_desc2 = WAVE_P_COUNT;
.VAR _wave_desc3 = DK_MAX_VOICES;
.VAR _wave_desc4 = WV_ST_BYTES;
.VAR _wave_desc5 = WV_ST_BYTES;
.VAR _wave_desc6 = 4;
.VAR _wave_desc7 = 0;
