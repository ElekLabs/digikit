// jrs/xfade: the SPEED word's synced band (src/xfade_params.h), included by src/dsp/xfade.s. Units XFADE_SPEED_SYNC .. 127 are bar lengths:
// the loop region START .. END (as played) lasts 8, 4, 2, 1, 1/2 or 1/4 bars at the sequencer's tempo, so the time stretch runs at
//   factor = region_frames * T / (srcrate * 7200 * 2^(5 - code)),   code = unit - XFADE_SPEED_SYNC (0 .. 5), T = BPM x 120
// (one bar of 4/4 is 4 x 48000 x 60 x 120 / T output samples), recomputed every block, so a turn of START or LEN and a tempo change keep the
// region locked to its bars. The factor is clamped to 0.125 .. 8 (wider than the free band's 0.25 .. 3.5; src/speed_sweep.h). T is page word XFADE_PW_TEMPO of the voice's track, which the
// module keeps at dk_machine_tempo (src/speed.c); outside 3600 .. 36000 (not sent yet, or another machine's word) it is 14400, 120 BPM.
// The stretch is on for every synced value, also at a factor of 1.
#include "dsp/contract/dk_page_word.inc"

// Entered with R9 = the SPEED word (at least XFADE_SPEED_SYNC << 8), I2 = the voice input, I3 = the state, I4 = the parameter words. Leaves the
// factor in F0 and XFADE_ST_STRETCH set; uses R0 .. R2, R9 .. R11 and I0.
#define XFADE_SPEED_SYNCED \
    R0 = 1; \
    DM(XFADE_ST_STRETCH, I3) = R0; \
    R9 = LSHIFT R9 BY -8; \
    R1 = XFADE_SPEED_SYNC; \
    R9 = R9 - R1; \
    R1 = 5; \
    R9 = MIN(R9, R1); \
    R9 = R1 - R9; \
    R2 = LSHIFT R0 BY R9; \
    F2 = FLOAT R2; \
    R1 = DM(XFADE_ST_RATE_HZ, I3); \
    F1 = FLOAT R1; \
    F2 = F2 * F1; \
    R1 = 0x45e10000; \
    F2 = F2 * F1; \
    R0 = DM(XFADE_P_START, I4); \
    R1 = DM(XFADE_P_LEN, I4); \
    R1 = R0 + R1; \
    R10 = 0x7f00; \
    R1 = MIN(R1, R10); \
    R1 = R1 - R0; \
    R10 = 0; \
    R1 = MAX(R1, R10); \
    F1 = FLOAT R1; \
    R10 = DM(XFADE_ST_FRAMES, I3); \
    F10 = FLOAT R10; \
    F1 = F1 * F10; \
    R10 = 0x38010204; \
    F1 = F1 * F10; \
    R10 = DM(DK_IN_W_TRACK, I2); \
    R10 = LSHIFT R10 BY 3; \
    R0 = _dk_page_word; \
    R0 = LSHIFT R0 BY -2; \
    R10 = R10 + R0; \
    I0 = R10; \
    NOP; NOP; NOP; \
    R0 = DM(XFADE_PW_TEMPO, I0); \
    R10 = 14400; \
    R11 = 3600; \
    COMP(R0, R11); \
    IF LT R0 = PASS R10; \
    R11 = 36000; \
    COMP(R0, R11); \
    IF GT R0 = PASS R10; \
    F0 = FLOAT R0; \
    F1 = F1 * F0; \
    R9 = 0x40000000; \
    DK_DIV(F0, F1, F2, F9, F10, F11); \
    R1 = 0x41000000; \
    F0 = MIN(F0, F1); \
    R1 = 0x3e000000; \
    F0 = MAX(F0, F1)
