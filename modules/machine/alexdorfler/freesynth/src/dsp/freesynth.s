// alexdorfler/freesynth: a groovebox synth voice of the SDK contract (<dk/gen/machine.h>), one body for both devices.
//
// The oscillator section of a classic groovebox synth part: sixteen oscillator types, each with a WAVE choice and two edit
// controls, then GLIDE and LEVEL. The track's own FLTR, AMP and LFO pages run after it, as on a sample.
// Parameter words (src/freesynth.h), all raw 0 .. 127 (<< 8):
//   0 TYPE   0 WAVE FORM  1 DUAL  2 CHORD  3 UNISON  4 RING MOD  5 OSC SYNC  6 VPM  7 WS  8 CROSS MOD  9 ADDITIVE
//            10 FORMANT  11 COMB  12 NOISE  13 PCM+COMB  14 AUDIO IN+COMB (silent: a machine has no audio input)  15 PCM+WS
//   1 WAVE   the type's wave list (src/freesynth.h); for 13 and 15 the pool entry 0 .. 15 (latched at note-on)
//   2 EDIT1, 3 EDIT2   the type's two controls; a bipolar control reads 64 as 0 (-63 .. +63 on the original is 1 .. 127)
//   4 GLIDE  the time the pitch takes to reach a new note; 0 is none
//   5 LEVEL
// Pitch offsets of -63 .. +63: +-47 is +-1 octave, +-63 is +-2 octaves (0 .. 47 linear to one octave, then 16 steps to the next).
// Pitches of 0 .. 127: 31.75 steps per octave (31 is about one octave, 127 four). Harmonics 0.25 .. 32: 2^(-2 + 7 v / 127).
//
// State per voice (words; byte offsets are 4 x these). The first STATE_CLEAR bytes are cleared at note-on:
//   0-5 oscillator phases   6-11 increments   12-17 1 / increment   18 SVF low-pass   19 SVF band-pass   20 noise S&H value
//   21 S&H phase   22 comb write index (words)   23 glide offset (pitch word units)   24 blocks since the note-on   25 EDIT1 0 .. 1
//   26 EDIT2 raw 0 .. 127   27-29 the type's own numbers   30 gain   31 type   32 wave 1   33 wave 2   34 voices summed
//   35 the base pitch in octaves   40 sync ratio   41 pulse width   42 fold gain   43 output pointer
//   44-49 the PCM reader's cursor (start, end, index, fraction, rate Q16.16, done; byte 176)   50 the pool entry's token
//   (0: none, the PCM types are silent)   51 its plane base   52 its frames   53 its rate in Hz   54 its pool index
//   64-4159 the comb line (4096 words)
//   4160 the last pitch, 4161 its valid flag: kept over note-ons for GLIDE
//   4162-4193 the PCM block (byte 16648), written before it is read in every block
// Loop registers: I0 the output, I3 the state, F9 the gain, F11 1.0, F7 0.0; each type's body runs once per sample and
// returns the sample in F4. Helpers clobber F0-F3, F5, F6, F10, F12 (and F13, F14 in _fs_wf).

#include "dk_machine.inc"
#include "dsp/util/recip.inc"
#include "dsp/contract/call.inc"
#include "dsp/sample/float.inc"
#include "dsp/sample/pcm16.inc"
#include "dsp/sample/bank.inc"
#include "dsp/sample/pool.inc"

#define FS_STATE_CLEAR 16640
#define FS_STATE_BYTES 16776
#define FS_PCM_CURSOR 176
#define FS_PCM_BUF 16648

// I2 = the record and I1 = the control set of pool index R0 (normal-word addresses); ready 3 instructions later. Clobbers R1, R2.
#define FS_POOL_PTRS \
    R1 = _freesynth_sample_rec; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 3; \
    R1 = R1 + R2; \
    I2 = R1; \
    R1 = _freesynth_sample_ctl; \
    R1 = LSHIFT R1 BY -2; \
    R2 = LSHIFT R0 BY 2; \
    R1 = R1 + R2; \
    I1 = R1

.SECTION/PM seg_pmco;
.GLOBAL _freesynth_render;
.GLOBAL _freesynth_note_on;
.EXTERN _dv_exp2;

_freesynth_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I1 = R12;                             // the parameter words
    R11 = 0x3f800000;
    R7 = 0;

    // ---- TYPE, WAVE, EDIT1, EDIT2 ----
    R0 = DM(0, I1);
    R0 = LSHIFT R0 BY -8;
    R1 = 15;
    R0 = MIN(R0, R1);
    DM(31, I3) = R0;
    R0 = DM(1, I1);
    R0 = LSHIFT R0 BY -8;
    DM(32, I3) = R0;
    R0 = DM(2, I1);
    F0 = FLOAT R0;
    R1 = 0x38010204;
    F0 = F0 * F1;
    F0 = MIN(F0, F11);
    DM(25, I3) = R0;
    R0 = DM(3, I1);
    F0 = FLOAT R0;
    R1 = 0x3b800000;
    F0 = F0 * F1;
    DM(26, I3) = R0;

    // ---- GLIDE: the offset to the new note falls by 1 - 1 / (1500 T) each block, T = 8 ms + 0.5 s g^2 ----
    R0 = DM(4, I1);
    F0 = FLOAT R0;
    R1 = 0x38010204;
    F0 = F0 * F1;
    R2 = DM(23, I3);
    F3 = F0 * F0;
    R1 = 0x3f000000;
    F3 = F3 * F1;
    R1 = 0x3c03126f;
    F3 = F3 + F1;
    R1 = 0x44bb8000;
    F3 = F3 * F1;
    R5 = 0x40000000;
    DK_RECIP(F4, F3, F5, F6);
    F4 = F11 - F4;
    F4 = MAX(F4, F7);
    F2 = F2 * F4;
    COMP(F0, F7);
    IF EQ F2 = PASS F7;
    DM(23, I3) = R2;
    R0 = DM(DK_IN_W_PITCH, I2);
    F0 = FLOAT R0;
    F0 = F0 + F2;
    R1 = I3;
    R3 = FS_STATE_CLEAR;
    R1 = R1 + R3;
    I4 = R1;
    DM(0, I4) = R0;                       // the last pitch, for the next note's glide
    R3 = 1;
    DM(1, I4) = R3;
    R1 = 0x39aaaaab;
    F0 = F0 * F1;
    DM(35, I3) = R0;                      // octaves above MIDI note 0

    // ---- gain: velocity * 0.5 * LEVEL, brought up over two blocks after the note-on ----
    R0 = DM(DK_IN_W_VELOCITY, I2);
    F0 = FLOAT R0;
    R1 = 0x38010204;
    F0 = F0 * F1;
    R1 = 0x3f000000;
    F0 = F0 * F1;
    R1 = DM(5, I1);
    F1 = FLOAT R1;
    R2 = 0x38010204;
    F1 = F1 * F2;
    F0 = F0 * F1;
    R2 = DM(24, I3);
    F1 = FLOAT R2;
    R3 = 0x3f000000;
    F1 = F1 * F3;
    F1 = MIN(F1, F11);
    F0 = F0 * F1;
    R9 = R0;                              // F9: the gain, kept by every setup and body
    R3 = R2 + 1;
    R1 = 8;
    COMP(R2, R1);
    IF GE R3 = PASS R2;
    DM(24, I3) = R3;
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;                              // kept by every setup and body

    // ---- the type's setup, then its block loop ----
    R0 = DM(31, I3);
    R1 = 0;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_wform;
    R1 = 1;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_dual;
    R1 = 2;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_chord;
    R1 = 3;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_unison;
    R1 = 4;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_ring;
    R1 = 5;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_sync;
    R1 = 6;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_vpm;
    R1 = 7;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_ws;
    R1 = 8;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_cross;
    R1 = 9;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_add;
    R1 = 10;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_formant;
    R1 = 11;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_comb;
    R1 = 12;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_noise;
    R1 = 13;
    COMP(R0, R1);
    IF EQ JUMP _fs_s_pcmcomb;
    R1 = 14;
    COMP(R0, R1);
    IF EQ JUMP _fs_r_audioin;
    JUMP _fs_s_pcmws;

// ==== setups (run once per block; they keep I0, I1, I3, F7, F9, F11) ====

// 0 WAVE FORM: WAVE Saw/Pulse/Tri/Sin; EDIT1 the shape; EDIT2 oscillator 2's pitch (silent at 0)
_fs_s_wform:
    R0 = DM(32, I3);
    R1 = 3;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    CALL _fs_wfprm;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    CALL _fs_bip;
    R2 = 1;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    R1 = 0x42800000;
    R2 = R11;
    COMP(F0, F1);
    IF EQ R2 = PASS R7;
    DM(27, I3) = R2;
    JUMP _fs_r_wform;

// the pair types: WAVE = 20 combinations oscillator 1 (Saw Squ Tri Sin) x oscillator 2 (Saw Squ Tri Sin Noise);
// oscillator 2 at the EDIT2 pitch
_fs_s_pair:
    R0 = DM(32, I3);
    R1 = 19;
    R0 = MIN(R0, R1);
    F1 = FLOAT R0;
    R2 = 0x3e4ccccd;
    F1 = F1 * F2;
    R2 = 0x3c23d70a;
    F1 = F1 + F2;
    R3 = TRUNC F1;                        // wave 1 = index / 5
    F2 = FLOAT R3;
    R5 = 0x40a00000;
    F2 = F2 * F5;
    F1 = FLOAT R0;
    F1 = F1 - F2;
    R4 = TRUNC F1;                        // wave 2 = index mod 5
    DM(32, I3) = R3;
    DM(33, I3) = R4;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    CALL _fs_bip;
    R2 = 1;
    CALL _fs_setosc;
    RTS;

// 1 DUAL: EDIT1 the balance
_fs_s_dual:
    CALL _fs_s_pair;
    R0 = DM(25, I3);
    DM(27, I3) = R0;
    JUMP _fs_r_dual;

// 4 RING MOD: EDIT1 oscillator 1 .. the ring product
_fs_s_ring:
    CALL _fs_s_pair;
    R0 = DM(25, I3);
    DM(27, I3) = R0;
    JUMP _fs_r_ring;

// 8 CROSS MOD: EDIT1 the depth of oscillator 2 on oscillator 1's frequency
_fs_s_cross:
    CALL _fs_s_pair;
    R0 = DM(25, I3);
    R1 = 0x40400000;
    F0 = F0 * F1;
    DM(27, I3) = R0;
    JUMP _fs_r_cross;

// 2 CHORD: WAVE Saw/Square/Tri/Sin; EDIT1 the chord (16, EDIT1 / 8); EDIT2 the voicing -3 .. +3
_fs_s_chord:
    R0 = DM(32, I3);
    R1 = 3;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    R0 = DM(2, I1);
    R0 = LSHIFT R0 BY -11;
    R1 = 15;
    R0 = MIN(R0, R1);
    R4 = 0;
    // the chord's packed intervals (voice 2 | voice 3 << 8 | voice 4 << 16) into R4
    R5 = 16713476;                        // Major
    R1 = 0;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 591620;                        // 6th
    R1 = 1;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 657156;                        // 7th
    R1 = 2;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 722692;                        // M7
    R1 = 3;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 656900;                        // m7(b5)a
    R1 = 4;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 16713475;                        // minor
    R1 = 5;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 591619;                        // m6
    R1 = 6;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 657155;                        // m7
    R1 = 7;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 722691;                        // mMaj7
    R1 = 8;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 16713219;                        // dim
    R1 = 9;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 591363;                        // dim7
    R1 = 10;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 656899;                        // m7(b5)
    R1 = 11;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 16713732;                        // aug
    R1 = 12;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 657412;                        // aug7
    R1 = 13;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 16713477;                        // sus4
    R1 = 14;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    R5 = 657157;                        // sus7
    R1 = 15;
    COMP(R0, R1);
    IF EQ R4 = PASS R5;
    F12 = PASS F7;                        // the root
    R1 = 255;
    R2 = R4 AND R1;
    F13 = FLOAT R2;
    R2 = LSHIFT R4 BY -8;
    R2 = R2 AND R1;
    F14 = FLOAT R2;
    R2 = LSHIFT R4 BY -16;
    R2 = R2 AND R1;
    R3 = 4;
    R5 = 3;
    COMP(R2, R1);
    IF EQ R3 = PASS R5;
    F15 = FLOAT R2;
    DM(34, I3) = R3;                      // 3 or 4 voices
    // voicing v = round(6 EDIT2 / 127) - 3: v > 0 lifts the v lowest notes an octave, v < 0 drops the |v| highest
    R0 = DM(26, I3);
    R1 = 0x3d418306;
    F0 = F0 * F1;
    R1 = 0x3f000000;
    F0 = F0 + F1;
    R0 = TRUNC F0;
    R1 = 3;
    R0 = R0 - R1;
    R0 = MIN(R0, R1);
    R1 = -3;
    R0 = MAX(R0, R1);
    R6 = 0x41400000;
    R1 = 1;
    COMP(R0, R1);
    IF GE F12 = F12 + F6;
    R1 = 2;
    COMP(R0, R1);
    IF GE F13 = F13 + F6;
    R1 = 3;
    COMP(R0, R1);
    IF GE F14 = F14 + F6;
    R1 = 4;
    COMP(R3, R1);
    IF NE JUMP _fs_cv3;
    R1 = -1;
    COMP(R0, R1);
    IF LE F15 = F15 - F6;
    R1 = -2;
    COMP(R0, R1);
    IF LE F14 = F14 - F6;
    R1 = -3;
    COMP(R0, R1);
    IF LE F13 = F13 - F6;
    JUMP _fs_cvd;
_fs_cv3:
    R1 = -1;
    COMP(R0, R1);
    IF LE F14 = F14 - F6;
    R1 = -2;
    COMP(R0, R1);
    IF LE F13 = F13 - F6;
    R1 = -3;
    COMP(R0, R1);
    IF LE F12 = F12 - F6;
_fs_cvd:
    // the four oscillators, a hair apart as on the original
    R1 = 0x3daaaaab;
    F0 = F12 * F1;
    R2 = 0;
    CALL _fs_setosc;
    R1 = 0x3daaaaab;
    F0 = F13 * F1;
    R1 = 0x3a1d4952;
    F0 = F0 + F1;
    R2 = 1;
    CALL _fs_setosc;
    R1 = 0x3daaaaab;
    F0 = F14 * F1;
    R1 = 0xba03126f;
    F0 = F0 + F1;
    R2 = 2;
    CALL _fs_setosc;
    R1 = 0x3daaaaab;
    F0 = F15 * F1;
    R1 = 0x39d1b717;
    F0 = F0 + F1;
    R2 = 3;
    CALL _fs_setosc;
    R0 = 0x3ea3d70a;
    DM(27, I3) = R0;
    JUMP _fs_r_chord;

// 3 UNISON: WAVE 3Saw..6Saw, 3Squ..6Squ, 3Tri..6Tri, 3Sin..6Sin; EDIT1 the detune; EDIT2 oscillator 1's pitch
_fs_s_unison:
    R0 = DM(32, I3);
    R1 = 15;
    R0 = MIN(R0, R1);
    R1 = LSHIFT R0 BY -2;
    DM(32, I3) = R1;
    R2 = 3;
    R3 = R0 AND R2;
    R3 = R3 + R2;
    DM(34, I3) = R3;
    R6 = 0x3eceec1e;
    R5 = 0x3eb33333;
    R1 = 4;
    COMP(R3, R1);
    IF EQ R6 = PASS R5;
    R5 = 0x3ea04807;
    R1 = 5;
    COMP(R3, R1);
    IF EQ R6 = PASS R5;
    R5 = 0x3e9250f2;
    R1 = 6;
    COMP(R3, R1);
    IF EQ R6 = PASS R5;
    DM(27, I3) = R6;
    // the detune: 4 .. 50 cents, never quite 0
    R0 = DM(25, I3);
    R1 = 0x3d1d036a;
    F0 = F0 * F1;
    R1 = 0x3b5a740e;
    F12 = F0 + F1;
    R0 = DM(26, I3);
    CALL _fs_bip;
    R2 = 0;
    CALL _fs_setosc;
    F0 = PASS F12;
    R2 = 1;
    CALL _fs_setosc;
    F0 = -F12;
    R2 = 2;
    CALL _fs_setosc;
    R1 = 0x3f19999a;
    F0 = F12 * F1;
    R2 = 3;
    CALL _fs_setosc;
    R1 = 0xbf19999a;
    F0 = F12 * F1;
    R2 = 4;
    CALL _fs_setosc;
    R1 = 0x3e99999a;
    F0 = F12 * F1;
    R2 = 5;
    CALL _fs_setosc;
    JUMP _fs_r_unison;

// 9 ADDITIVE: WAVE Saw/Squ/Tri/Sin; EDIT1 oscillator 2's harmonic, EDIT2 oscillator 3's (0.25 .. 32)
_fs_s_add:
    R0 = DM(32, I3);
    R1 = 3;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    R0 = 3;
    DM(34, I3) = R0;
    R0 = 0x3ed70a3d;
    DM(27, I3) = R0;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(25, I3);
    R1 = 0x40e00000;
    F0 = F0 * F1;
    R1 = 0xc0000000;
    F0 = F0 + F1;
    R2 = 1;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    R1 = 0x3d61c387;
    F0 = F0 * F1;
    R1 = 0xc0000000;
    F0 = F0 + F1;
    R2 = 2;
    CALL _fs_setosc;
    JUMP _fs_r_add;

// 5 OSC SYNC: WAVE Saw/Pulse/Tri/Sin of the slave; EDIT1 its shape (as WAVE FORM); EDIT2 its pitch 0 .. +4 octaves
_fs_s_sync:
    R0 = DM(32, I3);
    R1 = 3;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    CALL _fs_wfprm;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    R1 = 0x3d010204;
    F0 = F0 * F1;
    F12 = PASS F0;
    R2 = 1;
    CALL _fs_setosc;
    F0 = PASS F12;
    CALL _dv_exp2;
    DM(40, I3) = R0;
    JUMP _fs_r_sync;

// 6 VPM: WAVE the carrier Saw/Squ/Tri/Sin; EDIT1 the depth; EDIT2 the sine modulator's harmonic 0.25 .. 32
_fs_s_vpm:
    R0 = DM(32, I3);
    R1 = 3;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    R0 = DM(25, I3);
    R1 = 0x3f4ccccd;
    F0 = F0 * F1;
    DM(27, I3) = R0;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    R1 = 0x3d61c387;
    F0 = F0 * F1;
    R1 = 0xc0000000;
    F0 = F0 + F1;
    R2 = 1;
    CALL _fs_setosc;
    JUMP _fs_r_vpm;

// 7 WS: WAVE Type1 (sine shaper) / Type2 (fold); EDIT1 the depth; EDIT2 oscillator 2's pitch (silent at 0)
_fs_s_ws:
    R0 = DM(32, I3);
    R1 = 1;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    R0 = DM(25, I3);
    R1 = 0x40e00000;
    F0 = F0 * F1;
    F0 = F0 + F11;
    R1 = 0x3e800000;
    F0 = F0 * F1;
    DM(28, I3) = R0;                      // drive / 4
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    CALL _fs_bip;
    R2 = 1;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    R1 = 0x42800000;
    R2 = R11;
    COMP(F0, F1);
    IF EQ R2 = PASS R7;
    DM(27, I3) = R2;
    R3 = 0x3f000000;
    COMP(F0, F1);
    IF EQ R3 = PASS R11;
    DM(29, I3) = R3;
    JUMP _fs_r_ws;

// 10 FORMANT: EDIT1 the distance of the two formants; EDIT2 their shift (+-2 octaves around 650 Hz)
_fs_s_formant:
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(26, I3);
    CALL _fs_bip;
    CALL _dv_exp2;
    R1 = 0x3c5dddde;
    F0 = F0 * F1;
    R1 = DM(12, I3);
    F0 = F0 * F1;
    DM(27, I3) = R0;                      // formant 1 / fundamental
    R1 = DM(25, I3);
    R2 = 0x402ccccd;
    F1 = F1 * F2;
    R2 = 0x3fa66666;
    F1 = F1 + F2;
    F0 = F0 * F1;
    DM(28, I3) = R0;                      // formant 2 / fundamental
    JUMP _fs_r_formant;

// 11 COMB: WAVE Saw/Squ/Tri/Sin/Noise; EDIT1 the feedback; EDIT2 the comb's pitch 0 .. +4 octaves
_fs_s_comb:
    R0 = DM(32, I3);
    R1 = 4;
    R0 = MIN(R0, R1);
    DM(32, I3) = R0;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    CALL _fs_combprm;
    JUMP _fs_r_comb;

// 12 NOISE: EDIT1 the rate (higher holds each noise value longer); EDIT2 the colour, LPF (-63) .. HPF (+63),
// two resonant filters at the note's pitch
_fs_s_noise:
    R0 = DM(25, I3);
    R1 = 0xc1200000;
    F0 = F0 * F1;
    CALL _dv_exp2;
    DM(27, I3) = R0;
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    R0 = DM(6, I3);
    R1 = 0x40c90fdb;
    F0 = F0 * F1;
    F0 = MIN(F0, F11);
    DM(28, I3) = R0;
    R0 = DM(26, I3);
    R1 = 0x42800000;
    F0 = F0 - F1;
    R1 = 0x3c020821;
    F0 = F0 * F1;
    R1 = 0x3f000000;
    F0 = F0 + F1;
    F0 = MAX(F0, F7);
    F0 = MIN(F0, F11);
    DM(29, I3) = R0;
    JUMP _fs_r_noise;

// 13 PCM+COMB: WAVE the pool entry; EDIT1 the feedback; EDIT2 the comb's pitch 0 .. +4 octaves (as COMB)
_fs_s_pcmcomb:
    F0 = PASS F7;
    R2 = 0;
    CALL _fs_setosc;
    CALL _fs_combprm;
    CALL _fs_pcmread;
    JUMP _fs_r_pcmcomb;

// 15 PCM+WS: WAVE the pool entry; EDIT1 the shaping depth; EDIT2 the character, Type1 (0) .. Type2 (127) of WS
_fs_s_pcmws:
    R0 = DM(25, I3);
    R1 = 0x40e00000;
    F0 = F0 * F1;
    F0 = F0 + F11;
    R1 = 0x3e800000;
    F0 = F0 * F1;
    DM(28, I3) = R0;                      // drive / 4
    R0 = DM(26, I3);
    R1 = 0x3c010204;
    F0 = F0 * F1;
    F0 = MIN(F0, F11);
    DM(29, I3) = R0;                      // the character 0 .. 1
    CALL _fs_pcmread;
    JUMP _fs_r_pcmws;

// _fs_pcmread: the pool entry's block into the PCM block (state byte FS_PCM_BUF), looped over the whole sample, MIDI note 60
// at the sample's own speed (the glide included); silence without an entry. Leaves I5 on the PCM block.
// Clobbers R0-R6, R8, R10, R12-R15, I1, I2, I4, I12, M4; keeps I0, I3, F7, F9, F11.
_fs_pcmread:
    R0 = DM(50, I3);
    R0 = PASS R0;
    IF EQ JUMP _fs_pcm_silent;
    R0 = DM(35, I3);
    R1 = 0x40a00000;
    F0 = F0 - F1;
    R1 = 0x41000000;
    F0 = MIN(F0, F1);
    R1 = 0xc1000000;
    F0 = MAX(F0, F1);
    CALL _dv_exp2;
    R1 = DM(53, I3);
    F1 = FLOAT R1;
    F0 = F0 * F1;
    R1 = 0x3faec33e;
    F0 = F0 * F1;
    R1 = 0x4a800000;
    F0 = MIN(F0, F1);
    F0 = MAX(F0, F11);
    R0 = FIX F0;
    DM(48, I3) = R0;
    R0 = DM(49, I3);
    R1 = 2;
    R0 = R0 OR R1;
    DM(49, I3) = R0;                      // the loop option, set again for every block
    R0 = DM(54, I3);
    FS_POOL_PTRS;
    NOP;
    NOP;
    NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I2, I1, R0, R1, _fs_pcm_denied, _fs_pcm_fault);
    DK_SAMPLE_POOL_CHECK_EPOCH(I2, I3, 50, R0, R1, _fs_pcm_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R4 = DM(51, I3);                      // the plane (a stereo entry plays its left plane)
    R0 = I3;
    R1 = FS_PCM_BUF;
    R8 = R0 + R1;
    R1 = FS_PCM_CURSOR;
    R12 = R0 + R1;
    MODIFY(I7, -1) (NW);                  // one word for DK_CALL's second store
    DK_CALL(_dk_sample_pcm16_linear, _fs_pcm_after);
    MODIFY(I7, 1) (NW);
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _fs_pcm_rfault, _fs_pcm_released);
_fs_pcm_rfault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I2, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_fs_pcm_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    JUMP _fs_pcm_ptr;
_fs_pcm_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I2, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_fs_pcm_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
_fs_pcm_silent:
    R0 = I3;
    R1 = FS_PCM_BUF;
    R0 = R0 + R1;
    I4 = R0;
    R0 = 0;
    NOP;
    NOP;
    LCNTR = DK_BLOCK, DO _fs_pcm_z UNTIL LCE;
_fs_pcm_z: DM(I4, M6) = R0;
_fs_pcm_ptr:
    R0 = I3;
    R1 = FS_PCM_BUF;
    R0 = R0 + R1;
    I5 = R0;
    NOP;
    NOP;
    NOP;
    RTS;

// ==== the block loops, one per type ====
_fs_r_wform:
    LCNTR = DK_BLOCK, DO _fs_l_wform UNTIL LCE;
        CALL _fs_b_wform;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_wform: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_dual:
    LCNTR = DK_BLOCK, DO _fs_l_dual UNTIL LCE;
        CALL _fs_b_dual;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_dual: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_chord:
    LCNTR = DK_BLOCK, DO _fs_l_chord UNTIL LCE;
        CALL _fs_b_chord;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_chord: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_unison:
    LCNTR = DK_BLOCK, DO _fs_l_unison UNTIL LCE;
        CALL _fs_b_unison;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_unison: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_ring:
    LCNTR = DK_BLOCK, DO _fs_l_ring UNTIL LCE;
        CALL _fs_b_ring;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_ring: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_sync:
    LCNTR = DK_BLOCK, DO _fs_l_sync UNTIL LCE;
        CALL _fs_b_sync;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_sync: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_vpm:
    LCNTR = DK_BLOCK, DO _fs_l_vpm UNTIL LCE;
        CALL _fs_b_vpm;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_vpm: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_ws:
    LCNTR = DK_BLOCK, DO _fs_l_ws UNTIL LCE;
        CALL _fs_b_ws;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_ws: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_cross:
    LCNTR = DK_BLOCK, DO _fs_l_cross UNTIL LCE;
        CALL _fs_b_cross;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_cross: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_add:
    LCNTR = DK_BLOCK, DO _fs_l_add UNTIL LCE;
        CALL _fs_b_add;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_add: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_formant:
    LCNTR = DK_BLOCK, DO _fs_l_formant UNTIL LCE;
        CALL _fs_b_formant;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_formant: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_comb:
    LCNTR = DK_BLOCK, DO _fs_l_comb UNTIL LCE;
        CALL _fs_b_comb;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_comb: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_noise:
    LCNTR = DK_BLOCK, DO _fs_l_noise UNTIL LCE;
        CALL _fs_b_noise;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_noise: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_pcmcomb:
    LCNTR = DK_BLOCK, DO _fs_l_pcmcomb UNTIL LCE;
        CALL _fs_b_pcmcomb;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_pcmcomb: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_audioin:
    LCNTR = DK_BLOCK, DO _fs_l_audioin UNTIL LCE;
        CALL _fs_b_audioin;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_audioin: DM(I0, M6) = R4;
    JUMP _fs_store;
_fs_r_pcmws:
    LCNTR = DK_BLOCK, DO _fs_l_pcmws UNTIL LCE;
        CALL _fs_b_pcmws;
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_pcmws: DM(I0, M6) = R4;
    JUMP _fs_store;

_fs_store:
    R0 = DK_OK;
    JUMP (M13, I13);

// ==== bodies: one sample in F4 ====

_fs_b_wform:
    R8 = DM(32, I3);
    R1 = I3;
    I4 = R1;
    CALL _fs_oscwf;
    F15 = PASS F2;
    R8 = DM(32, I3);
    R1 = I3;
    R2 = 4;
    R1 = R1 + R2;
    I4 = R1;
    CALL _fs_oscwf;
    R1 = DM(27, I3);
    F2 = F2 * F1;
    F4 = F15 + F2;
    R1 = 0x3f19999a;
    F4 = F4 * F1;
    RTS;

_fs_b_dual:
    CALL _fs_pair;
    F2 = F2 - F15;
    R1 = DM(27, I3);
    F2 = F2 * F1;
    F4 = F15 + F2;
    RTS;

_fs_b_ring:
    CALL _fs_pair;
    F2 = F2 * F15;
    F2 = F2 - F15;
    R1 = DM(27, I3);
    F2 = F2 * F1;
    F4 = F15 + F2;
    RTS;

// oscillator 1 (wave 1) into F15, oscillator 2 (wave 2) into F2
_fs_pair:
    R8 = DM(32, I3);
    R1 = I3;
    I4 = R1;
    CALL _fs_osc;
    F15 = PASS F2;
    R8 = DM(33, I3);
    R1 = I3;
    R2 = 4;
    R1 = R1 + R2;
    I4 = R1;
    CALL _fs_osc;
    RTS;

_fs_b_cross:
    R8 = DM(33, I3);
    R1 = I3;
    R2 = 4;
    R1 = R1 + R2;
    I4 = R1;
    CALL _fs_osc;
    F15 = PASS F2;                        // the modulator
    R0 = DM(0, I3);
    R12 = DM(6, I3);
    R10 = DM(12, I3);
    R8 = DM(32, I3);
    CALL _fs_w;
    F4 = PASS F2;
    R1 = DM(27, I3);
    F1 = F1 * F15;
    F1 = F1 + F11;
    F1 = F1 * F12;                        // the carrier's increment, moved by the modulator
    R2 = 0x3ee66666;
    F1 = MIN(F1, F2);
    F2 = -F2;
    F1 = MAX(F1, F2);
    R0 = DM(0, I3);
    F0 = F0 + F1;
    CALL _fs_frac;
    DM(0, I3) = R0;
    RTS;

// CHORD, UNISON, ADDITIVE: the sum of DM(34) oscillators of wave DM(32), times DM(27)
_fs_b_chord:
_fs_b_unison:
_fs_b_add:
    F15 = PASS F7;
    R14 = I3;
    R13 = DM(34, I3);
_fs_sum_lp:
    I4 = R14;
    R8 = DM(32, I3);
    CALL _fs_osc;
    F15 = F15 + F2;
    R1 = 4;
    R14 = R14 + R1;
    R1 = 1;
    R13 = R13 - R1;
    IF NE JUMP _fs_sum_lp;
    R1 = DM(27, I3);
    F4 = F15 * F1;
    RTS;

_fs_b_sync:
    R0 = DM(1, I3);
    R12 = DM(7, I3);
    R10 = DM(13, I3);
    R8 = DM(32, I3);
    CALL _fs_wf;
    F4 = PASS F2;
    R0 = DM(0, I3);
    R1 = DM(6, I3);
    F0 = F0 + F1;
    F1 = F0 - F11;
    IF GE JUMP _fs_sync_reset;
    DM(0, I3) = R0;
    R0 = DM(1, I3);
    F0 = F0 + F12;
    F1 = F0 - F11;
    IF GE F0 = PASS F1;
    DM(1, I3) = R0;
    RTS;
_fs_sync_reset:
    DM(0, I3) = R1;                       // the master wrapped: restart the slave where it would be
    R2 = DM(40, I3);
    F0 = F1 * F2;
    CALL _fs_frac;
    DM(1, I3) = R0;
    RTS;

_fs_b_vpm:
    R8 = 3;
    R1 = I3;
    R2 = 4;
    R1 = R1 + R2;
    I4 = R1;
    CALL _fs_osc;
    R1 = DM(27, I3);
    F15 = F2 * F1;
    R0 = DM(0, I3);
    F0 = F0 + F15;
    CALL _fs_frac;
    R12 = DM(6, I3);
    R10 = DM(12, I3);
    R8 = DM(32, I3);
    CALL _fs_w;
    F4 = PASS F2;
    R1 = I3;
    I4 = R1;
    JUMP _fs_osc_adv;

_fs_b_ws:
    R8 = 3;
    R1 = I3;
    I4 = R1;
    CALL _fs_osc;
    F15 = PASS F2;
    R8 = 3;
    R1 = I3;
    R2 = 4;
    R1 = R1 + R2;
    I4 = R1;
    CALL _fs_osc;
    R1 = DM(27, I3);
    F2 = F2 * F1;
    F15 = F15 + F2;
    R1 = DM(29, I3);
    F15 = F15 * F1;
    R1 = DM(28, I3);
    F0 = F15 * F1;
    R8 = DM(32, I3);
    R1 = 0;
    COMP(R8, R1);
    IF NE JUMP _fs_ws2;
    CALL _fs_frac;
    CALL _fs_sin;                         // Type1: sin(pi drive x / 2)
    F4 = PASS F2;
    RTS;
_fs_ws2:
    R1 = 0x3e800000;
    F0 = F0 + F1;
    CALL _fs_frac;
    CALL _fs_w_tri;                       // Type2: a triangle fold of drive x
    F4 = PASS F2;
    RTS;

_fs_b_formant:
    R13 = DM(0, I3);
    R1 = DM(27, I3);
    F0 = F13 * F1;
    CALL _fs_frac;
    CALL _fs_sin;
    F15 = PASS F2;
    R1 = DM(28, I3);
    F0 = F13 * F1;
    CALL _fs_frac;
    CALL _fs_sin;
    R1 = 0x3f19999a;
    F2 = F2 * F1;
    F15 = F15 + F2;
    F1 = F11 - F13;
    F1 = F1 * F1;                         // the window, falling to 0 at each period's end
    F4 = F15 * F1;
    R1 = 0x3fb33333;
    F4 = F4 * F1;
    R1 = I3;
    I4 = R1;
    R12 = DM(6, I3);
    JUMP _fs_osc_adv;

_fs_b_comb:
    R8 = DM(32, I3);
    R1 = I3;
    I4 = R1;
    CALL _fs_osc;
    F15 = PASS F2;
    JUMP _fs_comb;

_fs_b_noise:
    R0 = DM(21, I3);
    R1 = DM(27, I3);
    F0 = F0 + F1;
    F1 = F0 - F11;
    IF LT JUMP _fs_nz_keep;
    DM(21, I3) = R1;
    R8 = 4;
    CALL _fs_w;
    DM(20, I3) = R2;
    JUMP _fs_nz_go;
_fs_nz_keep:
    DM(21, I3) = R0;
_fs_nz_go:
    R15 = DM(20, I3);
    R13 = DM(18, I3);
    R14 = DM(19, I3);
    R1 = DM(28, I3);
    F2 = F1 * F14;
    F13 = F13 + F2;                       // low-pass
    R3 = 0x3df5c28f;
    F2 = F3 * F14;
    F0 = F15 - F13;
    F0 = F0 - F2;                         // high-pass
    F2 = F1 * F0;
    F14 = F14 + F2;                       // band-pass
    R2 = 0x41000000;
    F13 = MIN(F13, F2);
    F14 = MIN(F14, F2);
    F2 = -F2;
    F13 = MAX(F13, F2);
    F14 = MAX(F14, F2);
    DM(18, I3) = R13;
    DM(19, I3) = R14;
    R1 = DM(29, I3);
    F0 = F0 - F13;
    F0 = F0 * F1;
    F4 = F13 + F0;
    R1 = 0x3eb33333;
    F4 = F4 * F1;
    RTS;

_fs_b_pcmcomb:
    R15 = DM(I5, M6);
    JUMP _fs_comb;

_fs_b_pcmws:
    R15 = DM(I5, M6);
    R1 = DM(28, I3);
    F14 = F15 * F1;
    F0 = PASS F14;
    CALL _fs_frac;
    CALL _fs_sin;                         // Type1: sin(pi drive x / 2)
    F13 = PASS F2;
    R1 = 0x3e800000;
    F0 = F14 + F1;
    CALL _fs_frac;
    CALL _fs_w_tri;                       // Type2: a triangle fold of drive x
    F2 = F2 - F13;
    R1 = DM(29, I3);
    F2 = F2 * F1;
    F4 = F13 + F2;
    RTS;

_fs_b_audioin:
    F4 = PASS F7;
    RTS;

// ==== helpers ====

// _fs_combprm: the comb's feedback (DM 27), delay in samples (DM 28) and output gain (DM 29) from EDIT1, EDIT2 and
// oscillator 0's period. Clobbers R0-R3.
_fs_combprm:
    R0 = DM(25, I3);
    R1 = 0x3f7ae148;
    F0 = F0 * F1;
    DM(27, I3) = R0;
    R1 = 0x3f866666;
    F1 = F1 - F0;
    DM(29, I3) = R1;
    R0 = DM(26, I3);
    R1 = 0xbd010204;
    F0 = F0 * F1;
    CALL _dv_exp2;
    R1 = DM(12, I3);
    F0 = F0 * F1;
    R1 = 0x40000000;
    F0 = MAX(F0, F1);
    R1 = 0x457fa000;
    F0 = MIN(F0, F1);
    DM(28, I3) = R0;
    RTS;

// _fs_comb: F4 = the comb of F15 (y = x + fb y[n - D], D interpolated), its output gain and a soft clip.
// Clobbers F0-F6, R13, I4.
_fs_comb:
    R13 = DM(22, I3);
    R1 = DM(28, I3);
    F2 = FLOAT R13;
    F2 = F2 - F1;
    R3 = 0x45800000;
    F3 = F2 + F3;
    COMP(F2, F7);
    IF LT F2 = PASS F3;
    R4 = TRUNC F2;
    F5 = FLOAT R4;
    F5 = F2 - F5;                         // the fraction
    R3 = 4095;
    R4 = R4 AND R3;
    R6 = I3;
    R1 = 256;
    R6 = R6 + R1;                         // the line, a byte address
    R1 = LSHIFT R4 BY 2;
    R1 = R6 + R1;
    I4 = R1;
    R1 = 1;
    R4 = R4 + R1;
    R4 = R4 AND R3;
    R2 = DM(0, I4);
    R1 = LSHIFT R4 BY 2;
    R1 = R6 + R1;
    I4 = R1;
    NOP;
    R0 = DM(0, I4);
    F0 = F0 - F2;
    F0 = F0 * F5;
    F2 = F2 + F0;
    R1 = DM(27, I3);
    F2 = F2 * F1;
    F4 = F15 + F2;
    R1 = 0x40800000;
    F4 = MIN(F4, F1);
    F1 = -F1;
    F4 = MAX(F4, F1);
    R1 = LSHIFT R13 BY 2;
    R1 = R6 + R1;
    I4 = R1;
    R1 = 1;
    R13 = R13 + R1;
    R13 = R13 AND R3;
    DM(0, I4) = R4;
    DM(22, I3) = R13;
    R1 = DM(29, I3);
    F4 = F4 * F1;
    R1 = 0x40400000;
    F4 = MIN(F4, F1);
    F1 = -F1;
    F4 = MAX(F4, F1);
    F0 = F4 * F4;
    R1 = 0x41d80000;
    F2 = F0 + F1;
    R3 = 0x41100000;
    F3 = F0 * F3;
    F3 = F3 + F1;
    F4 = F4 * F2;
    R5 = 0x40000000;
    DK_RECIP(F2, F3, F5, F6);
    F4 = F4 * F2;
    RTS;

// _fs_wfprm: the WAVE FORM shape from EDIT1: pulse width 0.5 (1 - e) in DM 41, fold gain 1 + 2 e in DM 42. Clobbers R0-R2.
_fs_wfprm:
    R0 = DM(25, I3);
    R1 = 0x3f000000;
    F2 = F11 - F0;
    F2 = F2 * F1;
    DM(41, I3) = R2;
    F2 = F0 + F0;
    F2 = F2 + F11;
    DM(42, I3) = R2;
    RTS;

// _fs_setosc: oscillator R2 (0 .. 5) at F0 octaves above the base pitch: its increment and 1 / increment.
// Clobbers R0-R6, I4.
_fs_setosc:
    R6 = R2;
    R1 = DM(35, I3);
    F4 = F0 + F1;
    R1 = 0x41333333;                        // the increment stays below 0.41
    F4 = MIN(F4, F1);
    R1 = 0xc0800000;
    F4 = MAX(F4, F1);
    F0 = PASS F4;
    CALL _dv_exp2;
    R1 = 0x39329a62;
    F5 = F0 * F1;
    F0 = -F4;
    CALL _dv_exp2;
    R1 = 0x45b777e3;
    F0 = F0 * F1;
    R1 = LSHIFT R6 BY 2;
    R3 = I3;
    R1 = R1 + R3;
    I4 = R1;
    NOP;
    DM(6, I4) = R5;
    DM(12, I4) = R0;
    RTS;

// _fs_bip: F0 = a raw bipolar pitch (0 .. 127, 64 = 0) in octaves: +-47 is +-1, +-63 is +-2. Clobbers F0-F3.
_fs_bip:
    R1 = 0x42800000;
    F0 = F0 - F1;
    R1 = 0x427c0000;
    F0 = MIN(F0, F1);
    F1 = -F1;
    F0 = MAX(F0, F1);
    F2 = ABS F0;
    R1 = 0x423c0000;
    F3 = F2 - F1;
    IF GT JUMP _fs_bip_hi;
    R1 = 0x3cae4c41;
    F0 = F0 * F1;
    RTS;
_fs_bip_hi:
    R1 = 0x3d800000;
    F3 = F3 * F1;
    F3 = F3 + F11;
    F2 = -F3;
    COMP(F0, F7);
    IF LT F3 = PASS F2;
    F0 = PASS F3;
    RTS;

// _fs_frac: F0 = F0 - floor(F0). Clobbers F1.
_fs_frac:
    R1 = TRUNC F0;
    F1 = FLOAT R1;
    F0 = F0 - F1;
    F1 = F0 + F11;
    COMP(F0, F7);
    IF LT F0 = PASS F1;
    RTS;

// _fs_osc: oscillator I4 (its phase word; increment +6, inverse +12) of wave R8: F2 = the sample, then the phase moves on.
// _fs_oscwf: the same with the WAVE FORM shapes. _fs_osc_adv: only the move (F12 = the increment). Clobbers F0-F3, F5, F6,
// F10, F12 (and F13, F14 for _fs_oscwf).
_fs_osc:
    R0 = DM(0, I4);
    R12 = DM(6, I4);
    R10 = DM(12, I4);
    CALL _fs_w;
_fs_osc_adv:
    R0 = DM(0, I4);
    F0 = F0 + F12;
    F1 = F0 - F11;
    IF GE F0 = PASS F1;
    DM(0, I4) = R0;
    RTS;
_fs_oscwf:
    R0 = DM(0, I4);
    R12 = DM(6, I4);
    R10 = DM(12, I4);
    CALL _fs_wf;
    JUMP _fs_osc_adv;

// _fs_w: F2 = wave R8 (0 saw, 1 square, 2 triangle, 3 sine, 4 noise) at phase F0 (0 .. 1); F12 the increment, F10 its
// inverse for the band-limited edges. Clobbers F0-F3, F5, F6.
_fs_w:
    R1 = 1;
    COMP(R8, R1);
    IF EQ JUMP _fs_w_sq;
    IF LT JUMP _fs_w_saw;
    R1 = 3;
    COMP(R8, R1);
    IF LT JUMP _fs_w_tri;
    IF EQ JUMP _fs_sin;
    R2 = DM(_fs_rng);                     // noise: xorshift32, -1 .. 1
    R1 = LSHIFT R2 BY 13;
    R2 = R2 XOR R1;
    R3 = -17;
    R1 = LSHIFT R2 BY R3;
    R2 = R2 XOR R1;
    R1 = LSHIFT R2 BY 5;
    R2 = R2 XOR R1;
    DM(_fs_rng) = R2;
    R3 = -31;
    F2 = FLOAT R2 BY R3;
    RTS;
_fs_w_saw:
    CALL _fs_blep;
    F1 = F0 + F0;
    F1 = F1 - F11;
    F2 = F1 - F2;
    RTS;
_fs_w_tri:
    F1 = F11 - F0;
    F2 = MIN(F0, F1);
    F2 = F2 + F2;
    F2 = F2 + F2;
    F2 = F2 - F11;
    RTS;
_fs_w_sq:
    CALL _fs_blep;
    F5 = PASS F2;
    F6 = PASS F0;
    R1 = 0x3f000000;
    F0 = F0 + F1;
    F2 = F0 - F11;
    IF GE F0 = PASS F2;
    CALL _fs_blep;
    F5 = F5 - F2;
    F2 = PASS F11;
    R1 = 0x3f000000;
    COMP(F6, F1);
    IF GE F2 = -F11;
    F2 = F2 + F5;
    RTS;

// _fs_wf: F2 = the WAVE FORM wave R8 (0 saw .. square, 1 pulse 50 % .. 0 %, 2 triangle and 3 sine folded up) at phase F0,
// shaped by EDIT1 (DM 25, 41, 42). Clobbers F0-F3, F5, F6, F13, F14.
_fs_wf:
    R1 = 1;
    COMP(R8, R1);
    IF EQ JUMP _fs_wf_pulse;
    IF LT JUMP _fs_wf_saw;
    R1 = 2;
    COMP(R8, R1);
    IF EQ JUMP _fs_wf_tri;
    CALL _fs_sin;
    JUMP _fs_wf_fold;
_fs_wf_tri:
    CALL _fs_w_tri;
_fs_wf_fold:
    R1 = DM(42, I3);
    F2 = F2 * F1;                         // |x| <= 3: one reflection at +-1 is enough
    F1 = F11 + F11;
    F3 = F1 - F2;
    COMP(F2, F11);
    IF GT F2 = PASS F3;
    F3 = -F1;
    F3 = F3 - F2;
    F1 = -F11;
    COMP(F2, F1);
    IF LT F2 = PASS F3;
    RTS;
_fs_wf_saw:
    F13 = PASS F0;                        // saw - e x the saw half a cycle on: e = 1 is a square
    CALL _fs_w_saw;
    F14 = PASS F2;
    R1 = 0x3f000000;
    F0 = F13 + F1;
    F1 = F0 - F11;
    IF GE F0 = PASS F1;
    CALL _fs_w_saw;
    R1 = DM(25, I3);
    F2 = F2 * F1;
    F2 = F14 - F2;
    RTS;
_fs_wf_pulse:
    F13 = PASS F0;
    CALL _fs_blep;
    F14 = PASS F2;
    R1 = DM(41, I3);                      // the width
    F6 = PASS F1;
    F0 = F13 - F1;
    F0 = F0 + F11;
    F2 = F0 - F11;
    IF GE F0 = PASS F2;
    CALL _fs_blep;
    F14 = F14 - F2;
    F2 = PASS F11;
    COMP(F13, F6);
    IF GE F2 = -F11;
    F2 = F2 + F14;
    F1 = F6 + F6;
    F1 = F1 - F11;
    F2 = F2 - F1;                         // without its mean, so a width of 0 is silence
    RTS;

// polyBLEP residual of a unit step at phase 0: F0 = phase (0 .. 1), F12 = increment, F10 = 1 / increment, F11 = 1.0, F7 = 0.0.
// Result in F2: -(x - 1)^2 just after the edge (x = phase / increment), (x + 1)^2 just before it (x = (phase - 1) / increment), else 0.
// Clobbers F1, F2, F3.
_fs_blep:
    COMP(F0, F12);
    IF LT JUMP _fs_blep_after;
    F1 = F11 - F12;
    COMP(F0, F1);
    IF GT JUMP _fs_blep_before;
    F2 = PASS F7;                         // away from the edge: nothing
    RTS;
_fs_blep_after:
    F1 = F0 * F10;
    F1 = F1 - F11;
    F2 = F1 * F1;
    F2 = -F2;
    RTS;
_fs_blep_before:
    F1 = F0 - F11;
    F1 = F1 * F10;
    F1 = F1 + F11;
    F2 = F1 * F1;
    RTS;

// F2 = sin(2 pi F0) for F0 in 0 .. 1. sin(2 pi p) is -sin(2 pi (p - 0.5)); the argument is folded into [-0.25, 0.25] (2 clip(x, 0.25) - x)
// and a degree-9 odd Taylor polynomial gives |error| < 4e-6 (the SDK template's). Clobbers F0 to F3.
_fs_sin:
    R1 = 0x3f000000;
    F0 = F0 - F1;
    R3 = 0x3e800000;
    F1 = CLIP F0 BY F3;
    F2 = F1 + F1;
    F0 = F2 - F0;
    F1 = F0 * F0;
    R2 = 0x42283c1a;                      // a9
    F2 = F2 * F1;
    R3 = 0xc2996966;                      // a7
    F2 = F2 + F3;
    F2 = F2 * F1;
    R3 = 0x42a335e3;                      // a5
    F2 = F2 + F3;
    F2 = F2 * F1;
    R3 = 0xc2255de7;                      // a3
    F2 = F2 + F3;
    F2 = F2 * F1;
    R3 = 0x40c90fdb;                      // a1
    F2 = F2 + F3;
    F2 = F2 * F0;
    F2 = -F2;
    RTS;

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
// The adapter has cleared the first FS_STATE_CLEAR bytes. GLIDE: the new note starts at the last note's pitch, as an offset
// that falls away (none on the voice's first note or with GLIDE at 0).
_freesynth_note_on:
    I3 = R4;
    I2 = R8;
    I1 = R12;
    R1 = I3;
    R2 = FS_STATE_CLEAR;
    R1 = R1 + R2;
    I4 = R1;
    R0 = DM(4, I1);
    R5 = DM(DK_IN_W_PITCH, I2);
    F5 = FLOAT R5;
    R2 = DM(1, I4);
    R3 = DM(0, I4);
    F3 = F3 - F5;
    R1 = 0;
    COMP(R2, R1);
    IF EQ R3 = PASS R1;
    R1 = 0;
    COMP(R0, R1);
    IF EQ R3 = PASS R1;
    DM(23, I3) = R3;
    // spread start phases, so stacked oscillators do not all start on the same edge; the first noise value at once
    R0 = 0x3e9eb852;
    DM(1, I3) = R0;
    R0 = 0x3f11eb85;
    DM(2, I3) = R0;
    R0 = 0x3e051eb8;
    DM(3, I3) = R0;
    R0 = 0x3f4a3d71;
    DM(4, I3) = R0;
    R0 = 0x3ee66666;
    DM(5, I3) = R0;
    R0 = 0x3f800000;
    DM(21, I3) = R0;
    // the pool entry of PCM+COMB and PCM+WS: WAVE 0 .. 15, the nearest published one at or below it, else above. Done for
    // every type, so a TYPE turned to a PCM type during the note plays at once. Token 0 (cleared) is no entry.
    R0 = DM(1, I1);
    R1 = 0;
    R0 = MAX(R0, R1);
    R0 = LSHIFT R0 BY -8;
    R1 = 15;
    R5 = MIN(R0, R1);
    R6 = PASS R5;
_fs_n_below:
    R0 = PASS R6;
    FS_POOL_PTRS;
    NOP;
    NOP;
    NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I2);
    R0 = PASS R0;
    IF NE JUMP _fs_n_picked;
    R6 = R6 - 1;
    IF GE JUMP _fs_n_below;
    R6 = R5 + 1;
_fs_n_above:
    R1 = 16;
    COMP(R6, R1);
    IF GE JUMP _fs_n_return;
    R0 = PASS R6;
    FS_POOL_PTRS;
    NOP;
    NOP;
    NOP;
    R0 = DM(DK_SAMPLE_POOL_W_READY, I2);
    R0 = PASS R0;
    IF NE JUMP _fs_n_picked;
    R6 = R6 + 1;
    JUMP _fs_n_above;
_fs_n_picked:
    R0 = PASS R6;
    DM(54, I3) = R0;
    FS_POOL_PTRS;
    NOP;
    NOP;
    NOP;
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_CHECK_ADMISSION(I2, I1, R0, R1, _fs_n_denied, _fs_n_fault);
    DK_SAMPLE_POOL_LATCH_EPOCH(I2, I3, 50, R0, R1, _fs_n_denied);
    DK_SAMPLE_POOL_ACQUIRE(I1, R0);
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = DM(DK_SAMPLE_POOL_W_FRAMES, I2);
    R1 = DM(DK_SAMPLE_POOL_W_RATE, I2);
    R3 = DM(DK_SAMPLE_POOL_W_FMT, I2);
    R9 = DM(DK_SAMPLE_POOL_W_BASE_L, I2);
    DM(52, I3) = R0;
    DM(53, I3) = R1;
    DM(51, I3) = R9;
    DM(45, I3) = R0;                      // the cursor: [0, frames), index 0, fraction 0, done 0 (cleared)
    R4 = 0;
    R2 = 2;
    COMP(R0, R2);
    IF LT JUMP _fs_n_bad;                 // under two frames: no loop
    R2 = 1;                               // DK_SAMPLE_POOL_FMT_PCM16
    COMP(R3, R2);
    IF EQ JUMP _fs_n_release;
_fs_n_bad:
    DM(50, I3) = R4;                      // not playable: no entry
_fs_n_release:
    DK_SAMPLE_BANK_LOCK(R13);
    DK_SAMPLE_POOL_RELEASE(I1, R0, _fs_n_rfault, _fs_n_released);
_fs_n_rfault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I2, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_fs_n_released:
    DK_SAMPLE_BANK_UNLOCK(R13);
    JUMP _fs_n_return;
_fs_n_fault:
    DK_SAMPLE_POOL_FAIL_CLOSED(I2, I1, R0);
    DK_SAMPLE_POOL_POISON_COUNT(I1, R0);
_fs_n_denied:
    DK_SAMPLE_BANK_UNLOCK(R13);
    R0 = 0;
    DM(50, I3) = R0;
_fs_n_return:
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
// The pool table (<dk/sample/pool.h>): the runtime fills the records and moves the control words; the module only reads them.
.PKDATA _freesynth_sample_rec, 512;      // 16 dk_sample_pool_entry records of 8 words, one for each pool index
.PKDATA _freesynth_sample_ctl, 256;      // 16 control sets of 4 words: closed, count, fault, reserved
.VAR _fs_rng = 0x2545f491;                // the noise generator, shared by the voices (xorshift32, never 0)
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _freesynth_desc;
.VAR _freesynth_desc = DK_MAGIC;
.VAR _freesynth_desc1 = DK_MACHINE_V1;
.VAR _freesynth_desc2 = 6;
.VAR _freesynth_desc3 = DK_MAX_VOICES;
.VAR _freesynth_desc4 = FS_STATE_BYTES;
.VAR _freesynth_desc5 = FS_STATE_CLEAR;
.VAR _freesynth_desc6 = 6;
.VAR _freesynth_desc7 = 192;
