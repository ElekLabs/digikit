// alexdorfler/freesynth: a groovebox synth voice of the SDK contract (<dk/gen/machine.h>), one body for both devices.
//
// An oscillator section with twelve types and one EDIT control each, and a built-in modulation (destination x shape, speed, depth).
// The track's own FLTR, AMP and LFO pages run after it, as on a sample. Parameter words (src/freesynth.h):
//   0 WAVE   0 SAW+sub  1 PULSE  2 TRI  3 SINE  4 DUAL SAW  5 DUAL SQUARE  6 SYNC  7 RING  8 FM 1:1  9 FM 2:1  10 NOISE  11 UNISON SAW
//   1 EDIT   the type's timbre control (see src/freesynth.h)
//   2 MOD    destination * 5 + shape; destinations PITCH, EDIT, AMP; shapes SAW, SQUARE, TRIANGLE, S&H, EG
//   3 SPEED  0.05 .. 51 Hz (the EG: half-life 2.5 s .. 2.4 ms)
//   4 DEPTH  bipolar, 64 is none
// Saws and pulses are band-limited with a two-sample polyBLEP; SYNC, RING and FM are plain, as on the classic boxes.
// The modulation runs once per block (1,500 Hz).
//
// State per voice (16 words, all cleared at note-on; the phases restart with each note):
//   0 phase 1   1 phase 2   2 phase 3   3 LFO phase   4 S&H value   5 EG   6 noise filter   7 blocks since the note-on
//   8 increment   9 1 / increment   10 EDIT after modulation   11 gain   12 WAVE   13 DEPTH, then the modulation value   14 destination
//   15 shape
// Loop registers: F13 F14 F15 phases, F12 increment, F10 its inverse, F9 gain, F6 EDIT, F11 1.0, F7 0.0, F4 the sample;
// F0 to F3 are scratch for the helpers, F5 and F8 belong to each type.

#include "dk_machine.inc"

#define FS_STATE_BYTES 64

.SECTION/PM seg_pmco;
.GLOBAL _freesynth_render;
.GLOBAL _freesynth_note_on;
.EXTERN _dv_exp2;

_freesynth_render:
    I3 = R4;                              // the state
    I2 = R8;                              // the voice input
    I1 = R12;                             // the parameter words

    // ---- WAVE ----
    R0 = DM(0, I1);
    R1 = LSHIFT R0 BY -8;
    DM(12, I3) = R1;

    // ---- EDIT, 0 .. 1 ----
    R0 = DM(1, I1);
    F0 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F0 = F0 * F1;
    R1 = 0x3f800000;
    F0 = MIN(F0, F1);
    DM(10, I3) = R0;

    // ---- MOD: destination = trunc(index / 5), shape = index - 5 destination ----
    R0 = DM(2, I1);
    R4 = LSHIFT R0 BY -8;                 // index
    F1 = FLOAT R4;
    R2 = 0x3e4ccccd;                      // 0.2
    F1 = F1 * F2;
    R2 = 0x3c23d70a;                      // 0.01
    F1 = F1 + F2;
    R5 = TRUNC F1;                        // destination
    DM(14, I3) = R5;
    F2 = FLOAT R5;
    R3 = 0x40a00000;                      // 5.0
    F2 = F2 * F3;
    F1 = FLOAT R4;
    F1 = F1 - F2;
    R6 = TRUNC F1;                        // shape
    DM(15, I3) = R6;

    // ---- DEPTH: (word - 64 << 8) / (63 << 8), held in -1 .. 1 ----
    R0 = DM(4, I1);
    F0 = FLOAT R0;
    R1 = 0x46800000;                      // 16384.0
    F0 = F0 - F1;
    R1 = 0x38820821;                      // 1 / 16128
    F0 = F0 * F1;
    R1 = 0x3f800000;
    F0 = MIN(F0, F1);
    R1 = 0xbf800000;
    F0 = MAX(F0, F1);
    DM(13, I3) = R0;

    // ---- SPEED: f = 0.05 * 2^(10 speed) Hz ----
    R0 = DM(3, I1);
    F0 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F0 = F0 * F1;
    R1 = 0x41200000;                      // 10.0
    F0 = F0 * F1;
    CALL _dv_exp2;
    F4 = PASS F0;                         // 2^(10 speed)
    R7 = 0x3f800000;                      // 1.0

    // ---- LFO phase; a new S&H value at each wrap ----
    R1 = 0x380bcf65;                      // 0.05 / 1500: Hz to cycles per block
    F5 = F4 * F1;
    R0 = DM(3, I3);
    F6 = F0 + F5;
    F1 = F6 - F7;
    IF LT JUMP _fs_lfo_kept;
    F6 = PASS F1;
    R8 = DM(_fs_rng);
    R10 = -17;
    R11 = -31;
    R1 = LSHIFT R8 BY 13;
    R8 = R8 XOR R1;
    R1 = LSHIFT R8 BY R10;
    R8 = R8 XOR R1;
    R1 = LSHIFT R8 BY 5;
    R8 = R8 XOR R1;
    DM(_fs_rng) = R8;
    F1 = FLOAT R8 BY R11;                 // -1 .. 1
    DM(4, I3) = R1;
_fs_lfo_kept:
    DM(3, I3) = R6;

    // ---- EG: falls by 2^(-8 f / 1500) each block ----
    R1 = 0x398bcf65;                      // 0.4 / 1500
    F0 = F4 * F1;
    F0 = -F0;
    CALL _dv_exp2;
    R1 = DM(5, I3);
    F1 = F1 * F0;
    DM(5, I3) = R1;

    // ---- the shape's value m (F0), from the LFO phase in F6 ----
    R6 = DM(15, I3);
    R1 = 0;
    COMP(R6, R1);
    IF EQ JUMP _fs_m_saw;
    R1 = 1;
    COMP(R6, R1);
    IF EQ JUMP _fs_m_square;
    R1 = 2;
    COMP(R6, R1);
    IF EQ JUMP _fs_m_tri;
    R1 = 3;
    COMP(R6, R1);
    IF EQ JUMP _fs_m_sh;
    R0 = DM(5, I3);                       // EG, 1 .. 0
    JUMP _fs_m_done;
_fs_m_saw:
    F0 = F6 + F6;
    F0 = F7 - F0;                         // 1 - 2 phase
    JUMP _fs_m_done;
_fs_m_square:
    F0 = PASS F7;
    R1 = 0x3f000000;
    COMP(F6, F1);
    IF GE F0 = -F7;
    JUMP _fs_m_done;
_fs_m_tri:
    R1 = 0x3f000000;
    F0 = F6 - F1;
    F0 = ABS F0;
    F0 = F0 + F0;
    F0 = F0 + F0;
    F0 = F0 - F7;                         // 4 |phase - 0.5| - 1
    JUMP _fs_m_done;
_fs_m_sh:
    R0 = DM(4, I3);
_fs_m_done:
    R1 = DM(13, I3);
    F8 = F0 * F1;                         // m * depth

    // ---- the destination: pitch offset F9 (pitch word units), EDIT F10, gain F12 ----
    R5 = DM(14, I3);
    R9 = 0;
    R10 = DM(10, I3);
    F12 = PASS F7;
    R1 = 0;
    COMP(R5, R1);
    IF NE JUMP _fs_d_edit;
    R1 = 0x45c00000;                      // 24 semitones << 8
    F9 = F8 * F1;
    JUMP _fs_d_done;
_fs_d_edit:
    R1 = 1;
    COMP(R5, R1);
    IF NE JUMP _fs_d_amp;
    F10 = F10 + F8;
    R1 = 0;
    F10 = MAX(F10, F1);
    F10 = MIN(F10, F7);
    DM(10, I3) = R10;
    JUMP _fs_d_done;
_fs_d_amp:
    F12 = F7 + F8;
    R1 = 0;
    F12 = MAX(F12, F1);
    R1 = 0x40000000;                      // 2.0
    F12 = MIN(F12, F1);
_fs_d_done:

    // ---- pitch: increment and its inverse (the period in samples) ----
    R0 = DM(DK_IN_W_PITCH, I2);
    F0 = FLOAT R0;
    F0 = F0 + F9;
    R1 = 0x39aaaaab;                      // 1 / (256 * 12)
    F13 = F0 * F1;
    R1 = 0x41333333;                      // 11.2 octaves: the increment stays below 0.41
    F13 = MIN(F13, F1);
    R1 = 0;
    F13 = MAX(F13, F1);
    F0 = PASS F13;
    CALL _dv_exp2;
    R1 = 0x39329a62;                      // 440 * 2^(-69/12) / 48000
    F0 = F0 * F1;
    DM(8, I3) = R0;
    F0 = -F13;
    CALL _dv_exp2;
    R1 = 0x45b777e3;                      // 48000 / (440 * 2^(-69/12))
    F0 = F0 * F1;
    DM(9, I3) = R0;

    // ---- gain: velocity * 0.5 * the AMP modulation, brought up over two blocks after the note-on ----
    R0 = DM(DK_IN_W_VELOCITY, I2);
    F0 = FLOAT R0;
    R1 = 0x38010204;                      // 1 / 32512
    F0 = F0 * F1;
    R1 = 0x3f000000;
    F0 = F0 * F1;
    F0 = F0 * F12;
    R2 = DM(7, I3);
    F1 = FLOAT R2;
    R3 = 0x3f000000;
    F1 = F1 * F3;
    F1 = MIN(F1, F7);
    F0 = F0 * F1;
    DM(11, I3) = R0;
    R3 = R2 + 1;
    R1 = 8;
    COMP(R2, R1);
    IF GE R3 = PASS R2;
    DM(7, I3) = R3;

    // ---- the loop registers, then the type ----
    R12 = DM(8, I3);
    R10 = DM(9, I3);
    R6 = DM(10, I3);
    R9 = DM(11, I3);
    R11 = 0x3f800000;
    R7 = 0;
    R13 = DM(0, I3);
    R14 = DM(1, I3);
    R15 = DM(2, I3);
    // a type change mid-note hands over the other type's phases: bring all three into 0 .. 1
    R1 = TRUNC F13;
    F1 = FLOAT R1;
    F13 = F13 - F1;
    F1 = F13 + F11;
    COMP(F13, F7);
    IF LT F13 = PASS F1;
    R1 = TRUNC F14;
    F1 = FLOAT R1;
    F14 = F14 - F1;
    F1 = F14 + F11;
    COMP(F14, F7);
    IF LT F14 = PASS F1;
    R1 = TRUNC F15;
    F1 = FLOAT R1;
    F15 = F15 - F1;
    F1 = F15 + F11;
    COMP(F15, F7);
    IF LT F15 = PASS F1;
    R0 = DM(DK_IN_W_OUT, I2);
    I0 = R0;
    R0 = DM(12, I3);
    R1 = 1;
    COMP(R0, R1);
    IF EQ JUMP _fs_pulse;
    R1 = 2;
    COMP(R0, R1);
    IF EQ JUMP _fs_tri;
    R1 = 3;
    COMP(R0, R1);
    IF EQ JUMP _fs_sine;
    R1 = 4;
    COMP(R0, R1);
    IF EQ JUMP _fs_dsaw;
    R1 = 5;
    COMP(R0, R1);
    IF EQ JUMP _fs_dsquare;
    R1 = 6;
    COMP(R0, R1);
    IF EQ JUMP _fs_sync;
    R1 = 7;
    COMP(R0, R1);
    IF EQ JUMP _fs_ring;
    R1 = 8;
    COMP(R0, R1);
    IF EQ JUMP _fs_fm1;
    R1 = 9;
    COMP(R0, R1);
    IF EQ JUMP _fs_fm2;
    R1 = 10;
    COMP(R0, R1);
    IF EQ JUMP _fs_noise;
    R1 = 11;
    COMP(R0, R1);
    IF EQ JUMP _fs_usaw;

// ---- 0 SAW, EDIT = the level of a square one octave down ----
_fs_saw:
    R1 = 0x3f000000;
    F8 = F12 * F1;                        // the sub's increment
    LCNTR = DK_BLOCK, DO _fs_saw_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_blep;
        F4 = F13 + F13;
        F4 = F4 - F11;
        F4 = F4 - F2;                     // the saw
        R1 = 0x3f000000;
        F5 = PASS F11;
        COMP(F14, F1);
        IF GE F5 = -F11;
        F5 = F5 * F6;
        F4 = F4 + F5;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
_fs_saw_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 1 PULSE, EDIT = the width, 50 % .. 5 % ----
_fs_pulse:
    R1 = 0x3ee66666;                      // 0.45
    F5 = F6 * F1;
    R1 = 0x3f000000;
    F5 = F1 - F5;                         // width
    F8 = F5 + F5;
    F8 = F8 - F11;                        // the mean, 2 width - 1
    LCNTR = DK_BLOCK, DO _fs_pulse_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_blep;
        F4 = PASS F2;                     // the rising edge at 0
        F0 = F13 - F5;
        F0 = F0 + F11;
        F1 = F0 - F11;
        IF GE F0 = PASS F1;
        CALL _fs_blep;
        F4 = F4 - F2;                     // the falling edge at the width
        F1 = PASS F11;
        COMP(F13, F5);
        IF GE F1 = -F11;
        F4 = F4 + F1;
        F4 = F4 - F8;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        NOP;
_fs_pulse_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 2 TRIANGLE, EDIT = the folder ----
_fs_tri:
    R1 = 0x3e800000;
    F5 = F6 + F1;                         // drive / 4 = 0.25 + EDIT
    LCNTR = DK_BLOCK, DO _fs_tri_end UNTIL LCE;
        F1 = F11 - F13;
        F4 = MIN(F13, F1);
        F4 = F4 + F4;
        F4 = F4 + F4;
        F4 = F4 - F11;                    // 4 min(phase, 1 - phase) - 1
        CALL _fs_fold;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        NOP;
_fs_tri_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 3 SINE, EDIT = the folder ----
_fs_sine:
    R1 = 0x3e800000;
    F5 = F6 + F1;
    LCNTR = DK_BLOCK, DO _fs_sine_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_sin;
        F4 = PASS F2;
        CALL _fs_fold;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        NOP;
_fs_sine_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 4 DUAL SAW, EDIT = the second saw 0 .. 3 % higher ----
_fs_dsaw:
    R1 = 0x3cf5c28f;                      // 0.03
    F8 = F6 * F1;
    F8 = F8 * F12;
    F8 = F8 + F12;                        // the second increment
    R1 = 0x3f19999a;                      // 0.6 for the pair
    F9 = F9 * F1;
    LCNTR = DK_BLOCK, DO _fs_dsaw_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_blep;
        F4 = F13 + F13;
        F4 = F4 - F11;
        F4 = F4 - F2;
        F0 = PASS F14;
        CALL _fs_blep;
        F5 = F14 + F14;
        F5 = F5 - F11;
        F5 = F5 - F2;
        F4 = F4 + F5;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
_fs_dsaw_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 5 DUAL SQUARE, EDIT = the second square 0 .. 3 % higher ----
_fs_dsquare:
    R1 = 0x3cf5c28f;                      // 0.03
    F8 = F6 * F1;
    F8 = F8 * F12;
    F8 = F8 + F12;
    R1 = 0x3f19999a;                      // 0.6
    F9 = F9 * F1;
    LCNTR = DK_BLOCK, DO _fs_dsquare_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_blep;
        F4 = PASS F2;
        R1 = 0x3f000000;
        F0 = F13 + F1;
        F1 = F0 - F11;
        IF GE F0 = PASS F1;
        CALL _fs_blep;
        F4 = F4 - F2;
        R1 = 0x3f000000;
        F5 = PASS F11;
        COMP(F13, F1);
        IF GE F5 = -F11;
        F4 = F4 + F5;                     // square 1
        F0 = PASS F14;
        CALL _fs_blep;
        F4 = F4 + F2;
        R1 = 0x3f000000;
        F0 = F14 + F1;
        F1 = F0 - F11;
        IF GE F0 = PASS F1;
        CALL _fs_blep;
        F4 = F4 - F2;
        R1 = 0x3f000000;
        F5 = PASS F11;
        COMP(F14, F1);
        IF GE F5 = -F11;
        F4 = F4 + F5;                     // + square 2
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
_fs_dsquare_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 6 SYNC: a saw restarted by the master, EDIT = the ratio 1 .. 8 ----
_fs_sync:
    R1 = 0x40e00000;                      // 7.0
    F5 = F6 * F1;
    F5 = F5 + F11;                        // ratio
    F8 = F12 * F5;
    R1 = 0x3f733333;                      // 0.95
    F8 = MIN(F8, F1);                     // the slave's increment
    LCNTR = DK_BLOCK, DO _fs_sync_end UNTIL LCE;
        F4 = F14 + F14;
        F4 = F4 - F11;
        F4 = F4 * F9;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        IF GE F14 = F1 * F5;              // the master wrapped: restart the slave where it would be
        F14 = MIN(F14, F11);
        NOP;
_fs_sync_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 7 RING: sine x sine, EDIT = the modulator's ratio 0.5 .. 8 ----
_fs_ring:
    R1 = 0x40800000;                      // 4.0
    F0 = F6 * F1;
    F0 = F0 - F11;
    CALL _dv_exp2;                        // 2^(4 EDIT - 1)
    F8 = F12 * F0;
    R1 = 0x3ee66666;                      // 0.45
    F8 = MIN(F8, F1);
    LCNTR = DK_BLOCK, DO _fs_ring_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_sin;
        F4 = PASS F2;
        F0 = PASS F14;
        CALL _fs_sin;
        F4 = F4 * F2;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
_fs_ring_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 8 FM 1:1, EDIT = the index (0 .. 1 cycle of phase deviation) ----
_fs_fm1:
    LCNTR = DK_BLOCK, DO _fs_fm1_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_sin;
        F0 = F2 * F6;
        F0 = F0 + F13;
        R1 = TRUNC F0;
        F1 = FLOAT R1;
        F0 = F0 - F1;
        F1 = F0 + F11;
        COMP(F0, F7);
        IF LT F0 = PASS F1;               // the fraction, 0 .. 1
        CALL _fs_sin;
        F4 = F2 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        NOP;
_fs_fm1_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 9 FM 2:1, EDIT = the index; the modulator runs an octave up ----
_fs_fm2:
    F8 = F12 + F12;
    LCNTR = DK_BLOCK, DO _fs_fm2_end UNTIL LCE;
        F0 = PASS F14;
        CALL _fs_sin;
        F0 = F2 * F6;
        F0 = F0 + F13;
        R1 = TRUNC F0;
        F1 = FLOAT R1;
        F0 = F0 - F1;
        F1 = F0 + F11;
        COMP(F0, F7);
        IF LT F0 = PASS F1;
        CALL _fs_sin;
        F4 = F2 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F8;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
_fs_fm2_end: DM(I0, M6) = R4;
    JUMP _fs_store;

// ---- 10 NOISE, EDIT = the colour: a one-pole low-pass, dark .. open ----
_fs_noise:
    R1 = 0x3f733333;                      // 0.95
    F5 = F11 - F6;
    F5 = F5 * F1;                         // c
    F3 = F11 - F5;                        // 1 - c
    R14 = DM(6, I3);                      // the filter, in its own word
    R8 = DM(_fs_rng);
    R10 = -17;
    R12 = -31;
    LCNTR = DK_BLOCK, DO _fs_noise_end UNTIL LCE;
        R1 = LSHIFT R8 BY 13;
        R8 = R8 XOR R1;
        R1 = LSHIFT R8 BY R10;
        R8 = R8 XOR R1;
        R1 = LSHIFT R8 BY 5;
        R8 = R8 XOR R1;
        F1 = FLOAT R8 BY R12;             // -1 .. 1
        F1 = F1 * F3;
        F2 = F14 * F5;
        F14 = F1 + F2;
        F4 = F14 * F9;
        NOP;
_fs_noise_end: DM(I0, M6) = R4;
    DM(_fs_rng) = R8;
    DM(6, I3) = R14;
    R14 = DM(1, I3);
    JUMP _fs_store;

// ---- 11 UNISON SAW: three saws, EDIT = the spread 0 .. +-2 % ----
_fs_usaw:
    R1 = 0x3ca3d70a;                      // 0.02
    F0 = F6 * F1;
    F0 = F0 * F12;
    F5 = F12 + F0;                        // the upper saw
    F8 = F12 - F0;                        // the lower saw
    R1 = 0x3f000000;
    F9 = F9 * F1;
    LCNTR = DK_BLOCK, DO _fs_usaw_end UNTIL LCE;
        F0 = PASS F13;
        CALL _fs_blep;
        F4 = F13 + F13;
        F4 = F4 - F11;
        F4 = F4 - F2;
        F0 = PASS F14;
        CALL _fs_blep;
        F4 = F4 - F2;
        F0 = F14 + F14;
        F0 = F0 - F11;
        F4 = F4 + F0;
        F0 = PASS F15;
        CALL _fs_blep;
        F4 = F4 - F2;
        F0 = F15 + F15;
        F0 = F0 - F11;
        F4 = F4 + F0;
        F4 = F4 * F9;
        F13 = F13 + F12;
        F1 = F13 - F11;
        IF GE F13 = PASS F1;
        F14 = F14 + F5;
        F1 = F14 - F11;
        IF GE F14 = PASS F1;
        F15 = F15 + F8;
        F1 = F15 - F11;
        IF GE F15 = PASS F1;
_fs_usaw_end: DM(I0, M6) = R4;

_fs_store:
    DM(0, I3) = R13;
    DM(1, I3) = R14;
    DM(2, I3) = R15;
    R0 = DK_OK;
    JUMP (M13, I13);

// ---- helpers ----

// polyBLEP residual of a unit step at phase 0: F0 = phase (0 .. 1), F12 = increment, F10 = 1 / increment, F11 = 1.0, F7 = 0.0.
// Result in F2: -(x - 1)^2 just after the edge (x = phase / increment), (x + 1)^2 just before it (x = (phase - 1) / increment), else 0.
// Clobbers F1, F2, F3.
_fs_blep:
    F1 = F0 * F10;
    F1 = F1 - F11;
    F2 = F1 * F1;
    F2 = -F2;
    COMP(F0, F12);
    IF GE F2 = PASS F7;
    F1 = F0 - F11;
    F1 = F1 * F10;
    F1 = F1 + F11;
    F3 = F1 * F1;
    F1 = F11 - F12;
    COMP(F0, F1);
    IF GT F2 = PASS F3;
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

// The folder: F4 = F4 + F6 (sin(2 pi frac(F5 F4)) - F4), with F5 = 0.25 + EDIT (the drive over four) and F6 = EDIT.
// EDIT 0 leaves the wave as it is; at 1 it folds over a drive of 5. Clobbers F0 to F3.
_fs_fold:
    F0 = F4 * F5;
    R1 = TRUNC F0;
    F1 = FLOAT R1;
    F0 = F0 - F1;
    F1 = F0 + F11;
    COMP(F0, F7);
    IF LT F0 = PASS F1;
    CALL _fs_sin;
    F2 = F2 - F4;
    F2 = F2 * F6;
    F4 = F4 + F2;
    RTS;

// (not at offset 0 of the image: an offset of 0 reads as "no note_on" in the manifest and the pack)
// The adapter has cleared the whole state; the EG starts at 1.
_freesynth_note_on:
    I3 = R4;
    R0 = 0x3f800000;
    DM(5, I3) = R0;
    R0 = 0;
    JUMP (M13, I13);

.SECTION/DM seg_dmda;
.VAR _fs_rng = 0x2545f491;                // the noise and S&H generator, shared by the voices (xorshift32, never 0)
// dk_machine_desc: magic, contract, n_params, voices, state_bytes, state_clear_bytes, max_call_depth, stack_bytes.
.GLOBAL _freesynth_desc;
.VAR _freesynth_desc = DK_MAGIC;
.VAR _freesynth_desc1 = DK_MACHINE_V1;
.VAR _freesynth_desc2 = 5;
.VAR _freesynth_desc3 = DK_MAX_VOICES;
.VAR _freesynth_desc4 = FS_STATE_BYTES;
.VAR _freesynth_desc5 = FS_STATE_BYTES;
.VAR _freesynth_desc6 = 3;
.VAR _freesynth_desc7 = 0;
