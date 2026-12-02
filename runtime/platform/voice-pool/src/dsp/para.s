// core/voice-pool, DT2: the second note of a voice (PARA) and the fine pitch of a note (ANALOG), docs/plans/voice-pool.md sections 7 and 8.
//
// The voice loop of the stock render (FUN_1c642a) calls the sample renderer once per voice with R4 = the voice record (0x1d8 bytes), R8 = the voice's
// 32-sample output block, R12 = 32 and R14 = the loop counter (32 on voice 0, 1 on voice 31). `dsp.voice.hook.sample_render.call` retargets that CALL to
// _vp_render. It reads the voice's slot words from the frame, scales the voice's step by its fine pitch (ANALOG), calls the stock renderer and then,
// for a voice whose slot carries a second note, renders it with the same stock renderer on a shadow record of its own and mixes it into the block. The
// mix sits before the voice's level, filter, amp and sends (the post-voice chain), so the two notes share them.
//
// The ColdFire puts the words into the slot's sound block in the frame, in the six halfwords at +0x14 (the slice bounds, which the machines that use
// this do not read): g0 = 0xD100 | generation (a new generation starts the second note), g1 = the second note's interval << 8 (semitones, signed),
// g2 = the second note's gain as log2 << 11 (the pair gain 0.75 times its velocity's level against the first note's), g3 = 1 while the second note plays | its fine pitch << 1 (1/100 cent, signed), g4 = the first note's fine
// pitch (1/100 cent, signed), g5 = g0 ^ 0x5A5A (a check). In the DSP's copy of the frame (DM 0x2558dc) each halfword is little endian, so the six
// halfwords are the high half of the word at +0x12 and the next two and a half words. Without the words (no ANALOG, no second note) the voice is the
// stock block, bit for bit.
//
// The shadow record is the stock record copied at the start of the second note (its own decimator state cleared, the position seeded at START, or
// at the end in reverse, as the stock setter does), then the stock record's parameter words (rate, frames, bounds, the 64-bit step) and its play
// flags are copied into it every block, and the step is scaled by 2^(g1 / 3072 + (fine2 - fine1) / 120000). So the second note follows the
// track's SRC, tune and pitch modulation at its interval and keeps its own cursor. The pair's gain ramps over a block: the first note from 1 to the
// pair gain, the second from 0 to it; a fade out ramps the second to 0 and the first back to 1.
//
// Each note of a pair has its own amp envelope (the track's AMP settings as the voice sees them: the second note's record gets the voice's
// parameter words 0 .. 6 every block). The stock generator `_vp_fw_env` (dsp.voice.fn.amp_env) steps both records once per block on a scratch
// block: the voice's own record (the first note: the voice's trig and release bytes) and the second note's record `_vp_e2` (trig at the note's
// start, release when its gate bit falls: g0 bit 7, for a run-time machine h3 bit 1). The levels after the block are the targets of the block's
// gain ramps, so an envelope costs its stepping and no further multiply per sample. `_vp_amp` (the voice loop's CALL of the generator,
// dsp.voice.hook.amp_env.call) leaves such a voice's block alone: the envelopes sit before the voice's filter. To keep the output continuous
// when the first note's envelope moves in front of the filter, `_vp_amp` goes on at the level the voice had (at least 0.25) and raises it to 1
// by 2^(1/4) per block, and the first note's gain is divided by it (never above the level it had into the filter before). The second note's
// gain is its envelope alone: it is new, so it rises with the post level (at most 8 blocks) and is never hotter into the filter. The voice stays in this pair mode until the second note has ended and the
// first note's envelope is below -60 dB in its release, so nothing is handed back while it sounds. A second note ends (its cursor stops) when
// its envelope is done or below -60 dB in its release, or a block after its slot's words say so (a steal, a new generation).
// A run-time machine's slot (words 0xD2..) gets the same envelopes: the gains go to the machines dispatch in `_dk_para` words 25 .. 28
// (sdk/dsp/contract/dk_para.inc), which applies the first note's to the rendered block and hands the second note's level to the machine.

#include "dsp/contract/call.inc"
#include "dsp/util/exp2.inc"
#include "dsp/util/recip.inc"

#define REC_BYTES 0x1d8
#define REC_WORDS 118
#define FRAME_COPY 0x2558dc
#define SND 0xda
#define SND_STRIDE 0x60
#define ENV_STRIDE 0x2c                   // the amp envelopes: _vp_engine + _vp_env_off, one 11-word record per voice
#define REC_SND 0x08                      // the reply record word: header +0x08 (no ColdFire reader; the rows from +0x1c are the Overbridge audio)
#define SND_MAGIC 0x5d010000
#define REC_RT 0x0c                       // the reply record word: header +0x0c, the run-time machines' second-note offers
#define RT_MAGIC 0x5d020000
// the reply record word: header +0x10, the slots whose second note sounds
#define REC_S2 0x10
#define S2_MAGIC 0x5d030000
// The state row of a voice (16 words at _vp_st + 64 v)
// the second note's generation + 1 (0: none)
#define ST_GEN 0
// the second note plays (its cursor, its envelope)
#define ST_ACT 1
// the first note's gain now (pair gain x envelope / post level)
#define ST_G1 2
// the second note's gain now
#define ST_G2 3
// g1 | g2 << 16
#define ST_W 4
// the second note's pitch against the first's, octaves
#define ST_X 5
// the voice's level after the filter now (_vp_amp ramps it to ST_POSTT)
#define ST_POST 6
// ... at the end of this block
#define ST_POSTT 7
// 1 / ST_POSTT
#define ST_INV 8
// pair mode: the notes' envelopes are applied here, not by the voice's generator call (2 from _vp_render in every block, less 1 in _vp_amp)
#define ST_MODE 9
// the second note's gate in the last block
#define ST_GATE2 10
// the first note's envelope level at the end of this block / post level
#define ST_M1 11
// the second note's envelope level at the end of this block (0: it has ended)
#define ST_L2 12
// ST_M1 of the block before (a run-time machine's block: the dispatch ramps)
#define ST_M1P 13
// the slot's words are a run-time machine's (the dispatch mixes)
#define ST_RT 14
// the second note's envelope level at the end of this block
#define ST_E2 15
#define ENV_WORDS 11
// record words 0 .. 6: ATK, HOLD, DEC, SUS, REL, reset, mode
#define ENV_PARAMS 7
// _dk_para word 25: 1 when 26 .. 28 hold this voice's gains (26 the first note's before, 27 now, 28 the second note's level)
#define PARA_ENV 25

.SECTION/PM seg_pmco;
.GLOBAL _vp_render;
.EXTERN _vp_fw_render;
.EXTERN _vp_engine;                       // dsp.voice.value.engine
.EXTERN _vp_env_off;                      // dsp.voice.value.amp_env_offset
.EXTERN _dk_para;                         // core/dsp-link: the second-note offer of a run-time machine (word 2: the slots that offered this block)
.EXTERN _dv_rec;                          // core/dsp-voice: [0] this block's reply record, [1] the one before (written by core/dsp-link's tail)
.EXTERN _vp_fw_env;                       // dsp.voice.fn.amp_env
.EXTERN _vp_rel_latch;                    // dsp.voice.value.release_latch: byte v the release of voice v; 0x20 bytes before it the amp trig bytes
.GLOBAL _vp_amp;

// The stock amp envelope generator on a scratch block: R4 = the record, R1 = the release byte, R2 = the trig byte (pushed as the voice loop
// pushes them, under one unused word). The record is stepped by 32 samples; R0-R2, R4, R8, R12, I4, I12, M4 are lost.
#define VP_ENV_STEP(LABEL) \
    R0 = 32; \
    DM(I7, M7) = R0; \
    DM(I7, M7) = R0; \
    DM(I7, M7) = R1; \
    DM(I7, M7) = R2; \
    R8 = _vp_scr; \
    R12 = R8; \
    DK_CALL(_vp_fw_env, LABEL); \
    MODIFY(I7, 4) (NW)

// _vp_scale: R4 = a voice record, R8 = x (float32 bits): the record's 64-bit step (+0x1a8 low, +0x1ac high, signed) times 2^x.
_vp_scale:
    DK_ENTER(7);
    DK_SAVE(2, R3);
    DK_SAVE(3, R6);
    DK_SAVE(4, R7);
    DK_SAVE(5, R9);
    DK_SAVE(6, R13);
    DK_SAVE(7, R15);
    R0 = I0;
    DK_SAVE(8, R0);
    I0 = R4;
    R9 = R8;
    DK_EXP2(F12, F9, R2, F13, R15, F15);  // the ratio
    R6 = DM(0x6a, I0);                    // low
    R7 = DM(0x6b, I0);                    // high
    R3 = 0;
    R7 = PASS R7;
    IF GE JUMP _vp_s_pos;
    R3 = 1;                               // negative: negate the 64-bit step
    R6 = -R6;
    R7 = NOT R7;
    R0 = PASS R6;
    IF NE JUMP _vp_s_pos;
    R7 = R7 + 1;
_vp_s_pos:
    R0 = 32;
    F1 = FLOAT R7 BY R0;                  // high * 2^32
    R2 = LSHIFT R6 BY -1;
    R0 = 1;
    F2 = FLOAT R2 BY R0;                  // low (unsigned)
    F1 = F1 + F2;
    F1 = F1 * F12;
    R0 = -32;
    R7 = TRUNC F1 BY R0;                  // high
    R0 = 32;
    F2 = FLOAT R7 BY R0;
    F1 = F1 - F2;                         // the low part, 0 .. 2^32
    R0 = -1;
    R6 = TRUNC F1 BY R0;
    R6 = LSHIFT R6 BY 1;
    R3 = PASS R3;
    IF EQ JUMP _vp_s_store;
    R6 = -R6;
    R7 = NOT R7;
    R0 = PASS R6;
    IF NE JUMP _vp_s_store;
    R7 = R7 + 1;
_vp_s_store:
    DM(0x6a, I0) = R6;
    DM(0x6b, I0) = R7;
    DK_RETADDR;
    DK_RESTORE(R3, 2);
    DK_RESTORE(R6, 3);
    DK_RESTORE(R7, 4);
    DK_RESTORE(R9, 5);
    DK_RESTORE(R13, 6);
    DK_RESTORE(R15, 7);
    DK_LEAVE(I0, 8);

// _vp_amp: the voice loop's CALL of the amp envelope generator (R4 = the voice's record, R8 = R12 = its block). A voice in pair mode has its
// envelopes in the block already: the block is scaled by the voice's post level (a ramp from ST_POST to ST_POSTT, nothing at 1); every other
// voice goes to the generator.
_vp_amp:
    R0 = _vp_engine;
    R1 = _vp_env_off;
    R0 = R0 + R1;
    R0 = R4 - R0;
    R1 = 373;                             // / 44 for the 32 records: (44 v x 373) >> 14 = v
    R0 = R0 * R1 (SSI);
    R0 = LSHIFT R0 BY -14;
    R0 = LSHIFT R0 BY 6;
    R1 = _vp_st;
    R0 = R0 + R1;
    I4 = R0;
    R0 = DM(ST_MODE, I4);
    R0 = PASS R0;
    IF EQ JUMP _vp_fw_env;
    R0 = R0 - 1;                          // _vp_render sets 2 in every block: a voice it no longer renders (another machine) is stock again
    DM(ST_MODE, I4) = R0;
    I12 = DM(-1, I6);
    R1 = DM(ST_POST, I4);
    R2 = DM(ST_POSTT, I4);
    R4 = 0x3f800000;
    COMP(F1, F4);
    IF NE JUMP _vp_amp_ramp;
    COMP(F2, F4);
    IF EQ JUMP _vp_amp_ret;
_vp_amp_ramp:
    F2 = F2 - F1;
    R0 = 0x3d000000;                      // 1 / 32
    F4 = F2 * F0;
    I4 = R8;
    LCNTR = 32, DO _vp_amp_l UNTIL LCE;
        F1 = F1 + F4;
        R0 = DM(0, I4);
        F0 = F0 * F1;
_vp_amp_l: DM(I4, M6) = R0;
_vp_amp_ret:
    JUMP (M14, I12) (DB);
    NOP;
    RFRAME;

_vp_render:
    DK_ENTER(20);
    DK_SAVE(2, R3);
    DK_SAVE(3, R5);
    DK_SAVE(4, R6);
    DK_SAVE(5, R7);
    DK_SAVE(6, R9);
    DK_SAVE(7, R10);
    DK_SAVE(8, R11);
    DK_SAVE(9, R13);
    DK_SAVE(10, R15);
    R0 = I0;
    DK_SAVE(11, R0);
    R0 = I1;
    DK_SAVE(12, R0);
    R0 = I2;
    DK_SAVE(13, R0);
    R0 = I3;
    DK_SAVE(14, R0);
    DK_SAVE(15, R4);                      // the voice record
    DK_SAVE(16, R8);                      // the output block
    // the voice and its slot: v = 32 - R14 (R14 is callee-saved by the renderer)
    R5 = 32;
    R5 = R5 - R14;                        // v
    R0 = 31;
    R5 = R5 AND R0;
    R6 = LSHIFT R5 BY -1;                 // k
    R7 = LSHIFT R5 BY 6;                  // v * 64 bytes: the state row
    R0 = _vp_st;
    R7 = R7 + R0;
    I2 = R7;
    R1 = ENV_STRIDE;                      // the voice's amp envelope record
    R1 = R5 * R1 (SSI);
    R0 = _vp_engine;
    R1 = R1 + R0;
    R0 = _vp_env_off;
    R1 = R1 + R0;
    DK_SAVE(17, R1);
    // the amp envelopes of the slot (its even voice): a bit of _vp_snd while the first note's sounds (stage below 5 and the level above -60 dB)
    // or the second note plays, a bit of _vp_snd2 while the second note plays; after the last even voice (30) the bits go into both reply
    // records (header +0x08 and +0x10: no ColdFire code reads them; rows 17 and up are Overbridge effect-bus samples and core/dsp-link's track words)
    R0 = 1;
    R0 = R5 AND R0;
    IF NE JUMP _vp_r_env_done;
    R3 = 1;
    R3 = LSHIFT R3 BY R6;
    R0 = DM(ST_ACT, I2);
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_first;
    R1 = DM(_vp_snd2);
    R1 = R1 OR R3;
    DM(_vp_snd2) = R1;
    JUMP _vp_r_env_set;
_vp_r_env_first:
    R1 = DM(-17, I6);
    I4 = R1;
    R0 = DM(7, I4);                       // the stage: 4 falling to 0 (release, AHD decay), 5 done
    R2 = 5;
    COMP(R0, R2);
    IF GE JUMP _vp_r_env_pub;
    R0 = DM(10, I4);                      // the level (negated)
    F0 = ABS F0;
    R2 = 0x3a83126f;                      // 0.001 (-60 dB)
    COMP(F0, F2);
    IF LT JUMP _vp_r_env_pub;
_vp_r_env_set:
    R1 = DM(_vp_snd);
    R1 = R1 OR R3;
    DM(_vp_snd) = R1;
_vp_r_env_pub:
    R0 = 30;
    COMP(R5, R0);
    IF NE JUMP _vp_r_env_done;
    R1 = DM(_vp_snd);
    R0 = SND_MAGIC;
    R1 = R1 OR R0;
    R0 = _dv_rec;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_clr;             // without core/dsp-voice no record addresses: the ColdFire estimates
    I4 = R0;
    R0 = DM(0, I4);
    R2 = DM(1, I4);
    R3 = REC_SND;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_b;
    R0 = R0 + R3;
    I4 = R0;
    DM(0, I4) = R1;
_vp_r_env_b:
    R2 = PASS R2;
    IF EQ JUMP _vp_r_env_s2;
    R2 = R2 + R3;
    I4 = R2;
    DM(0, I4) = R1;
_vp_r_env_s2:
    R1 = DM(_vp_snd2);
    R0 = S2_MAGIC;
    R1 = R1 OR R0;
    R0 = _dv_rec;
    I4 = R0;
    R0 = DM(0, I4);
    R2 = DM(1, I4);
    R3 = REC_S2;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_s2b;
    R0 = R0 + R3;
    I4 = R0;
    DM(0, I4) = R1;
_vp_r_env_s2b:
    R2 = PASS R2;
    IF EQ JUMP _vp_r_env_rt;
    R2 = R2 + R3;
    I4 = R2;
    DM(0, I4) = R1;
    // the slots whose run-time machine offered a second note (`_dk_para` word 2, set by the machines dispatch; sdk/dsp/contract/dk_para.inc)
    // into header +0x0c of both records, 0x5D02 << 16 | 16 bits, then cleared (no ColdFire code reads header bytes +0x04 to +0x15)
_vp_r_env_rt:
    R0 = _dk_para;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_clr;             // without core/dsp-link's word: no report
    I4 = R0;
    R1 = DM(2, I4);
    R2 = 0;
    DM(2, I4) = R2;
    R2 = RT_MAGIC;
    R1 = R1 OR R2;
    R0 = _dv_rec;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_clr;
    I4 = R0;
    R0 = DM(0, I4);
    R2 = DM(1, I4);
    R3 = REC_RT;
    R0 = PASS R0;
    IF EQ JUMP _vp_r_env_rb;
    R0 = R0 + R3;
    I4 = R0;
    DM(0, I4) = R1;
_vp_r_env_rb:
    R2 = PASS R2;
    IF EQ JUMP _vp_r_env_clr;
    R2 = R2 + R3;
    I4 = R2;
    DM(0, I4) = R1;
_vp_r_env_clr:
    R0 = 0;
    DM(_vp_snd) = R0;
    DM(_vp_snd2) = R0;
_vp_r_env_done:
    R0 = SND_STRIDE;
    R6 = R6 * R0 (SSI);
    R0 = FRAME_COPY + SND + 0x12;
    R6 = R6 + R0;                         // the word whose high half is g0
    I1 = R6;
    R9 = DM(0, I1);
    R9 = LSHIFT R9 BY -16;                // g0
    R10 = DM(1, I1);                      // g1 | g2 << 16
    R11 = DM(2, I1);                      // g3 | g4 << 16
    R13 = DM(3, I1);                      // g5 in the low half
    R3 = 0;                               // the words: 0 none, 1 this file's (0xD1), 2 a run-time machine's (0xD2)
    R6 = 0;                               // a second note plays
    R7 = 0;                               // its gate
    R15 = 0;                              // it starts in this block
    R0 = 0xffff;
    R13 = R13 AND R0;
    R0 = 0x5a5a;
    R0 = R9 XOR R0;
    COMP(R0, R13);
    IF NE JUMP _vp_a_words;
    R0 = LSHIFT R9 BY -8;
    R1 = 0xd1;
    COMP(R0, R1);
    IF NE JUMP _vp_a_rt;
    R3 = 1;
    R6 = 1;
    R6 = R11 AND R6;                      // g3 bit 0
    R7 = LSHIFT R9 BY -7;                 // g0 bit 7
    R1 = 1;
    R7 = R7 AND R1;
    R1 = 0x7f;
    R9 = R9 AND R1;                       // the generation
    JUMP _vp_a_words;
_vp_a_rt:
    R1 = 0xd2;
    COMP(R0, R1);
    IF NE JUMP _vp_a_words;
    R3 = 2;
    R6 = 1;
    R6 = R11 AND R6;                      // h3 bit 0
    R7 = LSHIFT R11 BY -1;                // h3 bit 1
    R1 = 1;
    R7 = R7 AND R1;
    R1 = 0xf;
    R9 = R9 AND R1;
_vp_a_words:
    // the second note: a new generation starts it (a second note of this file that still sounds is faded out first, in this block)
    R6 = PASS R6;
    IF EQ JUMP _vp_a_none;
    R0 = R9 + 1;                          // stored + 1 (0 is "none")
    R1 = DM(ST_GEN, I2);
    COMP(R0, R1);
    IF EQ JUMP _vp_a_same;
    R1 = 1;
    COMP(R3, R1);
    IF NE JUMP _vp_a_new;                 // a run-time machine swaps its playheads itself
    R1 = DM(ST_ACT, I2);
    R1 = PASS R1;
    IF EQ JUMP _vp_a_new;
    R1 = DM(ST_G2, I2);
    R1 = PASS R1;
    IF EQ JUMP _vp_a_new;
    R6 = 0;
    JUMP _vp_a_none;
_vp_a_new:
    DM(ST_GEN, I2) = R0;
    R15 = 1;
    DM(ST_ACT, I2) = R15;
    DM(ST_GATE2, I2) = R15;               // its release goes out in a later block than its trig (the generator reads the trig first)
    R0 = R3 - 1;
    DM(ST_RT, I2) = R0;
    JUMP _vp_a_gen;
_vp_a_same:
    R1 = DM(ST_ACT, I2);
    R1 = PASS R1;
    IF EQ R6 = PASS R1;                   // it has ended
    JUMP _vp_a_gen;
_vp_a_none:
    R0 = 0;
    DM(ST_GEN, I2) = R0;
_vp_a_gen:
    // the voice's trig and release bytes
    R0 = 0xfffffffc;
    R0 = R5 AND R0;
    R1 = _vp_rel_latch;
    R0 = R0 + R1;
    I4 = R0;
    R1 = DM(0, I4);
    R2 = DM(-8, I4);
    R0 = 3;
    R0 = R5 AND R0;
    R0 = LSHIFT R0 BY 3;
    R0 = -R0;
    R1 = LSHIFT R1 BY R0;
    R2 = LSHIFT R2 BY R0;
    R0 = 0xff;
    R1 = R1 AND R0;
    R2 = R2 AND R0;
    DK_SAVE(18, R1);                      // release
    DK_SAVE(19, R2);                      // trig
    R0 = DM(-17, I6);
    I0 = R0;                              // the voice's envelope record
    R0 = DM(ST_MODE, I2);
    R0 = PASS R0;
    IF NE JUMP _vp_a_mode;
    R15 = PASS R15;
    IF EQ JUMP _vp_a_off;
    // pair mode starts: the post level goes on from the voice's level (at least 0.25, the block ramps to it)
    R0 = DM(10, I0);
    F0 = ABS F0;
    R1 = DM(7, I0);
    R2 = 5;
    COMP(R1, R2);
    IF GE R0 = R0 - R0;
    DM(ST_POST, I2) = R0;
    R1 = 0x3e800000;                      // 0.25
    F0 = MAX(F0, F1);
    R1 = 0x3f800000;
    F0 = MIN(F0, F1);
    DM(ST_POSTT, I2) = R0;
    R2 = 0x40000000;
    DK_RECIP(F12, F0, F2, F4);
    DM(ST_INV, I2) = R12;
    DM(ST_G1, I2) = R1;
    DM(ST_M1P, I2) = R1;
    R0 = 0;
    DM(ST_G2, I2) = R0;
    R0 = 1;
    DM(ST_MODE, I2) = R0;
    JUMP _vp_a_env;
_vp_a_off:
    R0 = 0x3f800000;                      // no pair mode: the stock voice
    DM(ST_M1, I2) = R0;
    R0 = 0;
    DM(ST_L2, I2) = R0;
    JUMP _vp_a_pub;
_vp_a_mode:
    // pair mode ends when the second note has ended and faded and the first note's envelope is below -60 dB on its way to 0, without a trig
    R15 = PASS R15;
    IF NE JUMP _vp_a_adv;
    R0 = DM(ST_ACT, I2);
    R0 = PASS R0;
    IF NE JUMP _vp_a_adv;
    R0 = DM(ST_G2, I2);
    R0 = PASS R0;
    IF NE JUMP _vp_a_adv;
    R0 = DM(-19, I6);
    R0 = PASS R0;
    IF NE JUMP _vp_a_adv;
    R0 = DM(7, I0);
    R1 = 4;
    COMP(R0, R1);
    IF LT JUMP _vp_a_adv;
    R0 = DM(10, I0);
    F0 = ABS F0;
    R1 = 0x3a83126f;
    COMP(F0, F1);
    IF GE JUMP _vp_a_adv;
    R0 = 0;
    DM(ST_MODE, I2) = R0;
    R0 = 0x3f800000;
    DM(ST_G1, I2) = R0;
    JUMP _vp_a_off;
_vp_a_adv:
    // the post level: the last block's target is now; below 1 it rises by 2^(1/4) per block
    R0 = DM(ST_POSTT, I2);
    DM(ST_POST, I2) = R0;
    R1 = 0x3f800000;
    COMP(F0, F1);
    IF GE JUMP _vp_a_env;
    R2 = 0x3f9837f0;                      // 2^(1/4)
    F0 = F0 * F2;
    R4 = DM(ST_INV, I2);
    R2 = 0x3f5744fd;                      // 2^(-1/4)
    F4 = F4 * F2;
    COMP(F0, F1);
    IF LT JUMP _vp_a_adv_set;
    R0 = R1;
    R4 = R1;
_vp_a_adv_set:
    DM(ST_POSTT, I2) = R0;
    DM(ST_INV, I2) = R4;
_vp_a_env:
    R0 = 2;
    DM(ST_MODE, I2) = R0;
    // the first note's envelope: the voice's record, stepped with the voice's trig and release
    R4 = DM(-17, I6);
    R1 = DM(-18, I6);
    R2 = DM(-19, I6);
    VP_ENV_STEP(_vp_a_e1);
    R0 = DM(10, I0);
    F0 = ABS F0;
    R1 = DM(7, I0);
    R2 = 5;
    COMP(R1, R2);
    IF GE R0 = R0 - R0;
    R1 = DM(ST_INV, I2);
    F0 = F0 * F1;
    DM(ST_M1, I2) = R0;
    // the second note's envelope: its own record with the voice's parameter words, its own trig and release
    R13 = 0;                              // its level (0: ended)
    R0 = DM(ST_ACT, I2);
    R0 = PASS R0;
    IF EQ JUMP _vp_a_l2;
    R6 = PASS R6;
    IF EQ JUMP _vp_a_l2;                  // let go by the slot: it fades out in this block
    R0 = ENV_STRIDE;
    R0 = R5 * R0 (SSI);
    R1 = _vp_e2;
    R0 = R0 + R1;
    I3 = R0;
    LCNTR = ENV_PARAMS, DO _vp_a_par UNTIL LCE;
        R0 = DM(I0, M6);
_vp_a_par: DM(I3, M6) = R0;
    R4 = DM(-17, I6);
    I0 = R4;
    R0 = ENV_STRIDE;
    R0 = R5 * R0 (SSI);
    R1 = _vp_e2;
    R4 = R0 + R1;
    I3 = R4;
    R1 = 0;                               // release
    R15 = PASS R15;
    IF EQ JUMP _vp_a_e2rel;
    R0 = DM(8, I0);                       // a new note: the level 0, the generator's other words as the voice's
    DM(8, I3) = R0;
    DM(7, I3) = R1;
    DM(9, I3) = R1;
    DM(10, I3) = R1;
    JUMP _vp_a_e2go;
_vp_a_e2rel:
    R0 = DM(ST_GATE2, I2);
    DM(ST_GATE2, I2) = R7;
    R7 = PASS R7;
    IF EQ R1 = PASS R0;                   // the gate fell: 1 for this block
_vp_a_e2go:
    R2 = R15;                             // trig
    VP_ENV_STEP(_vp_a_e2);
    R0 = DM(10, I3);
    F0 = ABS F0;
    R1 = DM(7, I3);
    R2 = 4;
    COMP(R1, R2);
    IF LT JUMP _vp_a_e2on;
    R2 = 5;
    COMP(R1, R2);
    IF GE JUMP _vp_a_l2;                  // done
    R2 = 0x3a83126f;
    COMP(F0, F2);
    IF LT JUMP _vp_a_l2;                  // below -60 dB on its way to 0
_vp_a_e2on:
    R2 = 0x3089705f;                      // 1e-9: a note that plays never has the level 0
    F0 = MAX(F0, F2);
    DM(ST_E2, I2) = R0;
    R13 = R0;                             // not divided by the post level: a second note is never hotter into the filter than its envelope
_vp_a_l2:
    DM(ST_L2, I2) = R13;
    R13 = PASS R13;
    IF NE JUMP _vp_a_pub;
    R0 = DM(ST_RT, I2);                   // a run-time machine fades its playhead itself: the note has ended
    R0 = PASS R0;
    IF EQ JUMP _vp_a_pub;
    R0 = 0;
    DM(ST_ACT, I2) = R0;
_vp_a_pub:
    // the gains of a run-time machine's voice, for the machines dispatch
    R0 = _dk_para;
    R0 = PASS R0;
    IF EQ JUMP _vp_a_done;
    I4 = R0;
    R0 = 0;
    R1 = DM(ST_MODE, I2);
    R1 = PASS R1;
    IF EQ JUMP _vp_a_pubf;
    R1 = DM(ST_RT, I2);
    R1 = PASS R1;
    IF EQ JUMP _vp_a_pubf;
    R1 = DM(ST_M1P, I2);
    DM(PARA_ENV + 1, I4) = R1;
    R1 = DM(ST_M1, I2);
    DM(PARA_ENV + 2, I4) = R1;
    DM(ST_M1P, I2) = R1;
    R1 = DM(ST_L2, I2);
    DM(PARA_ENV + 3, I4) = R1;
    R0 = 1;
_vp_a_pubf:
    DM(PARA_ENV, I4) = R0;
_vp_a_done:
    // ANALOG: the first note's step times 2^(fine1 / 120000)
    R0 = 1;
    COMP(R3, R0);
    IF NE JUMP _vp_r_stock;
    R0 = ASHIFT R11 BY -16;               // g4: fine1
    R0 = PASS R0;
    IF EQ JUMP _vp_r_stock;
    F0 = FLOAT R0;
    R1 = 0x370bcf65;                      // 1 / 120000
    F0 = F0 * F1;
    R4 = DM(-15, I6);
    R8 = R0;
    DK_CALL(_vp_scale, _vp_r_fine);
_vp_r_stock:
    R4 = DM(-15, I6);
    R8 = DM(-16, I6);
    R12 = 32;
    DK_CALL(_vp_fw_render, _vp_r_stocked);
    R0 = DM(ST_MODE, I2);
    R0 = PASS R0;
    IF EQ JUMP _vp_r_leave;               // no pair mode: the stock block
    R0 = DM(ST_RT, I2);
    R0 = PASS R0;
    IF NE JUMP _vp_r_leave;               // a run-time machine: the dispatch has applied the gains
    R0 = DM(ST_ACT, I2);
    R0 = PASS R0;
    IF EQ JUMP _vp_r_single;
    R6 = PASS R6;
    IF EQ JUMP _vp_r_render;              // fading out: at the last interval
    // the second note's x = g1 / 3072 + (fine2 - fine1) / 120000
    R0 = 0xffff;
    R0 = R11 AND R0;                      // g3
    R0 = LSHIFT R0 BY 16;
    R0 = ASHIFT R0 BY -17;                // fine2, signed
    R1 = ASHIFT R11 BY -16;               // fine1
    R0 = R0 - R1;
    F0 = FLOAT R0;
    R1 = 0x370bcf65;                      // 1 / 120000
    F0 = F0 * F1;
    R1 = LSHIFT R10 BY 16;
    R1 = ASHIFT R1 BY -16;                // g1, signed
    F1 = FLOAT R1;
    R2 = 0x39aaaaab;                      // 1 / 3072
    F1 = F1 * F2;
    F0 = F0 + F1;
    DM(ST_X, I2) = R0;
    DM(ST_W, I2) = R10;
    R15 = PASS R15;
    IF EQ JUMP _vp_r_render;
    // a new note: the shadow record is a copy of the voice record
    R0 = REC_BYTES;
    R0 = R5 * R0 (SSI);
    R1 = _vp_sh;
    R0 = R0 + R1;
    I3 = R0;                              // shadow
    R0 = DM(-15, I6);
    I0 = R0;                              // stock
    LCNTR = REC_WORDS, DO _vp_r_copy UNTIL LCE;
        R0 = DM(I0, M6);
_vp_r_copy: DM(I3, M6) = R0;
    R0 = REC_BYTES;
    R0 = R5 * R0 (SSI);
    R1 = _vp_sh;
    R0 = R0 + R1;
    I3 = R0;
    // the decimator state (+0x104 .. +0x17b) and the flags +0x17c .. +0x17f: cleared
    R1 = I3;
    R2 = 0x104;
    R1 = R1 + R2;
    I0 = R1;
    R0 = 0;
    LCNTR = 31, DO _vp_r_clr UNTIL LCE;
_vp_r_clr: DM(I0, M6) = R0;
    // the position: START (+0x198, +0x19c), or in reverse the end (+0x1a0, +0x1a4) less a half, as the stock setter seeds it
    R0 = DM(0x6e, I3);                    // +0x1b8: active, mark, seed, reverse (bytes 0..3)
    R1 = LSHIFT R0 BY -24;
    R1 = PASS R1;
    IF NE JUMP _vp_r_rev;
    R2 = DM(0x66, I3);
    DM(0x6c, I3) = R2;
    R2 = DM(0x67, I3);
    DM(0x6d, I3) = R2;
    JUMP _vp_r_seeded;
_vp_r_rev:
    R2 = DM(0x68, I3);
    R0 = 0x80000000;
    R2 = R2 + R0;
    DM(0x6c, I3) = R2;
    R2 = DM(0x69, I3);
    R0 = -1;
    R2 = R2 + R0 + CI;
    DM(0x6d, I3) = R2;
_vp_r_seeded:
    R1 = LSHIFT R1 BY 24;                 // keep reverse, clear seed and mark
    R2 = 1;
    R1 = R1 OR R2;                        // active
    DM(0x6e, I3) = R1;

_vp_r_render:
    R0 = REC_BYTES;
    R0 = R5 * R0 (SSI);
    R1 = _vp_sh;
    R0 = R0 + R1;
    I3 = R0;                              // shadow
    R0 = DM(-15, I6);
    I0 = R0;                              // stock
    // the parameter words +0x184 .. +0x1af (rate, frames, bounds, step) and the play flags
    R0 = 0x184;
    R1 = I0;
    R1 = R1 + R0;
    I4 = R1;
    R1 = I3;
    R1 = R1 + R0;
    I1 = R1;
    LCNTR = 11, DO _vp_r_pcopy UNTIL LCE;
        R0 = DM(I4, M6);
_vp_r_pcopy: DM(I1, M6) = R0;
    R0 = DM(0x6e, I0);                    // the stock reverse byte into the shadow's
    R1 = DM(0x6e, I3);
    R2 = 0x00ffffff;
    R1 = R1 AND R2;
    R2 = 0xff000000;
    R0 = R0 AND R2;
    R1 = R1 OR R0;
    DM(0x6e, I3) = R1;
    R0 = DM(0x6f, I0);                    // the loop flag word
    DM(0x6f, I3) = R0;
    // the step times 2^x, then the second note into the scratch block
    R4 = I3;
    R8 = DM(ST_X, I2);
    DK_CALL(_vp_scale, _vp_r_scaled);
    R4 = I3;
    R8 = _vp_tmp;
    R12 = 32;
    DK_CALL(_vp_fw_render, _vp_r_shadow);
    // the gains: the first note ramps to its envelope times the pair gain (1 - 0.25 x the second note's envelope: 0.75 under a second note
    // at full level, 1 again as it fades), the second to its envelope times 2^(g2 / 2048) (its velocity against the first note's and the
    // pair gain 0.75, worked out by the ColdFire; 0 when it ends)
    R13 = DM(ST_M1, I2);
    R11 = DM(ST_L2, I2);
    R11 = PASS R11;
    IF EQ JUMP _vp_r_targets;
    R0 = DM(ST_E2, I2);
    R1 = 0x3e800000;                      // 0.25
    F0 = F0 * F1;
    R1 = 0x3f800000;
    F0 = F1 - F0;
    F13 = F13 * F0;
    R10 = DM(ST_W, I2);
    R12 = ASHIFT R10 BY -16;              // g2, signed
    F12 = FLOAT R12;
    R0 = 0x3a000000;                      // 1 / 2048
    F12 = F12 * F0;
    DK_EXP2(F10, F12, R2, F1, R15, F15);
    F11 = F11 * F10;
_vp_r_targets:
    R9 = DM(ST_G1, I2);                   // first note's gain now
    R10 = DM(ST_G2, I2);                  // second note's gain now
    R0 = 0x3d000000;                      // 1 / 32
    F2 = F13 - F9;
    F6 = F2 * F0;                         // first step
    F2 = F11 - F10;
    F7 = F2 * F0;                         // second step
    R0 = DM(-16, I6);
    I0 = R0;                              // the output block
    R0 = _vp_tmp;
    I1 = R0;
    LCNTR = 32, DO _vp_r_mix UNTIL LCE;
        F9 = F9 + F6;
        F10 = F10 + F7;
        R0 = DM(0, I0);
        F0 = F0 * F9;
        R1 = DM(I1, M6);
        F1 = F1 * F10;
        F0 = F0 + F1;
_vp_r_mix: DM(I0, M6) = R0;
    DM(ST_G1, I2) = F13;                  // exactly the targets after the block
    DM(ST_G2, I2) = F11;
    F11 = PASS F11;
    IF NE JUMP _vp_r_leave;
    R0 = 0;                               // faded out: the cursor stops
    DM(ST_ACT, I2) = R0;
    JUMP _vp_r_leave;

    // pair mode without a second note: the first note's envelope
_vp_r_single:
    R9 = DM(ST_G1, I2);
    R13 = DM(ST_M1, I2);
    R0 = 0x3d000000;                      // 1 / 32
    F2 = F13 - F9;
    F6 = F2 * F0;
    R0 = DM(-16, I6);
    I0 = R0;
    LCNTR = 32, DO _vp_r_one UNTIL LCE;
        F9 = F9 + F6;
        R0 = DM(0, I0);
        F0 = F0 * F9;
_vp_r_one: DM(I0, M6) = R0;
    DM(ST_G1, I2) = F13;

_vp_r_leave:
    DK_RETADDR;
    DK_RESTORE(R3, 2);
    DK_RESTORE(R5, 3);
    DK_RESTORE(R6, 4);
    DK_RESTORE(R7, 5);
    DK_RESTORE(R9, 6);
    DK_RESTORE(R10, 7);
    DK_RESTORE(R11, 8);
    DK_RESTORE(R13, 9);
    DK_RESTORE(R15, 10);
    DK_RESTORE(I0, 11);
    DK_RESTORE(I1, 12);
    DK_RESTORE(I2, 13);
    DK_LEAVE(I3, 14);

.SECTION/DM seg_dmda;
.PKDATA _vp_snd, 4;                     // the slots whose amp envelope sounds, gathered over the voice loop
.PKDATA _vp_snd2, 4;                    // the slots whose second note plays
.PKDATA _vp_st, 2048;                    // 32 voices x 16 words: the ST_* words
.PKDATA _vp_tmp, 128;                    // the second note's block
.PKDATA _vp_scr, 128;                    // the block the envelopes are stepped on
.PKDATA _vp_e2, 1408;                    // 32 second-note amp envelope records of 11 words
.PKDATA _vp_sh, 15104;                   // 32 shadow voice records of 0x1d8 bytes
